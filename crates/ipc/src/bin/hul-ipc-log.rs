//! `hul-ipc-log`: prints what the unit's programs write to their IPC devices.
//!
//! One line per message: connection number, length and contents in hexadecimal. Nothing is
//! answered.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::path::Path;
    use std::{fs, thread};

    use hul_ipc::{SOCKET, seqpacket};

    _ = fs::remove_file(SOCKET); // left behind by a previous run
    let listener = seqpacket::listen(Path::new(SOCKET))?;
    println!("listening on {SOCKET}");
    for connection in 1.. {
        let fd = seqpacket::accept(&listener)?;
        thread::spawn(move || {
            let mut buffer = vec![0; 256 << 10];
            let mut first = true;
            while let Ok(n @ 1..) = seqpacket::receive(&fd, &mut buffer) {
                let data = &buffer[..n.min(buffer.len())];
                if std::mem::take(&mut first) {
                    println!("#{connection} {}", String::from_utf8_lossy(data));
                } else {
                    let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
                    println!("#{connection} {n} bytes {hex}");
                }
            }
            println!("#{connection} closed");
        });
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("hul-ipc-log only works on Linux, next to the unit's programs");
    std::process::exit(1);
}
