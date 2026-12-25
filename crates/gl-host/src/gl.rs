//! The real OpenGL ES functions, and the argument helpers of the generated dispatcher.

use std::ffi::{CString, c_void};
use std::io;

use hul_gl_proto::{NAMES, name};
use hul_wire::{Reader, Scalar, Writer};

/// Function addresses, indexed by opcode.
pub struct Gl {
    table: Vec<*const c_void>,
}

// SAFETY: function addresses can be used from any thread; GL's per-thread rules are about the
// current context, which each session owns on its own thread.
unsafe impl Send for Gl {}
unsafe impl Sync for Gl {}

impl Gl {
    pub fn load(lookup: impl FnMut(&&'static str) -> *const c_void) -> Self {
        Self { table: NAMES.iter().map(lookup).collect() }
    }

    pub fn addr(&self, op: u16) -> io::Result<*const c_void> {
        match self.table.get(op as usize) {
            Some(p) if !p.is_null() => Ok(*p),
            _ => Err(io::Error::other(format!("{} is missing from this OpenGL driver", name(op)))),
        }
    }
}

/// An output array of a GL call. The client says how long it is.
pub struct Out<T>(Option<Vec<T>>);

impl<T: Scalar> Out<T> {
    pub fn read(r: &mut Reader) -> io::Result<Self> {
        let n: u32 = r.get()?;
        if n == u32::MAX {
            return Ok(Self(None));
        }
        if n as usize > hul_wire::MAX_PAYLOAD / T::SIZE {
            return Err(hul_wire::DecodeError::TooLarge.into());
        }
        Ok(Self(Some(vec![T::default(); n as usize])))
    }

    pub fn ptr(&mut self) -> *mut T {
        self.0.as_mut().map_or(std::ptr::null_mut(), |v| v.as_mut_ptr())
    }

    pub fn write(&self, reply: &mut Writer) {
        reply.slice(self.0.as_deref());
    }
}

pub fn ptr_or_null<T>(v: &Option<Vec<T>>) -> *const T {
    v.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())
}

pub fn c_string(r: &mut Reader) -> io::Result<CString> {
    CString::new(r.bytes()?.unwrap_or_default()).map_err(io::Error::other)
}

/// Declares a typed call to a function that the generated dispatcher does not cover.
macro_rules! gl_call {
    ($gl:expr, $name:ident($($arg:expr => $ty:ty),* $(,)?) $(-> $ret:ty)?) => {{
        // SAFETY: the signature is the one from the OpenGL ES specification.
        let f: unsafe extern "C" fn($($ty),*) $(-> $ret)? =
            unsafe { std::mem::transmute($gl.addr(hul_gl_proto::op::$name)?) };
        unsafe { f($($arg),*) }
    }};
}
pub(crate) use gl_call;
