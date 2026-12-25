//! Keeps the latest frame and shares it with any number of viewers.
//!
//! Drawing never waits for a viewer: a slow one skips frames. Each viewer only receives the rows
//! that changed since the last frame it saw.

use std::io::{self, BufWriter};
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::{fs, thread};

use hul_display_proto::{Band, InputEvent};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// RGBA8888, top row first.
    pub pixels: Vec<u8>,
}

#[derive(Default)]
struct State {
    latest: Option<Arc<Frame>>,
    /// Counts published frames.
    serial: u64,
    subscribers: Vec<Sender<InputEvent>>,
}

#[derive(Default)]
pub struct Hub {
    state: Mutex<State>,
    published: Condvar,
}

/// Creates a listening socket, replacing one left behind by a dead process.
pub fn bind(path: &Path) -> io::Result<UnixListener> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let stale = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
        && UnixStream::connect(path).is_err();
    if stale {
        fs::remove_file(path)?;
    }
    UnixListener::bind(path).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

/// The rows of `new` that differ from `old`, as one band. `None` when nothing changed.
fn changes<'a>(old: Option<&Frame>, new: &'a Frame) -> Option<Band<&'a [u8]>> {
    let stride = new.width as usize * 4;
    let (mut first, mut last) = (0, new.height as usize);
    if let Some(old) = old.filter(|o| (o.width, o.height) == (new.width, new.height)) {
        let differs = |(a, b): (&[u8], &[u8])| a != b;
        let rows = || old.pixels.chunks_exact(stride).zip(new.pixels.chunks_exact(stride));
        first = rows().position(differs)?;
        last = rows().rposition(differs)? + 1;
    }
    let pixels = &new.pixels[first * stride..last * stride];
    Some(Band { width: new.width, height: new.height, y: first as u32, pixels })
}

impl Hub {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn publish(&self, frame: Frame) {
        debug_assert_eq!(frame.pixels.len(), frame.width as usize * frame.height as usize * 4);
        let mut s = self.lock();
        s.latest = Some(Arc::new(frame));
        s.serial += 1;
        self.published.notify_all();
    }

    pub fn send_input(&self, event: InputEvent) {
        self.lock().subscribers.retain(|s| s.send(event).is_ok());
    }

    pub fn subscribe_input(&self) -> Receiver<InputEvent> {
        let (tx, rx) = channel();
        self.lock().subscribers.push(tx);
        rx
    }

    pub fn serve_viewers(self: &Arc<Self>, listener: &UnixListener) {
        for stream in listener.incoming().map_while(Result::ok) {
            let Ok(mut input) = stream.try_clone() else { continue };
            let (hub, frames) = (self.clone(), self.clone());
            thread::spawn(move || {
                while let Ok(Some(event)) = InputEvent::read(&mut input) {
                    hub.send_input(event);
                }
            });
            thread::spawn(move || _ = frames.stream_frames(stream));
        }
    }

    /// Ends with an error when the viewer goes away.
    fn stream_frames(&self, stream: UnixStream) -> io::Result<()> {
        let mut out = BufWriter::new(stream);
        let (mut seen, mut last) = (0, None::<Arc<Frame>>);
        loop {
            let frame = {
                let waiting = self.published.wait_while(self.lock(), |s| s.serial == seen);
                let s = waiting.unwrap_or_else(|e| e.into_inner());
                seen = s.serial;
                s.latest.clone().expect("a serial means a frame")
            };
            if let Some(band) = changes(last.as_deref(), &frame) {
                band.write(&mut out)?;
            }
            last = Some(frame);
        }
    }

    pub fn serve_inputs(self: &Arc<Self>, listener: &UnixListener) {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let events = self.subscribe_input();
            thread::spawn(move || events.iter().try_for_each(|e| e.write(&mut stream)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hul_display_proto::Phase;

    fn frame(rows: &[u8]) -> Frame {
        Frame { width: 1, height: rows.len() as u32, pixels: rows.iter().flat_map(|v| [*v; 4]).collect() }
    }

    #[test]
    fn only_changed_rows_are_sent() {
        let old = frame(&[1, 2, 3, 4]);
        assert_eq!(changes(None, &old).unwrap().pixels.len(), 16);
        assert!(changes(Some(&old), &frame(&[1, 2, 3, 4])).is_none());
        let new = frame(&[1, 9, 9, 4]);
        let band = changes(Some(&old), &new).unwrap();
        assert_eq!((band.y, band.pixels), (1, &[9u8; 8][..]));
        // A different size cannot be patched.
        assert_eq!(changes(Some(&old), &frame(&[1])).unwrap().pixels.len(), 4);
    }

    #[test]
    fn viewers_get_frames_and_their_touches_come_back() {
        let dir = std::env::temp_dir().join(format!("hul-hub-{}", std::process::id()));
        let hub = Arc::new(Hub::new());
        let listener = bind(&dir.join("d.sock")).unwrap();
        let h = hub.clone();
        thread::spawn(move || h.serve_viewers(&listener));
        let touches = hub.subscribe_input();
        hub.publish(frame(&[1, 2]));

        let mut viewer = UnixStream::connect(dir.join("d.sock")).unwrap();
        assert_eq!(Band::read(&mut viewer).unwrap().unwrap().pixels.len(), 8);
        hub.publish(frame(&[1, 5]));
        let band = Band::read(&mut viewer).unwrap().unwrap();
        assert_eq!((band.y, band.pixels), (1, vec![5; 4]));

        let tap = InputEvent::Touch { x: 1, y: 2, phase: Phase::Down };
        tap.write(&mut viewer).unwrap();
        assert_eq!(touches.recv().unwrap(), tap);
        fs::remove_dir_all(dir).unwrap();
    }
}
