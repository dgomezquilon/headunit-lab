//! Argument sizes that depend on enum values. Counts are in elements unless the name says bytes.

/// Values written by `glGetFloatv` / `glGetBooleanv` / `glGetIntegerv` for ordinary state.
/// Lists of formats have no fixed size and are answered by the host with a counted array.
pub fn state(pname: u32) -> i32 {
    match pname {
        // VIEWPORT, SCISSOR_BOX, COLOR_CLEAR_VALUE, COLOR_WRITEMASK, BLEND_COLOR
        0x0BA2 | 0x0C10 | 0x0C22 | 0x0C23 | 0x8005 => 4,
        // DEPTH_RANGE, MAX_VIEWPORT_DIMS, ALIASED_POINT_SIZE_RANGE, ALIASED_LINE_WIDTH_RANGE
        0x0B70 | 0x0D3A | 0x846D | 0x846E => 2,
        _ => 1,
    }
}

/// For the format lists, the state holding how many entries they have.
pub fn list_count_of(pname: u32) -> Option<u32> {
    match pname {
        0x86A3 => Some(0x86A2), // COMPRESSED_TEXTURE_FORMATS
        0x87FF => Some(0x87FE), // PROGRAM_BINARY_FORMATS
        0x8DF8 => Some(0x8DF9), // SHADER_BINARY_FORMATS
        _ => None,
    }
}

pub fn program_param(pname: u32) -> i32 {
    if pname == 0x8267 { 3 } else { 1 } // COMPUTE_WORK_GROUP_SIZE
}

pub fn tex_param(pname: u32) -> i32 {
    if pname == 0x1004 { 4 } else { 1 } // TEXTURE_BORDER_COLOR
}

pub fn clear_buffer(buffer: u32) -> i32 {
    if buffer == 0x1800 { 4 } else { 1 } // COLOR
}

pub fn vertex_attrib(pname: u32) -> i32 {
    if pname == 0x8626 { 4 } else { 1 } // CURRENT_VERTEX_ATTRIB
}

/// Bytes of one component (or one packed pixel) of a vertex or index type.
pub fn type_bytes(ty: u32) -> Option<usize> {
    Some(match ty {
        0x1400 | 0x1401 => 1,                   // BYTE, UNSIGNED_BYTE
        0x1402 | 0x1403 | 0x140B => 2,          // SHORT, UNSIGNED_SHORT, HALF_FLOAT
        0x1404 | 0x1405 | 0x1406 | 0x140C => 4, // INT, UNSIGNED_INT, FLOAT, FIXED
        _ => return None,
    })
}

/// Bytes of one vertex attribute with `components` components.
pub fn attrib_bytes(components: i32, ty: u32) -> Option<usize> {
    match ty {
        0x8368 | 0x8D9F => Some(4), // (UNSIGNED_)INT_2_10_10_10_REV
        _ => Some(usize::try_from(components).ok()? * type_bytes(ty)?),
    }
}

/// Bytes of one pixel, or `None` for a combination OpenGL ES does not have.
pub fn pixel_bytes(format: u32, ty: u32) -> Option<usize> {
    match ty {
        0x8033 | 0x8034 | 0x8363 | 0x8D61 => return Some(2), // 4444, 5551, 565, HALF_FLOAT_OES
        // 2_10_10_10_REV, 24_8, 10F_11F_11F_REV, 5_9_9_9_REV
        0x8368 | 0x84FA | 0x8C3B | 0x8C3E => return Some(4),
        0x8DAD => return Some(8), // FLOAT_32_UNSIGNED_INT_24_8_REV
        _ => {}
    }
    let components = match format {
        // RED, RED_INTEGER, ALPHA, LUMINANCE, DEPTH_COMPONENT, STENCIL_INDEX
        0x1903 | 0x8D94 | 0x1906 | 0x1909 | 0x1902 | 0x1901 => 1,
        0x8227 | 0x8228 | 0x190A => 2, // RG, RG_INTEGER, LUMINANCE_ALPHA
        0x1907 | 0x8D98 => 3,          // RGB, RGB_INTEGER
        0x1908 | 0x8D99 | 0x80E1 => 4, // RGBA, RGBA_INTEGER, BGRA_EXT
        _ => return None,
    };
    Some(components * type_bytes(ty)?)
}

