//! What the shim and the host agree on: one opcode per OpenGL ES function, a few extra ones for
//! EGL, and the size rules for arguments whose length is implied by other arguments.

mod generated;
pub mod sizes;

pub use generated::{NAMES, SPEC_HASH, op};

/// Opcodes that are not OpenGL functions. They live far above the generated range.
pub mod ext {
    pub const HELLO: u16 = 0x8000;
    pub const CREATE_CONTEXT: u16 = 0x8001;
    pub const DESTROY_CONTEXT: u16 = 0x8002;
    pub const CREATE_SURFACE: u16 = 0x8003;
    pub const DESTROY_SURFACE: u16 = 0x8004;
    pub const MAKE_CURRENT: u16 = 0x8005;
    pub const SWAP: u16 = 0x8006;
    /// Vertex data the application keeps in its own memory instead of in a buffer object.
    pub const CLIENT_ATTRIB: u16 = 0x8007;
    /// Reads a range of a bound buffer, to back `glMapBufferRange`.
    pub const READ_BUFFER: u16 = 0x8008;
    pub const REPLY: u16 = 0xffff;
}

pub const DEFAULT_SOCKET: &str = "/run/hul/gl.sock";
pub const SOCKET_ENV: &str = "HUL_GL_SOCKET";

/// Name of an opcode, for logs.
pub fn name(op: u16) -> &'static str {
    match op {
        ext::HELLO => "hello",
        ext::CREATE_CONTEXT => "eglCreateContext",
        ext::DESTROY_CONTEXT => "eglDestroyContext",
        ext::CREATE_SURFACE => "eglCreateSurface",
        ext::DESTROY_SURFACE => "eglDestroySurface",
        ext::MAKE_CURRENT => "eglMakeCurrent",
        ext::SWAP => "eglSwapBuffers",
        ext::CLIENT_ATTRIB => "client vertex data",
        ext::READ_BUFFER => "read buffer",
        _ => NAMES.get(op as usize).copied().unwrap_or("unknown"),
    }
}
