//! The few socket calls the standard library lacks.

use std::io;
use std::mem::{size_of, zeroed};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

fn check(result: isize) -> io::Result<usize> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result as usize) }
}

fn address(path: &Path) -> io::Result<libc::sockaddr_un> {
    // SAFETY: all zeroes is a valid sockaddr_un.
    let mut a: libc::sockaddr_un = unsafe { zeroed() };
    a.sun_family = libc::AF_UNIX as u16;
    let bytes = path.as_os_str().as_bytes();
    if bytes.len() >= a.sun_path.len() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "socket path too long"));
    }
    for (to, from) in a.sun_path.iter_mut().zip(bytes) {
        *to = *from as _;
    }
    Ok(a)
}

fn socket(flags: i32) -> io::Result<OwnedFd> {
    // SAFETY: a new descriptor that nobody else owns.
    unsafe {
        let fd = check(libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | flags, 0) as isize)?;
        Ok(OwnedFd::from_raw_fd(fd as RawFd))
    }
}

/// `flags`: `SOCK_CLOEXEC`, `SOCK_NONBLOCK`.
pub fn connect(path: &Path, flags: i32) -> io::Result<OwnedFd> {
    let (fd, a) = (socket(flags)?, address(path)?);
    // SAFETY: `a` is a valid address of the given size.
    unsafe {
        check(libc::connect(fd.as_raw_fd(), (&raw const a).cast(), size_of::<libc::sockaddr_un>() as u32)
            as isize)?
    };
    Ok(fd)
}

pub fn listen(path: &Path) -> io::Result<OwnedFd> {
    let (fd, a) = (socket(libc::SOCK_CLOEXEC)?, address(path)?);
    // SAFETY: as in `connect`.
    unsafe {
        check(
            libc::bind(fd.as_raw_fd(), (&raw const a).cast(), size_of::<libc::sockaddr_un>() as u32) as isize
        )?;
        check(libc::listen(fd.as_raw_fd(), 64) as isize)?;
    }
    Ok(fd)
}

pub fn accept(listener: &OwnedFd) -> io::Result<OwnedFd> {
    // SAFETY: the peer's address is not requested; the new descriptor is ours.
    unsafe {
        let fd = libc::accept(listener.as_raw_fd(), std::ptr::null_mut(), std::ptr::null_mut());
        Ok(OwnedFd::from_raw_fd(check(fd as isize)? as RawFd))
    }
}

pub fn send(fd: &OwnedFd, message: &[u8]) -> io::Result<()> {
    // SAFETY: the buffer is valid for its length.
    unsafe { check(libc::send(fd.as_raw_fd(), message.as_ptr().cast(), message.len(), libc::MSG_NOSIGNAL))? };
    Ok(())
}

/// Reads one message. Returns its real length, which may exceed the buffer; 0 when the peer left.
pub fn receive(fd: &OwnedFd, buffer: &mut [u8]) -> io::Result<usize> {
    // SAFETY: the buffer is valid for its length.
    unsafe { check(libc::recv(fd.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len(), libc::MSG_TRUNC)) }
}