/// `glPixelStorei` state that changes how much client memory an image call touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelStore {
    pub alignment: i32,
    pub row_length: i32,
    pub image_height: i32,
    pub skip_pixels: i32,
    pub skip_rows: i32,
    pub skip_images: i32,
}

impl Default for PixelStore {
    fn default() -> Self {
        Self { alignment: 4, row_length: 0, image_height: 0, skip_pixels: 0, skip_rows: 0, skip_images: 0 }
    }
}

/// Where the rows of a 2D image sit in client memory.
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    pub len: usize,
    count: usize,
    first: usize,
    stride: usize,
}

impl Rows {
    pub fn offsets(self) -> impl Iterator<Item = usize> {
        (0..self.count).map(move |i| self.first + i * self.stride)
    }
}

impl PixelStore {
    pub fn rows(&self, w: i32, h: i32, format: u32, ty: u32) -> Option<Rows> {
        let n = |v: i32| usize::try_from(v.max(0)).unwrap_or(0);
        let pixel = pixel_bytes(format, ty)?;
        let row_pixels = if self.row_length > 0 { n(self.row_length) } else { n(w) };
        let stride = (row_pixels * pixel).next_multiple_of(n(self.alignment).max(1));
        let first = n(self.skip_rows) * stride + n(self.skip_pixels) * pixel;
        Some(Rows { len: n(w) * pixel, count: n(h), first, stride })
    }

    /// Bytes from the client pointer to the end of the last pixel the call touches.
    pub fn image_bytes(&self, w: i32, h: i32, d: i32, format: u32, ty: u32) -> Option<usize> {
        if w <= 0 || h <= 0 || d <= 0 {
            return Some(0);
        }
        let n = |v: i32| usize::try_from(v).ok();
        let pixel = pixel_bytes(format, ty)?;
        let row_pixels = if self.row_length > 0 { n(self.row_length)? } else { n(w)? };
        let rows = if self.image_height > 0 { n(self.image_height)? } else { n(h)? };
        let stride = row_pixels.checked_mul(pixel)?.next_multiple_of(n(self.alignment)?.max(1));
        let image = stride.checked_mul(rows)?;
        image
            .checked_mul(n(self.skip_images)? + n(d)? - 1)?
            .checked_add(stride.checked_mul(n(self.skip_rows)? + n(h)? - 1)?)?
            .checked_add((n(self.skip_pixels)? + n(w)?).checked_mul(pixel)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RGBA: u32 = 0x1908;
    const RGB: u32 = 0x1907;
    const UBYTE: u32 = 0x1401;

    #[test]
    fn tight_and_padded_images() {
        let store = PixelStore::default();
        assert_eq!(store.image_bytes(4, 2, 1, RGBA, UBYTE), Some(32));
        // 3 RGB pixels are 9 bytes, padded to 12; the last row is not padded.
        assert_eq!(store.image_bytes(3, 2, 1, RGB, UBYTE), Some(12 + 9));
        let tight = PixelStore { alignment: 1, ..store };
        assert_eq!(tight.image_bytes(3, 2, 1, RGB, UBYTE), Some(18));
        assert_eq!(store.image_bytes(0, 2, 1, RGB, UBYTE), Some(0));
    }

    #[test]
    fn sub_rectangles_of_an_atlas() {
        let store = PixelStore { row_length: 10, skip_rows: 2, skip_pixels: 1, ..Default::default() };
        assert_eq!(store.image_bytes(4, 3, 1, RGBA, UBYTE), Some(4 * 40 + 5 * 4));
    }

    #[test]
    fn rows_skip_the_padding() {
        let rows = PixelStore::default().rows(3, 2, RGB, UBYTE).unwrap();
        assert_eq!((rows.len, rows.offsets().collect::<Vec<_>>()), (9, vec![0, 12]));
    }

    #[test]
    fn packed_formats_ignore_the_component_count() {
        assert_eq!(pixel_bytes(RGB, 0x8363), Some(2));
        assert_eq!(pixel_bytes(RGBA, 0x1406), Some(16));
        assert_eq!(pixel_bytes(0xdead, UBYTE), None);
    }

    #[test]
    fn oversized_images_do_not_wrap() {
        let store = PixelStore { skip_images: i32::MAX, ..Default::default() };
        assert_eq!(store.image_bytes(i32::MAX, i32::MAX, i32::MAX, RGBA, 0x1406), None);
    }
}
