//! Sending calls to the host, and the pointer helpers used by the generated entry points.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::{CStr, c_char, c_void};
use std::io::{self, BufWriter, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;

use hul_gl_proto::{DEFAULT_SOCKET, SOCKET_ENV, SPEC_HASH, ext, name};
use hul_wire::{Reader, Scalar, Writer, read_message, write_message};

/// Address of an exported function.
pub struct Proc(pub *const c_void);
// SAFETY: it only ever holds addresses of functions.
unsafe impl Sync for Proc {}

struct Conn {
    out: BufWriter<UnixStream>,
    input: UnixStream,
    args: Writer,
    reply: Vec<u8>,
}

enum Link {
    Untried,
    Up(Conn),
    /// The host is gone. Calls become no-ops, as they would after a lost context.
    Down,
}

thread_local! {
    static LINK: RefCell<Link> = const { RefCell::new(Link::Untried) };
}

impl Conn {
    fn open() -> io::Result<Self> {
        let path = std::env::var_os(SOCKET_ENV).unwrap_or_else(|| DEFAULT_SOCKET.into());
        let input = UnixStream::connect(path)?;
        let out = BufWriter::with_capacity(64 << 10, input.try_clone()?);
        let mut conn = Self { out, input, args: Writer::new(), reply: Vec::new() };
        conn.args.put(SPEC_HASH);
        conn.post(ext::HELLO)?;
        conn.wait()?;
        if Reader::new(&conn.reply).get::<u8>()? != 1 {
            return Err(io::Error::other("hul-gl-host was built from a different version"));
        }
        Ok(conn)
    }

    fn post(&mut self, op: u16) -> io::Result<()> {
        write_message(&mut self.out, op, self.args.as_slice())
    }

    fn wait(&mut self) -> io::Result<()> {
        self.out.flush()?;
        match read_message(&mut self.input, &mut self.reply)? {
            Some(ext::REPLY) => Ok(()),
            Some(op) => Err(io::Error::other(format!("unexpected message {op:#x}"))),
            None => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

fn with_conn(op: u16, f: impl FnOnce(&mut Conn) -> io::Result<()>) -> bool {
    // try_with: GL calls made while the thread is being torn down are dropped.
    let done = LINK.try_with(|link| {
        let mut link = link.borrow_mut();
        if matches!(*link, Link::Untried) {
            *link = match Conn::open() {
                Ok(conn) => Link::Up(conn),
                Err(e) => {
                    eprintln!("[hul-gl] cannot reach hul-gl-host: {e}");
                    Link::Down
                }
            };
        }
        let Link::Up(conn) = &mut *link else { return false };
        match f(conn) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("[hul-gl] connection lost in {}: {e}", name(op));
                *link = Link::Down;
                false
            }
        }
    });
    done.unwrap_or(false)
}

/// Queues a call that has no result.
pub fn send(op: u16, fill: impl FnOnce(&mut Writer)) {
    with_conn(op, |c| {
        c.args.clear();
        fill(&mut c.args);
        c.post(op)
    });
}

/// Makes a call and hands its answer to `read`. If the host is gone the answer is empty, so
/// `read` has to cope with missing values.
pub fn sync<R>(op: u16, fill: impl FnOnce(&mut Writer), read: impl FnOnce(&mut Reader) -> R) -> R {
    let mut reply = Vec::new();
    with_conn(op, |c| {
        c.args.clear();
        fill(&mut c.args);
        c.post(op)?;
        c.wait()?;
        std::mem::swap(&mut reply, &mut c.reply);
        Ok(())
    });
    let result = read(&mut Reader::new(&reply));
    // Hand the allocation back for the next call.
    with_conn(op, |c| {
        std::mem::swap(&mut reply, &mut c.reply);
        Ok(())
    });
    result
}

/// Reports a function we export but do not implement, once.
pub fn unsupported(op: u16) {
    static SEEN: Mutex<Option<HashSet<u16>>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.get_or_insert_default().insert(op) {
        eprintln!("[hul-gl] {} is not implemented, ignoring it", name(op));
    }
}

/// An element count from a GL argument. Negative means the call is an error; the host's GL will
/// report it, we only must not read memory for it.
pub fn count(n: impl TryInto<usize>) -> usize {
    n.try_into().unwrap_or(0)
}

pub unsafe fn input<'a, T: Scalar>(p: *const T, n: usize) -> Option<&'a [T]> {
    // SAFETY: the GL contract makes `p` valid for `n` elements when it is not null.
    (!p.is_null()).then(|| unsafe { std::slice::from_raw_parts(p, n) })
}

pub unsafe fn c_bytes<'a>(p: *const c_char) -> Option<&'a [u8]> {
    // SAFETY: the GL contract makes `p` a C string when it is not null.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_bytes())
}

/// Room behind an output pointer; `u32::MAX` stands for a null pointer.
pub fn output_len<T>(p: *mut T, n: usize) -> u32 {
    if p.is_null() { u32::MAX } else { n as u32 }
}

/// Copies the next array of the answer to the caller. The host never sends more elements than
/// `output_len` announced.
pub unsafe fn copy_out<T: Scalar>(r: &mut Reader, p: *mut T) {
    if let Ok(Some(values)) = r.slice::<T>()
        && !p.is_null()
    {
        // SAFETY: see above; `p` has room for the announced number of elements.
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), p, values.len()) };
    }
}
