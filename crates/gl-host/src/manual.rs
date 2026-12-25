//! Host side of `hul-gl-shim`'s hand-written entry points.

use std::ffi::{CStr, c_char, c_void};
use std::io;

use hul_gl_proto::sizes::{self, PixelStore, pixel_bytes};
use hul_gl_proto::{ext, name, op};
use hul_wire::{DecodeError, MAX_PAYLOAD, Reader, Writer};

use crate::egl::Surface;
use crate::gl::{Gl, gl_call, ptr_or_null};

const ARRAY_BUFFER: u32 = 0x8892;
const ARRAY_BUFFER_BINDING: u32 = 0x8894;
const READ_FRAMEBUFFER: u32 = 0x8CA8;
const READ_FRAMEBUFFER_BINDING: u32 = 0x8CAA;
const PIXEL_PACK_BUFFER: u32 = 0x88EB;
const PIXEL_PACK_BUFFER_BINDING: u32 = 0x88ED;
const PACK_STATE: [u32; 4] = [0x0D05, 0x0D02, 0x0D03, 0x0D04]; // alignment, row length, skips
const RGBA: u32 = 0x1908;
const UNSIGNED_BYTE: u32 = 0x1401;

/// Vertex data the client sent for the next draw call, kept alive for the driver.
pub type ClientArrays = std::collections::HashMap<u32, Vec<u8>>;

pub fn replies(opcode: u16) -> bool {
    matches!(
        opcode,
        op::glGetString
            | op::glGetStringi
            | op::glGetIntegerv
            | op::glReadPixels
            | op::glFlush
            | op::glFinish
            | ext::READ_BUFFER
    )
}

fn get_integer(gl: &Gl, pname: u32) -> io::Result<i32> {
    let mut v = [0i32; 4];
    gl_call!(gl, glGetIntegerv(pname => u32, v.as_mut_ptr() => *mut i32));
    Ok(v[0])
}

/// Pixels of an image call: an offset into the bound buffer, client bytes, or null.
fn pixels<'a>(r: &mut Reader<'a>) -> io::Result<*const c_void> {
    Ok(match r.get::<u8>()? {
        1 => r.get::<u64>()? as usize as *const c_void,
        _ => r.bytes()?.map_or(std::ptr::null(), |b| b.as_ptr().cast()),
    })
}

