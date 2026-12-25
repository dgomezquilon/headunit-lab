//! Joins stdin/stdout to a Unix socket.
//!
//! The lab's container has no network, so viewers reach it with
//! `docker exec -i lab hul-relay /run/hul/display.sock`.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::thread;

fn pump(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut buf = vec![0; 256 << 10];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buf[..n])?;
        to.flush()?;
    }
}

fn run(path: &str) -> io::Result<()> {
    let socket = UnixStream::connect(path)?;
    let up = socket.try_clone()?;
    let reader = socket.try_clone()?;
    thread::spawn(move || {
        _ = pump(io::stdin().lock(), &up);
        // The viewer hung up: end the whole relay, not just this direction.
        _ = up.shutdown(Shutdown::Both);
    });
    pump(reader, io::stdout().lock())
}

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: hul-relay SOCKET");
        return ExitCode::from(2);
    };
    match run(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hul-relay: {path}: {e}");
            ExitCode::FAILURE
        }
    }
}
