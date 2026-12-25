//! What `hul-ipc-shim` and the program at the other end of its sockets share.

/// Where `hul-ipc-log` listens.
pub const SOCKET: &str = "/run/hul/ipc.sock";

pub const DEVICES: [&str; 2] = ["/dev/csr", "/dev/css"];

#[cfg(target_os = "linux")]
pub mod seqpacket;
