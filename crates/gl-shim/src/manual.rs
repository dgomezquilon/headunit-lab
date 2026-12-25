//! Entry points that need client state, or whose memory cannot be sized from the arguments alone.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;

use hul_gl_proto::{ext, op, sizes};
use hul_wire::Writer;

use crate::call::*;
use crate::state::{self, ClientAttrib, ELEMENT_ARRAY_BUFFER, Mapping, lock};

const MAP_WRITE: u32 = 0x2;
const MAP_READ: u32 = 0x1;
const MAP_INVALIDATE: u32 = 0x4 | 0x8;
const MAP_FLUSH_EXPLICIT: u32 = 0x10;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glBindBuffer(target: u32, buffer: u32) {
    state::with(|c| c.bind(target, buffer));
    send(op::glBindBuffer, |w| {
        w.put(target).put(buffer);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glDeleteBuffers(n: i32, buffers: *const u32) {
    let buffers = unsafe { input(buffers, count(n)) };
    state::with(|c| buffers.unwrap_or_default().iter().for_each(|b| c.forget_buffer(*b)));
    send(op::glDeleteBuffers, |w| {
        w.slice(buffers);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glBindVertexArray(array: u32) {
    state::with(|c| c.vertex_array = array);
    send(op::glBindVertexArray, |w| {
        w.put(array);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glDeleteVertexArrays(n: i32, arrays: *const u32) {
    let arrays = unsafe { input(arrays, count(n)) };
    state::with(|c| {
        for a in arrays.unwrap_or_default().iter().filter(|a| **a != 0) {
            c.element_buffers.remove(a);
            if c.vertex_array == *a {
                c.vertex_array = 0;
            }
        }
    });
    send(op::glDeleteVertexArrays, |w| {
        w.slice(arrays);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glPixelStorei(pname: u32, param: i32) {
    state::with(|c| c.pixel_store(pname, param));
    send(op::glPixelStorei, |w| {
        w.put(pname).put(param);
    });
}

fn enable(opcode: u16, index: u32, on: bool) {
    state::with(|c| {
        if c.vertex_array == 0 && index < 64 {
            c.enabled = c.enabled & !(1 << index) | (on as u64) << index;
        }
    });
    send(opcode, |w| {
        w.put(index);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glEnableVertexAttribArray(index: u32) {
    enable(op::glEnableVertexAttribArray, index, true);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glDisableVertexAttribArray(index: u32) {
    enable(op::glDisableVertexAttribArray, index, false);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glVertexAttribPointer(
    index: u32,
    size: i32,
    type_: u32,
    normalized: u8,
    stride: i32,
    pointer: *const c_void,
) {
    let address = pointer as usize;
    let client = state::with(|c| {
        let client = c.array_buffer == 0 && c.vertex_array == 0 && address != 0;
        if client {
            c.client_attribs.insert(index, ClientAttrib { size, ty: type_, normalized, stride, address });
        } else if c.vertex_array == 0 {
            c.client_attribs.remove(&index);
        }
        client
    });
    // Client data is only read, and sent, by the draw call that uses it.
    if !client {
        send(op::glVertexAttribPointer, |w| {
            w.put(index).put(size).put(type_).put(normalized).put(stride).put(address as u64);
        });
    }
}

/// Sends the first `vertices` vertices of every client array in use.
unsafe fn send_client_attribs(vertices: usize) {
    for (index, a) in state::with(|c| c.active_client_attribs()) {
        let Some(element) = sizes::attrib_bytes(a.size, a.ty) else { continue };
        let stride = if a.stride == 0 { element } else { count(a.stride) };
        let len = if vertices == 0 { 0 } else { (vertices - 1) * stride + element };
        // SAFETY: the application promised this much vertex data by drawing with it.
        let data = unsafe { std::slice::from_raw_parts(a.address as *const u8, len) };
        send(ext::CLIENT_ATTRIB, |w| {
            w.put(index).put(a.size).put(a.ty).put(a.normalized).put(a.stride).bytes(Some(data));
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glDrawArrays(mode: u32, first: i32, n: i32) {
    unsafe { send_client_attribs(count(first) + count(n)) };
    send(op::glDrawArrays, |w| {
        w.put(mode).put(first).put(n);
    });
}

fn highest_index(indices: &[u8], ty: u32) -> usize {
    let max = match ty {
        0x1401 => indices.iter().map(|i| *i as u32).max(),
        0x1403 => indices.as_chunks().0.iter().map(|b| u16::from_ne_bytes(*b) as u32).max(),
        _ => indices.as_chunks().0.iter().map(|b| u32::from_ne_bytes(*b)).max(),
    };
    max.unwrap_or(0) as usize
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glDrawElements(mode: u32, n: i32, type_: u32, indices: *const c_void) {
    let len = count(n) * sizes::type_bytes(type_).unwrap_or(0);
    let (buffered, needs_vertices) =
        state::with(|c| (c.element_buffer() != 0, !c.active_client_attribs().is_empty()));
    let client = if buffered { None } else { unsafe { input(indices.cast::<u8>(), len) } };
    if needs_vertices && len > 0 {
        let from_buffer;
        let used = match client {
            Some(c) => c,
            None => {
                from_buffer = read_buffer(ELEMENT_ARRAY_BUFFER, indices as isize, len);
                &from_buffer
            }
        };
        unsafe { send_client_attribs(highest_index(used, type_) + 1) };
    }
    send(op::glDrawElements, |w| {
        w.put(mode).put(n).put(type_).put(indices as u64).bytes(client);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glShaderSource(
    shader: u32,
    n: i32,
    string: *const *const c_char,
    length: *const i32,
) {
    let mut source = Vec::new();
    for i in 0..if string.is_null() { 0 } else { count(n) } {
        // SAFETY: the GL contract gives `n` strings, and `n` lengths when `length` is not null.
        unsafe {
            let text = *string.add(i);
            let len = if length.is_null() { -1 } else { *length.add(i) };
            source.extend_from_slice(
                match len {
                    0.. => input(text.cast::<u8>(), count(len)),
                    _ => c_bytes(text),
                }
                .unwrap_or_default(),
            );
        }
    }
    send(op::glShaderSource, |w| {
        w.put(shader).bytes(Some(&source));
    });
}

/// Strings returned to the application live forever, like the driver's own.
fn cached_string(name: u32, index: u32, fetch: impl FnOnce() -> Option<CString>) -> *mut c_void {
    static STRINGS: Mutex<Option<HashMap<(u32, u32), CString>>> = Mutex::new(None);
    let mut strings = lock(&STRINGS);
    let strings = strings.get_or_insert_default();
    if let std::collections::hash_map::Entry::Vacant(e) = strings.entry((name, index)) {
        match fetch() {
            Some(s) => e.insert(s),
            None => return null_mut(),
        };
    }
    strings[&(name, index)].as_ptr() as *mut c_void
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glGetString(name: u32) -> *mut c_void {
    cached_string(name, u32::MAX, || {
        sync(op::glGetString, |w| _ = w.put(name), |r| CString::new(r.bytes().ok()??).ok())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glGetStringi(name: u32, index: u32) -> *mut c_void {
    cached_string(name, index, || {
        sync(op::glGetStringi, |w| _ = w.put(name).put(index), |r| CString::new(r.bytes().ok()??).ok())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glGetIntegerv(pname: u32, data: *mut i32) {
    sync(op::glGetIntegerv, |w| _ = w.put(pname), |r| unsafe { copy_out(r, data) });
}

/// Where an image call finds its pixels.
enum Pixels<'a> {
    Offset(u64),
    Memory(Option<&'a [u8]>),
}

impl Pixels<'_> {
    fn put(&self, w: &mut Writer) {
        match self {
            Self::Offset(o) => w.put(1u8).put(*o),
            Self::Memory(m) => w.put(0u8).bytes(*m),
        };
    }
}

unsafe fn upload<'a>(size: [i32; 3], format: u32, ty: u32, pixels: *const c_void) -> Option<Pixels<'a>> {
    let (buffer, store) = state::with(|c| (c.unpack_buffer, c.unpack));
    if buffer != 0 {
        return Some(Pixels::Offset(pixels as u64));
    }
    let Some(len) = store.image_bytes(size[0], size[1], size[2], format, ty) else {
        eprintln!("[hul-gl] skipping an image with unknown format {format:#x}/{ty:#x}");
        return None;
    };
    Some(Pixels::Memory(unsafe { input(pixels.cast(), len) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glTexImage2D(
    target: u32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    border: i32,
    format: u32,
    type_: u32,
    pixels: *const c_void,
) {
    let Some(data) = (unsafe { upload([width, height, 1], format, type_, pixels) }) else { return };
    send(op::glTexImage2D, |w| {
        w.put(target).put(level).put(internalformat).put(width).put(height).put(border);
        data.put(w.put(format).put(type_));
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glTexSubImage2D(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    type_: u32,
    pixels: *const c_void,
) {
    let Some(data) = (unsafe { upload([width, height, 1], format, type_, pixels) }) else { return };
    send(op::glTexSubImage2D, |w| {
        w.put(target).put(level).put(xoffset).put(yoffset).put(width).put(height);
        data.put(w.put(format).put(type_));
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glTexImage3D(
    target: u32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    depth: i32,
    border: i32,
    format: u32,
    type_: u32,
    pixels: *const c_void,
) {
    let Some(data) = (unsafe { upload([width, height, depth], format, type_, pixels) }) else { return };
    send(op::glTexImage3D, |w| {
        w.put(target).put(level).put(internalformat).put(width).put(height).put(depth).put(border);
        data.put(w.put(format).put(type_));
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glTexSubImage3D(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    zoffset: i32,
    width: i32,
    height: i32,
    depth: i32,
    format: u32,
    type_: u32,
    pixels: *const c_void,
) {
    let Some(data) = (unsafe { upload([width, height, depth], format, type_, pixels) }) else { return };
    send(op::glTexSubImage3D, |w| {
        w.put(target).put(level).put(xoffset).put(yoffset).put(zoffset);
        w.put(width).put(height).put(depth);
        data.put(w.put(format).put(type_));
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glReadPixels(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    type_: u32,
    pixels: *mut c_void,
) {
    let (buffer, store) = state::with(|c| (c.pack_buffer, c.pack));
    let Some(rows) = store.rows(width, height, format, type_) else {
        eprintln!("[hul-gl] cannot read pixels as {format:#x}/{type_:#x}");
        return;
    };
    let target = if buffer != 0 { pixels as u64 } else { 0 };
    let fill = |w: &mut Writer| {
        w.put(x).put(y).put(width).put(height).put(format).put(type_);
        w.put((buffer != 0) as u8).put(target);
    };
    // The host answers with tightly packed rows; padding in the caller's memory is left alone.
    sync(op::glReadPixels, fill, |r| {
        let Ok(Some(data)) = r.bytes() else { return };
        for (row, range) in data.chunks_exact(rows.len.max(1)).zip(rows.offsets()) {
            // SAFETY: the pixel store rules make the caller's buffer cover every row.
            unsafe { std::ptr::copy_nonoverlapping(row.as_ptr(), pixels.cast::<u8>().add(range), row.len()) };
        }
    });
}

fn read_buffer(target: u32, offset: isize, len: usize) -> Vec<u8> {
    let mut data = sync(
        ext::READ_BUFFER,
        |w| _ = w.put(target).put(offset).put(len as u64),
        |r| r.bytes().ok().flatten().map(<[u8]>::to_vec).unwrap_or_default(),
    );
    data.resize(len, 0);
    data
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glMapBufferRange(
    target: u32,
    offset: isize,
    length: isize,
    access: u32,
) -> *mut c_void {
    let len = count(length);
    if len == 0 || offset < 0 {
        return null_mut();
    }
    let keep = access & MAP_READ != 0 || access & MAP_INVALIDATE == 0;
    let mut data = if keep { read_buffer(target, offset, len) } else { vec![0; len] }.into_boxed_slice();
    let address = data.as_mut_ptr();
    let mapped = state::with(|c| {
        c.mappings.insert(target, Mapping { offset, access, data });
        true
    });
    if mapped { address.cast() } else { null_mut() }
}

fn write_buffer(target: u32, offset: isize, data: &[u8]) {
    send(op::glBufferSubData, |w| {
        w.put(target).put(offset).put(data.len() as isize).bytes(Some(data));
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glFlushMappedBufferRange(target: u32, offset: isize, length: isize) {
    state::with(|c| {
        let Some(m) = c.mappings.get(&target) else { return };
        let start = count(offset);
        if let Some(data) = m.data.get(start..start.saturating_add(count(length))) {
            write_buffer(target, m.offset + offset, data);
        }
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glUnmapBuffer(target: u32) -> u8 {
    let Some(m) = state::with(|c| c.mappings.remove(&target)) else { return 0 };
    if m.access & MAP_WRITE != 0 && m.access & MAP_FLUSH_EXPLICIT == 0 {
        write_buffer(target, m.offset, &m.data);
    }
    1
}

// Other threads may rely on commands being done after these, and they use other connections.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glFlush() {
    sync(op::glFlush, |_| {}, |_| {});
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn glFinish() {
    sync(op::glFinish, |_| {}, |_| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_index_reads_every_index_type() {
        assert_eq!(highest_index(&[1, 9, 3], 0x1401), 9);
        let shorts: Vec<u8> = [5u16, 700, 2].iter().flat_map(|i| i.to_ne_bytes()).collect();
        assert_eq!(highest_index(&shorts, 0x1403), 700);
        assert_eq!(highest_index(&[], 0x1405), 0);
    }
}
