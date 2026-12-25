//! `hul-viewer`: the head unit screen in a window. The mouse is the finger.

use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::thread;

use hul_display_client::{Endpoint, Inputs, Screen};
use hul_display_proto::{Band, InputEvent, Phase};
use lexopt::prelude::*;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

const USAGE: &str = "\
hul-viewer --socket PATH
hul-viewer -- COMMAND [ARGS]...

COMMAND's stdin and stdout are used as the connection, for example:
  hul-viewer -- docker exec -i hul-lab hul-relay /run/hul/display.sock";

enum Update {
    Band(Band<Vec<u8>>),
    Closed(String),
}

struct Viewer {
    screen: Screen,
    inputs: Inputs,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    cursor: PhysicalPosition<f64>,
    pressed: bool,
    failure: Option<String>,
}

/// Where the picture goes in the window: as big as possible, centred, never distorted.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Placement {
    fn new(window: (u32, u32), screen: &Screen) -> Self {
        let (sw, sh) = (screen.width.max(1) as u64, screen.height.max(1) as u64);
        let (ww, wh) = (window.0 as u64, window.1 as u64);
        let (width, height) = if ww * sh <= wh * sw { (ww, ww * sh / sw) } else { (wh * sw / sh, wh) };
        let (width, height) = (width as u32, height as u32);
        Self { x: (window.0 - width) / 2, y: (window.1 - height) / 2, width, height }
    }

    /// The screen pixel under a window position, clamped: a finger cannot leave the panel.
    fn to_screen(self, at: PhysicalPosition<f64>, screen: &Screen) -> (i32, i32) {
        let map = |at: f64, start: u32, len: u32, pixels: u32| {
            let scaled = (at - start as f64) * pixels as f64 / len.max(1) as f64;
            scaled.clamp(0.0, pixels.saturating_sub(1) as f64) as i32
        };
        (map(at.x, self.x, self.width, screen.width), map(at.y, self.y, self.height, screen.height))
    }
}

/// Draws `src` into a window `window_width` pixels wide, in softbuffer's 0RGB, nearest neighbour.
fn scale(src: &Screen, dst: &mut [u32], window_width: u32, at: Placement) {
    dst.fill(0);
    let columns: Vec<usize> =
        (0..at.width as u64).map(|x| (x * src.width as u64 / at.width as u64) as usize * 4).collect();
    let stride = src.width as usize * 4;
    let rows = dst.chunks_exact_mut(window_width as usize).skip(at.y as usize).take(at.height as usize);
    for (y, row) in rows.enumerate() {
        let line = &src.pixels[y * src.height as usize / at.height as usize * stride..][..stride];
        for (out, x) in row[at.x as usize..].iter_mut().zip(&columns) {
            *out = u32::from_be_bytes([0, line[*x], line[x + 1], line[x + 2]]);
        }
    }
}

impl Viewer {
    fn touch(&mut self, phase: Phase) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let (x, y) =
            Placement::new((size.width, size.height), &self.screen).to_screen(self.cursor, &self.screen);
        // A lost connection is reported by the reading side.
        _ = self.inputs.send(InputEvent::Touch { x, y, phase });
    }

    fn open_window(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let size = LogicalSize::new(self.screen.width, self.screen.height);
        let attributes = Window::default_attributes().with_title("headunit-lab").with_inner_size(size);
        let window = Rc::new(events.create_window(attributes)?);
        let context = softbuffer::Context::new(window.clone())?;
        self.surface = Some(softbuffer::Surface::new(&context, window.clone())?);
        self.window = Some(window);
        Ok(())
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return Ok(()) };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(()); // minimised
        };
        surface.resize(w, h)?;
        let mut buffer = surface.buffer_mut()?;
        let at = Placement::new((size.width, size.height), &self.screen);
        scale(&self.screen, &mut buffer, size.width, at);
        buffer.present()?;
        Ok(())
    }

    fn check(&mut self, events: &ActiveEventLoop, result: Result<(), Box<dyn Error>>) {
        if let Err(e) = result {
            self.failure = Some(e.to_string());
            events.exit();
        }
    }
}

impl ApplicationHandler<Update> for Viewer {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn user_event(&mut self, events: &ActiveEventLoop, update: Update) {
        match update {
            Update::Band(band) => {
                self.screen.apply(&band);
                if self.window.is_none() {
                    let opened = self.open_window(events);
                    self.check(events, opened);
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            Update::Closed(why) => {
                self.failure = Some(why);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => {
                let drawn = self.draw();
                self.check(events, drawn);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = position;
                if self.pressed {
                    self.touch(Phase::Move);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.pressed = state == ElementState::Pressed;
                self.touch(if self.pressed { Phase::Down } else { Phase::Up });
            }
            _ => {}
        }
    }
}

fn endpoint() -> Result<Endpoint, Box<dyn Error>> {
    let mut args = lexopt::Parser::from_env();
    match args.next()? {
        Some(Long("socket")) => Ok(Endpoint::Socket(args.value()?.into())),
        Some(Value(first)) => {
            let rest = args.raw_args()?;
            Ok(Endpoint::Command(std::iter::once(first).chain(rest).collect()))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let (mut frames, inputs) = endpoint()?.connect()?;
    let events = EventLoop::<Update>::with_user_event().build()?;
    let proxy = events.create_proxy();
    thread::spawn(move || {
        let why = loop {
            match frames.next_band() {
                Ok(Some(band)) => {
                    if proxy.send_event(Update::Band(band)).is_err() {
                        return; // the window is closed
                    }
                }
                Ok(None) => break "the head unit is gone".to_owned(),
                Err(e) => break e.to_string(),
            }
        };
        _ = proxy.send_event(Update::Closed(why));
    });
    let mut viewer = Viewer {
        screen: Screen::default(),
        inputs,
        window: None,
        surface: None,
        cursor: PhysicalPosition::default(),
        pressed: false,
        failure: None,
    };
    events.run_app(&mut viewer)?;
    viewer.failure.map_or(Ok(()), |why| Err(why.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        Screen { width: 2, height: 1, pixels: vec![1, 2, 3, 255, 4, 5, 6, 255] }
    }

    #[test]
    fn the_picture_keeps_its_shape() {
        let tall = Placement::new((4, 6), &screen());
        assert_eq!(tall, Placement { x: 0, y: 2, width: 4, height: 2 });
        assert_eq!(Placement::new((10, 2), &screen()), Placement { x: 3, y: 0, width: 4, height: 2 });

        let mut dst = [9; 24];
        scale(&screen(), &mut dst, 4, tall);
        assert_eq!(dst[..8], [0; 8]);
        assert_eq!(dst[8..12], [0x010203, 0x010203, 0x040506, 0x040506]);
        assert_eq!(dst[8..12], dst[12..16]);
        assert_eq!(dst[16..], [0; 8]);
    }

    #[test]
    fn clicks_land_on_the_pixel_below_the_mouse() {
        let at = Placement::new((10, 2), &screen());
        let click = |x, y| at.to_screen(PhysicalPosition::new(x, y), &screen());
        assert_eq!(click(4.9, 1.0), (0, 0));
        assert_eq!(click(5.0, 1.0), (1, 0));
        assert_eq!(click(-3.0, 99.0), (0, 0));
        assert_eq!(click(9.0, 0.0), (1, 0));
    }
}
