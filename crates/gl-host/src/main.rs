//! `hul-gl-host`: the only process of the lab that needs a working OpenGL driver.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use hul_display_hub::{Hub, bind};
use hul_gl_host::{Egl, serve};
use lexopt::prelude::*;

const USAGE: &str = "\
hul-gl-host [--size WIDTHxHEIGHT] [--dir DIR]

Creates in DIR (default /run/hul):
  gl.sock       forwarded OpenGL calls, from hul-gl-shim
  display.sock  frames out, touches in, for viewers
  input.sock    touches out, for whatever plays the touch controller";

fn parse_size(s: &str) -> Option<(i32, i32)> {
    let (w, h) = s.split_once('x')?;
    let size = (w.parse().ok()?, h.parse().ok()?);
    (size.0 > 0 && size.1 > 0).then_some(size)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut size = (1560, 700);
    let mut dir = PathBuf::from("/run/hul");
    let mut args = lexopt::Parser::from_env();
    while let Some(arg) = args.next()? {
        match arg {
            Long("size") => size = parse_size(&args.value()?.string()?).ok_or("--size wants WIDTHxHEIGHT")?,
            Long("dir") => dir = args.value()?.into(),
            Short('h') | Long("help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(arg.unexpected().into()),
        }
    }
    let egl = Arc::new(Egl::open(size)?);
    let hub = Arc::new(Hub::new());
    let (display, input) = (bind(&dir.join("display.sock"))?, bind(&dir.join("input.sock"))?);
    // Last, because its presence tells clients that everything is ready.
    let gl = bind(&dir.join("gl.sock"))?;
    let (h, i) = (hub.clone(), hub.clone());
    thread::spawn(move || h.serve_viewers(&display));
    thread::spawn(move || i.serve_inputs(&input));
    eprintln!("[gl-host] {}x{} screen ready in {}", size.0, size.1, dir.display());
    serve(&gl, &egl, &hub)?;
    Ok(())
}