pub fn dispatch(
    gl: &Gl,
    opcode: u16,
    r: &mut Reader,
    reply: &mut Writer,
    arrays: &mut ClientArrays,
) -> io::Result<()> {
    match opcode {
        op::glBindBuffer => gl_call!(gl, glBindBuffer(r.get()? => u32, r.get()? => u32)),
        op::glBindVertexArray => gl_call!(gl, glBindVertexArray(r.get()? => u32)),
        op::glPixelStorei => gl_call!(gl, glPixelStorei(r.get()? => u32, r.get()? => i32)),
        op::glEnableVertexAttribArray => gl_call!(gl, glEnableVertexAttribArray(r.get()? => u32)),
        op::glDisableVertexAttribArray => gl_call!(gl, glDisableVertexAttribArray(r.get()? => u32)),
        op::glDeleteBuffers => {
            let names = r.slice::<u32>()?;
            let n = names.as_ref().map_or(0, Vec::len) as i32;
            gl_call!(gl, glDeleteBuffers(n => i32, ptr_or_null(&names) => *const u32));
        }
        op::glDeleteVertexArrays => {
            let names = r.slice::<u32>()?;
            let n = names.as_ref().map_or(0, Vec::len) as i32;
            gl_call!(gl, glDeleteVertexArrays(n => i32, ptr_or_null(&names) => *const u32));
        }
        op::glVertexAttribPointer => gl_call!(
            gl,
            glVertexAttribPointer(
                r.get()? => u32, r.get()? => i32, r.get()? => u32, r.get()? => u8, r.get()? => i32,
                r.get::<u64>()? as usize as *const c_void => *const c_void,
            )
        ),
        ext::CLIENT_ATTRIB => {
            let (index, size, ty): (u32, i32, u32) = (r.get()?, r.get()?, r.get()?);
            let (normalized, stride): (u8, i32) = (r.get()?, r.get()?);
            let data = r.bytes()?.unwrap_or_default().to_vec();
            let bound = get_integer(gl, ARRAY_BUFFER_BINDING)? as u32;
            gl_call!(gl, glBindBuffer(ARRAY_BUFFER => u32, 0 => u32));
            gl_call!(gl, glVertexAttribPointer(
                index => u32, size => i32, ty => u32, normalized => u8, stride => i32,
                data.as_ptr().cast() => *const c_void,
            ));
            gl_call!(gl, glBindBuffer(ARRAY_BUFFER => u32, bound => u32));
            arrays.insert(index, data);
        }
        op::glDrawArrays => gl_call!(gl, glDrawArrays(r.get()? => u32, r.get()? => i32, r.get()? => i32)),
        op::glDrawElements => {
            let (mode, n, ty): (u32, i32, u32) = (r.get()?, r.get()?, r.get()?);
            let offset: u64 = r.get()?;
            let indices = r.bytes()?.map_or(offset as usize as *const c_void, |b| b.as_ptr().cast());
            gl_call!(gl, glDrawElements(mode => u32, n => i32, ty => u32, indices => *const c_void));
        }
        op::glShaderSource => {
            let shader: u32 = r.get()?;
            let source = r.bytes()?.unwrap_or_default();
            let (text, len) = (source.as_ptr().cast::<c_char>(), source.len() as i32);
            gl_call!(gl, glShaderSource(shader => u32, 1 => i32, &text => *const *const c_char, &len => *const i32));
        }
        op::glGetString => {
            let s = gl_call!(gl, glGetString(r.get()? => u32) -> *const c_char);
            put_string(s, reply);
        }
        op::glGetStringi => {
            let s = gl_call!(gl, glGetStringi(r.get()? => u32, r.get()? => u32) -> *const c_char);
            put_string(s, reply);
        }
        op::glGetIntegerv => {
            let pname: u32 = r.get()?;
            let n = match sizes::list_count_of(pname) {
                Some(counter) => get_integer(gl, counter)?.clamp(0, 4096),
                None => sizes::state(pname),
            };
            // Room for four even when we expect fewer: a driver extension may write more.
            let mut v = vec![0i32; n.max(4) as usize];
            gl_call!(gl, glGetIntegerv(pname => u32, v.as_mut_ptr() => *mut i32));
            reply.slice(Some(&v[..n as usize]));
        }
        op::glTexImage2D => gl_call!(
            gl,
            glTexImage2D(
                r.get()? => u32, r.get()? => i32, r.get()? => i32, r.get()? => i32, r.get()? => i32,
                r.get()? => i32, r.get()? => u32, r.get()? => u32, pixels(r)? => *const c_void,
            )
        ),
        op::glTexSubImage2D => gl_call!(
            gl,
            glTexSubImage2D(
                r.get()? => u32, r.get()? => i32, r.get()? => i32, r.get()? => i32, r.get()? => i32,
                r.get()? => i32, r.get()? => u32, r.get()? => u32, pixels(r)? => *const c_void,
            )
        ),
        op::glTexImage3D => gl_call!(
            gl,
            glTexImage3D(
                r.get()? => u32, r.get()? => i32, r.get()? => i32, r.get()? => i32, r.get()? => i32,
                r.get()? => i32, r.get()? => i32, r.get()? => u32, r.get()? => u32,
                pixels(r)? => *const c_void,
            )
        ),
        op::glTexSubImage3D => gl_call!(
            gl,
            glTexSubImage3D(
                r.get()? => u32, r.get()? => i32, r.get()? => i32, r.get()? => i32, r.get()? => i32,
                r.get()? => i32, r.get()? => i32, r.get()? => i32, r.get()? => u32, r.get()? => u32,
                pixels(r)? => *const c_void,
            )
        ),
        op::glReadPixels => read_pixels(gl, r, reply)?,
        ext::READ_BUFFER => {
            let (target, offset, len): (u32, isize, u64) = (r.get()?, r.get()?, r.get()?);
            if len as usize > MAX_PAYLOAD {
                return Err(DecodeError::TooLarge.into());
            }
            let p = gl_call!(gl, glMapBufferRange(
                target => u32, offset => isize, len as isize => isize, 1 => u32) -> *const u8);
            if p.is_null() {
                reply.bytes(None);
            } else {
                // SAFETY: the driver just mapped `len` bytes there.
                reply.bytes(Some(unsafe { std::slice::from_raw_parts(p, len as usize) }));
                gl_call!(gl, glUnmapBuffer(target => u32) -> u8);
            }
        }
        op::glFlush => gl_call!(gl, glFlush()),
        op::glFinish => gl_call!(gl, glFinish()),
        _ => return Err(io::Error::other(format!("unexpected call {} ({opcode:#x})", name(opcode)))),
    }
    Ok(())
}

