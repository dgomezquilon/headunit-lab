//! The viewer's end of the display protocol, without any window.

use std::ffi::OsString;
use std::io::{self, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use hul_display_proto::{Band, InputEvent};

/// Where the display hub is.
#[derive(Debug)]
pub enum Endpoint {
    Socket(PathBuf),
    /// A program whose stdin and stdout are the connection, such as `docker exec -i lab hul-relay ...`.
    Command(Vec<OsString>),
}

pub struct Frames {
    input: BufReader<Box<dyn Read + Send>>,
    _child: Option<Reaped>,
}

pub struct Inputs(Box<dyn Write + Send>);

/// Ends the helper program together with the connection.
struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

impl Endpoint {
    pub fn connect(&self) -> io::Result<(Frames, Inputs)> {
        match self {
            Self::Socket(path) => {
                let out = UnixStream::connect(path)?;
                let input = BufReader::new(Box::new(out.try_clone()?) as Box<dyn Read + Send>);
                Ok((Frames { input, _child: None }, Inputs(Box::new(out))))
            }
            Self::Command(words) => {
                let (program, args) = words
                    .split_first()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "empty command"))?;
                let mut child =
                    Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
                let out = child.stdin.take().expect("piped");
                let input = child.stdout.take().expect("piped");
                let input = BufReader::with_capacity(256 << 10, Box::new(input) as Box<dyn Read + Send>);
                Ok((Frames { input, _child: Some(Reaped(child)) }, Inputs(Box::new(out))))
            }
        }
    }
}

impl Frames {
    /// Waits for the next change; `None` when the hub is gone.
    pub fn next_band(&mut self) -> io::Result<Option<Band<Vec<u8>>>> {
        Band::read(&mut self.input)
    }
}

impl Inputs {
    pub fn send(&mut self, event: InputEvent) -> io::Result<()> {
        event.write(&mut self.0)
    }
}

/// The picture so far.
#[derive(Default)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    /// RGBA8888, top row first.
    pub pixels: Vec<u8>,
}

impl Screen {
    pub fn apply(&mut self, band: &Band<Vec<u8>>) {
        if (self.width, self.height) != (band.width, band.height) {
            (self.width, self.height) = (band.width, band.height);
            self.pixels = vec![0; band.width as usize * band.height as usize * 4];
        }
        let start = band.y as usize * band.width as usize * 4;
        // Band::read made sure it fits.
        self.pixels[start..start + band.pixels.len()].copy_from_slice(&band.pixels);
    }

    pub fn save_png(&self, out: impl Write) -> io::Result<()> {
        let mut png = png::Encoder::new(out, self.width, self.height);
        // Like a real panel, ignore what the application left in the alpha channel.
        png.set_color(png::ColorType::Rgb);
        let rgb: Vec<u8> = self.pixels.as_chunks().0.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect();
        png.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_patch_the_screen() {
        let mut s = Screen::default();
        s.apply(&Band { width: 1, height: 3, y: 0, pixels: vec![1; 12] });
        s.apply(&Band { width: 1, height: 3, y: 1, pixels: vec![2; 4] });
        assert_eq!(s.pixels, [1, 1, 1, 1, 2, 2, 2, 2, 1, 1, 1, 1]);
    }

    #[test]
    fn a_command_can_be_the_connection() {
        let (mut frames, mut inputs) = Endpoint::Command(vec!["cat".into()]).connect().unwrap();
        // `cat` echoes our event back, which is not a frame, but proves both directions work.
        inputs.send(InputEvent::Key { code: 1, down: true }).unwrap();
        assert!(frames.next_band().unwrap_err().to_string().contains("unexpected display message"));
    }
}
