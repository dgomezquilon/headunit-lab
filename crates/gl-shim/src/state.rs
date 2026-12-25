//! The little GL state the shim must know to tell pointers from buffer offsets.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use hul_gl_proto::sizes::PixelStore;

pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const PIXEL_PACK_BUFFER: u32 = 0x88EB;
pub const PIXEL_UNPACK_BUFFER: u32 = 0x88EC;

/// Vertex data in application memory, from `glVertexAttribPointer` without a bound buffer.
#[derive(Clone, Copy)]
pub struct ClientAttrib {
    pub size: i32,
    pub ty: u32,
    pub normalized: u8,
    pub stride: i32,
    pub address: usize,
}

pub struct Mapping {
    pub offset: isize,
    pub access: u32,
    pub data: Box<[u8]>,
}

#[derive(Default)]
pub struct Context {
    pub array_buffer: u32,
    pub pack_buffer: u32,
    pub unpack_buffer: u32,
    pub vertex_array: u32,
    /// The element buffer belongs to the vertex array, not to the context.
    pub element_buffers: HashMap<u32, u32>,
    pub client_attribs: BTreeMap<u32, ClientAttrib>,
    /// Bit per attribute of the default vertex array, the only one that allows client memory.
    pub enabled: u64,
    pub pack: PixelStore,
    pub unpack: PixelStore,
    pub mappings: HashMap<u32, Mapping>,
}

impl Context {
    pub fn element_buffer(&self) -> u32 {
        self.element_buffers.get(&self.vertex_array).copied().unwrap_or(0)
    }

    pub fn bind(&mut self, target: u32, buffer: u32) {
        match target {
            ARRAY_BUFFER => self.array_buffer = buffer,
            ELEMENT_ARRAY_BUFFER => {
                self.element_buffers.insert(self.vertex_array, buffer);
            }
            PIXEL_PACK_BUFFER => self.pack_buffer = buffer,
            PIXEL_UNPACK_BUFFER => self.unpack_buffer = buffer,
            _ => {}
        }
    }

    /// Deleting a buffer unbinds it.
    pub fn forget_buffer(&mut self, buffer: u32) {
        let current = self.vertex_array;
        for bound in [&mut self.array_buffer, &mut self.pack_buffer, &mut self.unpack_buffer]
            .into_iter()
            .chain(self.element_buffers.get_mut(&current))
        {
            if *bound == buffer {
                *bound = 0;
            }
        }
    }

    pub fn pixel_store(&mut self, pname: u32, value: i32) {
        match pname {
            0x0CF5 => self.unpack.alignment = value,
            0x0CF2 => self.unpack.row_length = value,
            0x806E => self.unpack.image_height = value,
            0x0CF3 => self.unpack.skip_rows = value,
            0x0CF4 => self.unpack.skip_pixels = value,
            0x806D => self.unpack.skip_images = value,
            0x0D05 => self.pack.alignment = value,
            0x0D02 => self.pack.row_length = value,
            0x0D03 => self.pack.skip_rows = value,
            0x0D04 => self.pack.skip_pixels = value,
            _ => {}
        }
    }

    /// Client arrays a draw call will read.
    pub fn active_client_attribs(&self) -> Vec<(u32, ClientAttrib)> {
        if self.vertex_array != 0 {
            return Vec::new();
        }
        let on = |i: u32| i < 64 && self.enabled & (1 << i) != 0;
        self.client_attribs.iter().filter(|(i, _)| on(**i)).map(|(i, a)| (*i, *a)).collect()
    }
}

pub type SharedContext = Arc<Mutex<Context>>;

thread_local! {
    static CURRENT: RefCell<Option<SharedContext>> = const { RefCell::new(None) };
}

pub fn set_current(ctx: Option<SharedContext>) {
    CURRENT.with(|c| *c.borrow_mut() = ctx);
}

/// Runs `f` on this thread's context. Without one GL calls have no effect, so neither does `f`.
pub fn with<R: Default>(f: impl FnOnce(&mut Context) -> R) -> R {
    let current = CURRENT.with(|c| c.borrow().clone());
    current.map(|c| f(&mut lock(&c))).unwrap_or_default()
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_buffer_follows_the_vertex_array() {
        let mut c = Context::default();
        c.bind(ELEMENT_ARRAY_BUFFER, 7);
        c.vertex_array = 3;
        assert_eq!(c.element_buffer(), 0);
        c.bind(ELEMENT_ARRAY_BUFFER, 8);
        c.vertex_array = 0;
        assert_eq!(c.element_buffer(), 7);
        c.forget_buffer(7);
        assert_eq!(c.element_buffer(), 0);
        c.vertex_array = 3;
        assert_eq!(c.element_buffer(), 8);
    }

    #[test]
    fn only_enabled_arrays_of_the_default_vertex_array_are_read() {
        let mut c = Context::default();
        let a = ClientAttrib { size: 2, ty: 0x1406, normalized: 0, stride: 0, address: 16 };
        c.client_attribs.insert(1, a);
        assert!(c.active_client_attribs().is_empty());
        c.enabled = 0b10;
        assert_eq!(c.active_client_attribs().len(), 1);
        c.vertex_array = 1;
        assert!(c.active_client_attribs().is_empty());
    }
}