fn put_string(s: *const c_char, reply: &mut Writer) {
    // SAFETY: GL strings are static C strings.
    reply.bytes((!s.is_null()).then(|| unsafe { CStr::from_ptr(s) }.to_bytes()));
}

fn read_pixels(gl: &Gl, r: &mut Reader, reply: &mut Writer) -> io::Result<()> {
    let (x, y, w, h): (i32, i32, i32, i32) = (r.get()?, r.get()?, r.get()?, r.get()?);
    let (format, ty): (u32, u32) = (r.get()?, r.get()?);
    let (to_buffer, offset): (u8, u64) = (r.get()?, r.get()?);
    if to_buffer != 0 {
        read(gl, [x, y, w, h], format, ty, offset as usize as *mut c_void)?;
        reply.bytes(None);
        return Ok(());
    }
    let size = pixel_bytes(format, ty)
        .and_then(|p| p.checked_mul(usize::try_from(w).ok()?)?.checked_mul(usize::try_from(h).ok()?))
        .filter(|n| *n <= MAX_PAYLOAD)
        .ok_or(DecodeError::TooLarge)?;
    let mut data = vec![0u8; size];
    tightly_packed(gl, || read(gl, [x, y, w, h], format, ty, data.as_mut_ptr().cast()))?;
    reply.bytes(Some(&data));
    Ok(())
}

fn read(gl: &Gl, [x, y, w, h]: [i32; 4], format: u32, ty: u32, to: *mut c_void) -> io::Result<()> {
    gl_call!(gl, glReadPixels(
        x => i32, y => i32, w => i32, h => i32, format => u32, ty => u32, to => *mut c_void));
    Ok(())
}

/// Runs `f` with the pack state set to "no padding", then restores the client's.
fn tightly_packed(gl: &Gl, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let mut saved = [0; 4];
    for (pname, old) in PACK_STATE.into_iter().zip(&mut saved) {
        *old = get_integer(gl, pname)?;
        gl_call!(gl, glPixelStorei(pname => u32, (pname == PACK_STATE[0]) as i32 => i32));
    }
    let result = f();
    for (pname, old) in PACK_STATE.into_iter().zip(saved) {
        gl_call!(gl, glPixelStorei(pname => u32, old => i32));
    }
    result
}

/// Copies what is on `surface`, top row first, without the client noticing.
pub fn capture(gl: &Gl, surface: &Surface) -> io::Result<Vec<u8>> {
    let (w, h) = (surface.width, surface.height);
    let framebuffer = get_integer(gl, READ_FRAMEBUFFER_BINDING)? as u32;
    let buffer = get_integer(gl, PIXEL_PACK_BUFFER_BINDING)? as u32;
    let bind = |fb: u32, buf: u32| -> io::Result<()> {
        gl_call!(gl, glBindFramebuffer(READ_FRAMEBUFFER => u32, fb => u32));
        gl_call!(gl, glBindBuffer(PIXEL_PACK_BUFFER => u32, buf => u32));
        Ok(())
    };
    let size =
        PixelStore::default().image_bytes(w, h, 1, RGBA, UNSIGNED_BYTE).ok_or(DecodeError::TooLarge)?;
    let mut data = vec![0u8; size];
    bind(0, 0)?;
    let done = tightly_packed(gl, || read(gl, [0, 0, w, h], RGBA, UNSIGNED_BYTE, data.as_mut_ptr().cast()));
    bind(framebuffer, buffer)?;
    done?;
    flip(&mut data, w as usize * 4);
    Ok(data)
}

/// OpenGL's first row is the bottom one.
fn flip(data: &mut [u8], stride: usize) {
    let mut rows = data.chunks_exact_mut(stride);
    while let (Some(top), Some(bottom)) = (rows.next(), rows.next_back()) {
        top.swap_with_slice(bottom);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn flip_reverses_the_rows() {
        let mut d = [1, 1, 2, 2, 3, 3];
        super::flip(&mut d, 2);
        assert_eq!(d, [3, 3, 2, 2, 1, 1]);
    }
}
