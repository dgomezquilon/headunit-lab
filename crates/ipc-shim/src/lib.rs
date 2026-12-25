//! Loaded with `LD_PRELOAD` into the unit's programs.
//!
//! MOI3 services talk through two devices of a kernel driver that exists on no public kernel.
//! Here, opening one of them gives a connected socket instead. Because it is a real descriptor
//! that keeps message boundaries, `read`, `write` and `poll` need no help.
//!
//! The message format is not public, so nothing answers yet: `hul-ipc-log` writes down what the
//! programs say, which is what a real implementation has to start from.
//!
//! `open` and `ioctl` are variadic in C. On the ABIs of 64-bit Linux the extra argument arrives
//! like a normal one, so a fixed signature works.
#![cfg(target_os = "linux")]
#![allow(invalid_runtime_symbol_definitions)] // see above

use std::ffi::{CStr, c_char, c_int, c_uint, c_ulong, c_void};
use std::fs;
use std::io;
use std::os::fd::{IntoRawFd, OwnedFd};
use std::path::Path;
use std::sync::OnceLock;

use hul_ipc::{DEVICES, SOCKET, seqpacket};

/// The next definition of a function after ours: the C library's.
macro_rules! real {
    ($name:literal as $ty:ty) => {{
        static ADDRESS: OnceLock<usize> = OnceLock::new();
        // SAFETY: every C library has these functions with these signatures.
        let address =
            *ADDRESS.get_or_init(|| unsafe { libc::dlsym(libc::RTLD_NEXT, $name.as_ptr()) } as usize);
        assert!(address != 0, "no C library below the preloaded one");
        // SAFETY: as above.
        unsafe { std::mem::transmute::<usize, $ty>(address) }
    }};
}

fn connect(what: &str, flags: c_int) -> io::Result<OwnedFd> {
    let mut kind = 0;
    if flags & libc::O_CLOEXEC != 0 {
        kind |= libc::SOCK_CLOEXEC;
    }
    if flags & libc::O_NONBLOCK != 0 {
        kind |= libc::SOCK_NONBLOCK;
    }
    let fd = seqpacket::connect(Path::new(SOCKET), kind)?;
    let program = fs::read_to_string("/proc/self/comm").unwrap_or_default();
    // The first message says who is calling; the rest are the program's own.
    seqpacket::send(&fd, format!("{what} by {} ({})", program.trim(), std::process::id()).as_bytes())?;
    Ok(fd)
}

/// A descriptor if `path` is one of the devices, `None` to let the C library handle it.
unsafe fn open_device(path: *const c_char, flags: c_int) -> Option<c_int> {
    if path.is_null() {
        return None;
    }
    // SAFETY: callers pass C strings.
    let path = unsafe { CStr::from_ptr(path) }.to_str().ok()?;
    if !DEVICES.contains(&path) {
        return None;
    }
    Some(match connect(&format!("open {path}"), flags) {
        Ok(fd) => fd.into_raw_fd(),
        Err(_) => {
            // What a machine without the driver would answer.
            // SAFETY: always valid on Linux.
            unsafe { *libc::__errno_location() = libc::ENODEV };
            -1
        }
    })
}

macro_rules! open {
    ($($name:ident = $symbol:literal),*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(path: *const c_char, flags: c_int, mode: c_uint) -> c_int {
            let next = real!($symbol as unsafe extern "C" fn(*const c_char, c_int, c_uint) -> c_int);
            // SAFETY: the caller's arguments, unchanged.
            unsafe { open_device(path, flags).unwrap_or_else(|| next(path, flags, mode)) }
        }
    )*};
}
open!(open = c"open", open64 = c"open64");

macro_rules! openat {
    ($($name:ident = $symbol:literal),*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(dir: c_int, path: *const c_char, flags: c_int, mode: c_uint) -> c_int {
            let next = real!($symbol as unsafe extern "C" fn(c_int, *const c_char, c_int, c_uint) -> c_int);
            // SAFETY: the caller's arguments, unchanged.
            unsafe { open_device(path, flags).unwrap_or_else(|| next(dir, path, flags, mode)) }
        }
    )*};
}
openat!(openat = c"openat", openat64 = c"openat64");

/// Variants used by programs built with `_FORTIFY_SOURCE`.
macro_rules! open_2 {
    ($($name:ident = $symbol:literal),*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(path: *const c_char, flags: c_int) -> c_int {
            let next = real!($symbol as unsafe extern "C" fn(*const c_char, c_int) -> c_int);
            // SAFETY: the caller's arguments, unchanged.
            unsafe { open_device(path, flags).unwrap_or_else(|| next(path, flags)) }
        }
    )*};
}
open_2!(__open_2 = c"__open_2", __open64_2 = c"__open64_2");

fn is_ours(fd: c_int) -> bool {
    // SAFETY: `peer` is large enough for any Unix socket address.
    unsafe {
        let mut peer: libc::sockaddr_un = std::mem::zeroed();
        let mut len = size_of::<libc::sockaddr_un>() as u32;
        let (mut kind, mut kind_len) = (0 as c_int, size_of::<c_int>() as u32);
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_TYPE, (&raw mut kind).cast(), &mut kind_len) == 0
            && kind == libc::SOCK_SEQPACKET
            && libc::getpeername(fd, (&raw mut peer).cast(), &mut len) == 0
            && CStr::from_ptr(peer.sun_path.as_ptr()).to_bytes() == SOCKET.as_bytes()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ioctl(fd: c_int, request: c_ulong, arg: *mut c_void) -> c_int {
    let next = real!(c"ioctl" as unsafe extern "C" fn(c_int, c_ulong, *mut c_void) -> c_int);
    // SAFETY: the caller's arguments, unchanged.
    let result = unsafe { next(fd, request, arg) };
    // A socket rejects the driver's own requests. Write them down: they have to be implemented.
    if result < 0 && is_ours(fd) {
        // SAFETY: always valid on Linux.
        let errno = unsafe { *libc::__errno_location() };
        _ = connect(&format!("ioctl {request:#x} on descriptor {fd}"), libc::O_CLOEXEC);
        unsafe { *libc::__errno_location() = errno };
    }
    result
}
