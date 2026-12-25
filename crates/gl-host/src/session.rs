//! One session per client thread, so that OpenGL's "current context" means the same on both ends.

use std::io::{self, BufReader};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::thread;

use hul_display_hub::{Frame, Hub};
use hul_gl_proto::{SPEC_HASH, ext, name};
use hul_wire::{Reader, Writer, read_message, write_message};

use crate::egl::{Egl, Surface};
use crate::{generated, manual};

struct Session {
    egl: Arc<Egl>,
    hub: Arc<Hub>,
    surface: Option<Surface>,
    arrays: manual::ClientArrays,
}

/// Accepts shim connections until the listener fails.
pub fn serve(listener: &UnixListener, egl: &Arc<Egl>, hub: &Arc<Hub>) -> io::Result<()> {
    loop {
        let (stream, _) = listener.accept()?;
        let mut session =
            Session { egl: egl.clone(), hub: hub.clone(), surface: None, arrays: Default::default() };
        thread::spawn(move || {
            if let Err(e) = session.run(stream) {
                eprintln!("[gl-host] session ended: {e}");
            }
            session.egl.make_current(0, 0);
        });
    }
}

impl Session {
    fn run(&mut self, stream: UnixStream) -> io::Result<()> {
        let mut out = stream.try_clone()?;
        let mut input = BufReader::with_capacity(256 << 10, stream);
        let (mut payload, mut reply) = (Vec::new(), Writer::new());
        while let Some(op) = read_message(&mut input, &mut payload)? {
            reply.clear();
            let answer = self
                .handle(op, &mut Reader::new(&payload), &mut reply)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", name(op))))?;
            if answer {
                write_message(&mut out, ext::REPLY, reply.as_slice())?;
            }
        }
        Ok(())
    }

    /// Returns whether the client is waiting for `reply`.
    fn handle(&mut self, op: u16, r: &mut Reader, reply: &mut Writer) -> io::Result<bool> {
        match op {
            ext::HELLO => reply.put((r.get::<u64>()? == SPEC_HASH) as u8),
            ext::CREATE_CONTEXT => reply.put(self.egl.create_context(r.get()?).unwrap_or(0)),
            ext::DESTROY_CONTEXT => {
                self.egl.destroy_context(r.get()?);
                return Ok(false);
            }
            ext::CREATE_SURFACE => match self.egl.create_surface(r.get::<u8>()? != 0, r.get()?, r.get()?) {
                Some((id, s)) => reply.put(id).put(s.width).put(s.height),
                None => reply.put(0u32),
            },
            ext::DESTROY_SURFACE => {
                self.egl.destroy_surface(r.get()?);
                return Ok(false);
            }
            ext::MAKE_CURRENT => {
                let bound = self.egl.make_current(r.get()?, r.get()?);
                self.surface = bound.flatten();
                reply.put(bound.is_some() as u8)
            }
            ext::SWAP => {
                // Off-screen ones too: some units draw without a window, and only the screen is ever swapped.
                if let Some(s) = self.surface {
                    let pixels = manual::capture(&self.egl.gl, &s)?;
                    self.hub.publish(Frame { width: s.width as u32, height: s.height as u32, pixels });
                }
                reply.put(self.surface.is_some() as u8)
            }
            // SAFETY: the arguments were written by the matching generated shim function.
            _ if unsafe { generated::dispatch(&self.egl.gl, op, r, reply)? } => {
                return Ok(generated::replies(op));
            }
            _ => {
                manual::dispatch(&self.egl.gl, op, r, reply, &mut self.arrays)?;
                return Ok(manual::replies(op));
            }
        };
        Ok(true)
    }
}
