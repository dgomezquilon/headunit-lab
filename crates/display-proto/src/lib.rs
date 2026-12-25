//! Messages between the display hub and its viewers.

use std::io::{self, Read, Write};

use hul_wire::{DecodeError, Reader, Writer, read_message, write_message};

const BAND: u16 = 1;
const INPUT: u16 = 2;

/// Full-width rows of the screen that changed. The first band of a connection is the whole screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Band<P> {
    pub width: u32,
    pub height: u32,
    /// First row covered by `pixels`.
    pub y: u32,
    /// RGBA8888, tightly packed.
    pub pixels: P,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// Something the driver did, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    Touch {
        x: i32,
        y: i32,
        phase: Phase,
    },
    /// A hardware button, numbered by the head unit profile.
    Key {
        code: u32,
        down: bool,
    },
    /// A rotary knob; positive is clockwise.
    Rotary {
        id: u32,
        steps: i32,
    },
}

impl InputEvent {
    pub fn write(self, out: &mut impl Write) -> io::Result<()> {
        let mut w = Writer::new();
        match self {
            Self::Touch { x, y, phase } => w.put(0u8).put(x).put(y).put(phase as i32),
            Self::Key { code, down } => w.put(1u8).put(code).put(down as i32).put(0i32),
            Self::Rotary { id, steps } => w.put(2u8).put(id).put(steps).put(0i32),
        };
        write_message(out, INPUT, w.as_slice())?;
        out.flush()
    }

    /// Reads the next event; `None` when the peer is gone.
    pub fn read(input: &mut impl Read) -> io::Result<Option<Self>> {
        let mut payload = Vec::new();
        match read_message(input, &mut payload)? {
            None => return Ok(None),
            Some(INPUT) => {}
            Some(op) => return Err(unexpected(op)),
        }
        let mut r = Reader::new(&payload);
        let (kind, a, b, c): (u8, i32, i32, i32) = (r.get()?, r.get()?, r.get()?, r.get()?);
        Ok(Some(match (kind, c) {
            (0, 0) => Self::Touch { x: a, y: b, phase: Phase::Down },
            (0, 1) => Self::Touch { x: a, y: b, phase: Phase::Move },
            (0, 2) => Self::Touch { x: a, y: b, phase: Phase::Up },
            (1, _) => Self::Key { code: a as u32, down: b != 0 },
            (2, _) => Self::Rotary { id: a as u32, steps: b },
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "unknown input event")),
        }))
    }
}

impl<P: AsRef<[u8]>> Band<P> {
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let mut w = Writer::new();
        w.put(self.width).put(self.height).put(self.y).bytes(Some(self.pixels.as_ref()));
        write_message(out, BAND, w.as_slice())?;
        out.flush()
    }
}

impl Band<Vec<u8>> {
    pub fn read(input: &mut impl Read) -> io::Result<Option<Self>> {
        let mut payload = Vec::new();
        match read_message(input, &mut payload)? {
            None => return Ok(None),
            Some(BAND) => {}
            Some(op) => return Err(unexpected(op)),
        }
        let mut r = Reader::new(&payload);
        let (width, height, y): (u32, u32, u32) = (r.get()?, r.get()?, r.get()?);
        let pixels = r.bytes()?.unwrap_or_default().to_vec();
        let stride = width as usize * 4;
        let fits = stride > 0
            && pixels.len().is_multiple_of(stride)
            && y as usize + pixels.len() / stride <= height as usize;
        if !fits {
            return Err(DecodeError::Truncated.into());
        }
        Ok(Some(Self { width, height, y, pixels }))
    }
}

fn unexpected(op: u16) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("unexpected display message {op}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_survive_the_trip() {
        let events = [
            InputEvent::Touch { x: -1, y: 20, phase: Phase::Down },
            InputEvent::Touch { x: 3, y: 4, phase: Phase::Up },
            InputEvent::Key { code: 9, down: true },
            InputEvent::Rotary { id: 1, steps: -2 },
        ];
        let mut stream = Vec::new();
        events.iter().for_each(|e| e.write(&mut stream).unwrap());
        let mut input = &stream[..];
        for e in events {
            assert_eq!(InputEvent::read(&mut input).unwrap(), Some(e));
        }
        assert_eq!(InputEvent::read(&mut input).unwrap(), None);
    }

    #[test]
    fn bands_must_stay_inside_the_screen() {
        let mut stream = Vec::new();
        let band = Band { width: 2, height: 3, y: 1, pixels: vec![7u8; 16] };
        band.write(&mut stream).unwrap();
        assert_eq!(Band::read(&mut &stream[..]).unwrap(), Some(band));

        stream.clear();
        Band { width: 2, height: 3, y: 2, pixels: vec![7u8; 16] }.write(&mut stream).unwrap();
        assert!(Band::read(&mut &stream[..]).is_err());
    }
}
