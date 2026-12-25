//! A stand-in for a head unit's vendor GPU driver.
//!
//! The library exports the EGL 1.4 and OpenGL ES 3.2 symbols and draws nothing itself: every
//! call goes to `hul-gl-host` over a Unix socket. It is loaded into the head unit software's own
//! process, next to that software's own (old) C library, which is why it has no dependencies
//! beyond std and why the real OpenGL implementation lives in another process.
//!
//! Each client thread has its own connection, mirroring the one-context-per-thread rule of EGL.

mod call;
mod egl;
mod generated;
mod manual;
mod state;
