//! Tiny binary message layer used on every local socket of the lab.
//!
//! A message is `op: u16`, `len: u32` and `len` payload bytes, all little endian. There is no
//! schema language on purpose: both ends are always built from the same commit, and the GL
//! protocol checks that with a spec hash when it connects.

use std::fmt;
use std::io::{self, Read, Write};

/// Largest payload accepted from a peer. Big enough for a 4096x4096 RGBA texture.
pub const MAX_PAYLOAD: usize = 128 << 20;

const NULL: u32 = u32::MAX;

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    TooLarge,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Truncated => "message ended early",
            Self::TooLarge => "length exceeds the protocol limit",
        })
    }
}

impl std::error::Error for DecodeError {}

impl From<DecodeError> for io::Error {
    fn from(e: DecodeError) -> Self {
        io::Error::new(io::ErrorKind::InvalidData, e)
    }
}

/// A fixed-size number that can go on the wire.
pub trait Scalar: Copy + Default {
    const SIZE: usize;
    fn write(self, out: &mut Vec<u8>);
    /// `bytes` is exactly `SIZE` long.
    fn read(bytes: &[u8]) -> Self;
}

macro_rules! scalar {
    ($($t:ty => $wire:ty),*) => {$(
        impl Scalar for $t {
            const SIZE: usize = size_of::<$wire>();
            #[inline]
            fn write(self, out: &mut Vec<u8>) {
                out.extend_from_slice(&(self as $wire).to_le_bytes());
            }
            #[inline]
            fn read(bytes: &[u8]) -> Self {
                <$wire>::from_le_bytes(bytes.try_into().expect("caller passes SIZE bytes")) as $t
            }
        }
    )*};
}

scalar!(u8 => u8, i8 => i8, u16 => u16, i16 => i16, u32 => u32, i32 => i32, u64 => u64,
        i64 => i64, f32 => f32, isize => i64);

/// Builds a payload.
#[derive(Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn put<T: Scalar>(&mut self, value: T) -> &mut Self {
        value.write(&mut self.buf);
        self
    }

    /// Writes a counted array. `None` survives the trip, so a null pointer stays a null pointer.
    pub fn slice<T: Scalar>(&mut self, values: Option<&[T]>) -> &mut Self {
        let Some(values) = values else {
            return self.put(NULL);
        };
        self.put(values.len() as u32);
        self.buf.reserve(values.len() * T::SIZE);
        for v in values {
            v.write(&mut self.buf);
        }
        self
    }

    /// Same encoding as `slice::<u8>`, without the per-element loop.
    pub fn bytes(&mut self, bytes: Option<&[u8]>) -> &mut Self {
        match bytes {
            Some(b) => {
                self.put(b.len() as u32);
                self.buf.extend_from_slice(b);
                self
            }
            None => self.put(NULL),
        }
    }
}

/// Reads a payload back, in the order it was written.
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(payload: &'a [u8]) -> Self {
        Self { rest: payload }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let (head, tail) = self.rest.split_at_checked(n).ok_or(DecodeError::Truncated)?;
        self.rest = tail;
        Ok(head)
    }

    pub fn get<T: Scalar>(&mut self) -> Result<T, DecodeError> {
        self.take(T::SIZE).map(T::read)
    }

    pub fn slice<T: Scalar>(&mut self) -> Result<Option<Vec<T>>, DecodeError> {
        let Some(raw) = self.counted(T::SIZE)? else {
            return Ok(None);
        };
        Ok(Some(raw.chunks_exact(T::SIZE).map(T::read).collect()))
    }

    pub fn bytes(&mut self) -> Result<Option<&'a [u8]>, DecodeError> {
        self.counted(1)
    }

    fn counted(&mut self, element: usize) -> Result<Option<&'a [u8]>, DecodeError> {
        let n = self.get::<u32>()?;
        if n == NULL {
            return Ok(None);
        }
        let len = (n as usize).checked_mul(element).ok_or(DecodeError::TooLarge)?;
        self.take(len).map(Some)
    }

    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
}

pub fn write_message(out: &mut impl Write, op: u16, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_PAYLOAD {
        return Err(DecodeError::TooLarge.into());
    }
    let mut header = [0u8; 6];
    header[..2].copy_from_slice(&op.to_le_bytes());
    header[2..].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    out.write_all(&header)?;
    out.write_all(payload)
}

/// Reads one message into `payload` and returns its op, or `None` when the peer closed the
/// connection between messages.
pub fn read_message(input: &mut impl Read, payload: &mut Vec<u8>) -> io::Result<Option<u16>> {
    let mut header = [0u8; 6];
    let mut have = 0;
    while have < header.len() {
        match input.read(&mut header[have..]) {
            Ok(0) if have == 0 => return Ok(None),
            Ok(0) => return Err(DecodeError::Truncated.into()),
            Ok(n) => have += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let op = u16::from_le_bytes([header[0], header[1]]);
    let len = u32::from_le_bytes([header[2], header[3], header[4], header[5]]) as usize;
    if len > MAX_PAYLOAD {
        return Err(DecodeError::TooLarge.into());
    }
    payload.clear();
    payload.resize(len, 0);
    input.read_exact(payload)?;
    Ok(Some(op))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_in_order() {
        let mut w = Writer::new();
        w.put(7u8).put(-3i32).put(1.5f32).put(-9isize);
        w.slice(Some(&[1u32, 2, 3])).slice::<f32>(None).bytes(Some(b"abc"));
        let mut r = Reader::new(w.as_slice());
        assert_eq!(r.get::<u8>(), Ok(7));
        assert_eq!(r.get::<i32>(), Ok(-3));
        assert_eq!(r.get::<f32>(), Ok(1.5));
        assert_eq!(r.get::<isize>(), Ok(-9));
        assert_eq!(r.slice::<u32>(), Ok(Some(vec![1, 2, 3])));
        assert_eq!(r.slice::<f32>(), Ok(None));
        assert_eq!(r.bytes(), Ok(Some(&b"abc"[..])));
        assert!(r.is_empty());
    }

    #[test]
    fn a_lying_length_is_an_error_not_an_allocation() {
        let mut w = Writer::new();
        w.put(u32::MAX - 1);
        assert_eq!(Reader::new(w.as_slice()).slice::<u64>(), Err(DecodeError::Truncated));

        let mut raw = vec![1, 0];
        raw.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_message(&mut &raw[..], &mut Vec::new()).is_err());
    }

    #[test]
    fn messages_are_framed_and_eof_is_clean_only_between_them() {
        let mut stream = Vec::new();
        write_message(&mut stream, 5, b"hi").unwrap();
        write_message(&mut stream, 6, b"").unwrap();
        let mut input = &stream[..];
        let mut payload = Vec::new();
        assert_eq!(read_message(&mut input, &mut payload).unwrap(), Some(5));
        assert_eq!(payload, b"hi");
        assert_eq!(read_message(&mut input, &mut payload).unwrap(), Some(6));
        assert!(payload.is_empty());
        assert_eq!(read_message(&mut input, &mut payload).unwrap(), None);
        assert!(read_message(&mut &stream[..3], &mut payload).is_err());
    }
}
