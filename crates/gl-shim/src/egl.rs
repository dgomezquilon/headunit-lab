//! EGL 1.4. Configurations are answered here; contexts and surfaces are the host's.
#![allow(non_snake_case)]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;

use hul_gl_proto::ext;

use crate::call::*;
use crate::generated::PROCS;
use crate::state::{self, SharedContext, lock};

type Handle = *mut c_void;

const TRUE: u32 = 1;
const FALSE: u32 = 0;
const NONE: i32 = 0x3038;
const DONT_CARE: i32 = -1;
const SUCCESS: i32 = 0x3000;
const NOT_INITIALIZED: i32 = 0x3001;
const BAD_ATTRIBUTE: i32 = 0x3004;
const BAD_CONFIG: i32 = 0x3005;
const BAD_CONTEXT: i32 = 0x3006;
const BAD_DISPLAY: i32 = 0x3008;
const BAD_PARAMETER: i32 = 0x300C;
const BAD_SURFACE: i32 = 0x300D;
const WIDTH: i32 = 0x3057;
const HEIGHT: i32 = 0x3056;
const OPENGL_ES_API: u32 = 0x30A0;

/// The one display and the one configuration we offer.
const DISPLAY: usize = 1;
const CONFIG: usize = 1;

/// RGBA8888 with 24-bit depth and 8-bit stencil, for any kind of surface.
const CONFIG_ATTRIBS: &[(i32, i32)] = &[
    (0x3020, 32),               // BUFFER_SIZE
    (0x3021, 8),                // ALPHA_SIZE
    (0x3022, 8),                // BLUE_SIZE
    (0x3023, 8),                // GREEN_SIZE
    (0x3024, 8),                // RED_SIZE
    (0x3025, 24),               // DEPTH_SIZE
    (0x3026, 8),                // STENCIL_SIZE
    (0x3027, NONE),             // CONFIG_CAVEAT
    (0x3028, 1),                // CONFIG_ID
    (0x3029, 0),                // LEVEL
    (0x302A, 4096),             // MAX_PBUFFER_HEIGHT
    (0x302B, 4096 * 4096),      // MAX_PBUFFER_PIXELS
    (0x302C, 4096),             // MAX_PBUFFER_WIDTH
    (0x302D, 1),                // NATIVE_RENDERABLE
    (0x302E, 0x3432_5241),      // NATIVE_VISUAL_ID: DRM fourcc AR24
    (0x302F, NONE),             // NATIVE_VISUAL_TYPE
    (0x3031, 0),                // SAMPLES
    (0x3032, 0),                // SAMPLE_BUFFERS
    (0x3033, 0x1 | 0x2 | 0x4),  // SURFACE_TYPE: pbuffer, pixmap, window
    (0x3034, NONE),             // TRANSPARENT_TYPE
    (0x3039, 0),                // BIND_TO_TEXTURE_RGB
    (0x303A, 0),                // BIND_TO_TEXTURE_RGBA
    (0x303B, 0),                // MIN_SWAP_INTERVAL
    (0x303C, 1),                // MAX_SWAP_INTERVAL
    (0x303D, 0),                // LUMINANCE_SIZE
    (0x303E, 0),                // ALPHA_MASK_SIZE
    (0x303F, 0x308E),           // COLOR_BUFFER_TYPE: RGB_BUFFER
    (0x3040, 0x1 | 0x4 | 0x40), // RENDERABLE_TYPE: ES, ES2, ES3
    (0x3042, 0x4 | 0x40),       // CONFORMANT
];

struct Objects {
    contexts: HashMap<u32, SharedContext>,
    surfaces: HashMap<u32, (i32, i32)>,
}

static OBJECTS: Mutex<Option<Objects>> = Mutex::new(None);

thread_local! {
    static ERROR: Cell<i32> = const { Cell::new(SUCCESS) };
    /// Context and draw surface of this thread.
    static CURRENT: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

fn objects<R>(f: impl FnOnce(&mut Objects) -> R) -> R {
    let mut o = lock(&OBJECTS);
    f(o.get_or_insert_with(|| Objects { contexts: HashMap::new(), surfaces: HashMap::new() }))
}

fn fail<R>(error: i32, result: R) -> R {
    ERROR.set(error);
    result
}

fn handle(id: u32) -> Handle {
    id as usize as Handle
}

fn id(h: Handle) -> u32 {
    h as usize as u32
}

unsafe fn attribs(mut list: *const i32) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    // SAFETY: EGL attribute lists are key/value pairs ending in EGL_NONE.
    unsafe {
        while !list.is_null() && *list != NONE {
            found.push((*list, *list.add(1)));
            list = list.add(2);
        }
    }
    found
}

fn config_attrib(name: i32) -> Option<i32> {
    CONFIG_ATTRIBS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

fn config_satisfies(wanted: &[(i32, i32)]) -> bool {
    wanted.iter().all(|(name, want)| {
        let Some(have) = config_attrib(*name) else { return *name == 0x3041 }; // MATCH_NATIVE_PIXMAP
        match name {
            _ if *want == DONT_CARE => true,
            0x3033 | 0x3040 | 0x3042 => have & want == *want,
            // Sizes and sample counts are minimums.
            0x3020..=0x3026 | 0x302A..=0x302C | 0x3031 | 0x3032 | 0x303D | 0x303E => have >= *want,
            _ => have == *want,
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetDisplay(_native: Handle) -> Handle {
    DISPLAY as Handle
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglInitialize(dpy: Handle, major: *mut i32, minor: *mut i32) -> u32 {
    if dpy as usize != DISPLAY {
        return fail(BAD_DISPLAY, FALSE);
    }
    // Any answer will do: this is where a missing host should surface.
    if !sync(ext::HELLO, |w| _ = w.put(hul_gl_proto::SPEC_HASH), |r| r.get::<u8>() == Ok(1)) {
        return fail(NOT_INITIALIZED, FALSE);
    }
    unsafe {
        if !major.is_null() {
            *major = 1;
        }
        if !minor.is_null() {
            *minor = 4;
        }
    }
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglTerminate(_dpy: Handle) -> u32 {
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetError() -> i32 {
    ERROR.replace(SUCCESS)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglQueryString(_dpy: Handle, name: i32) -> *const c_char {
    let s: &CStr = match name {
        0x3053 => c"headunit-lab",
        0x3054 => c"1.4 headunit-lab",
        0x3055 => c"",
        0x308D => c"OpenGL_ES",
        _ => return fail(BAD_PARAMETER, std::ptr::null()),
    };
    s.as_ptr()
}

unsafe fn give_configs(matches: bool, configs: *mut Handle, size: i32, n: *mut i32) -> u32 {
    if n.is_null() {
        return fail(BAD_PARAMETER, FALSE);
    }
    unsafe {
        if configs.is_null() {
            *n = matches as i32;
        } else {
            *n = (matches && size > 0) as i32;
            if *n == 1 {
                *configs = CONFIG as Handle;
            }
        }
    }
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetConfigs(_dpy: Handle, configs: *mut Handle, size: i32, n: *mut i32) -> u32 {
    unsafe { give_configs(true, configs, size, n) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglChooseConfig(
    _dpy: Handle,
    list: *const i32,
    configs: *mut Handle,
    size: i32,
    n: *mut i32,
) -> u32 {
    unsafe { give_configs(config_satisfies(&attribs(list)), configs, size, n) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetConfigAttrib(_dpy: Handle, config: Handle, name: i32, value: *mut i32) -> u32 {
    if config as usize != CONFIG {
        return fail(BAD_CONFIG, FALSE);
    }
    match config_attrib(name) {
        Some(v) if !value.is_null() => unsafe { *value = v },
        _ => return fail(BAD_ATTRIBUTE, FALSE),
    }
    TRUE
}

/// `window` surfaces are what the user sees; the host picks their size.
fn create_surface(window: bool, width: i32, height: i32) -> Handle {
    let (surface, w, h) = sync(
        ext::CREATE_SURFACE,
        |w| _ = w.put(window as u8).put(width).put(height),
        |r| (r.get().unwrap_or(0u32), r.get().unwrap_or(0i32), r.get().unwrap_or(0i32)),
    );
    if surface == 0 {
        return fail(BAD_PARAMETER, null_mut());
    }
    objects(|o| o.surfaces.insert(surface, (w, h)));
    handle(surface)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglCreateWindowSurface(
    _: Handle,
    _: Handle,
    _window: Handle,
    _: *const i32,
) -> Handle {
    create_surface(true, 0, 0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglCreatePbufferSurface(_: Handle, _: Handle, list: *const i32) -> Handle {
    let list = unsafe { attribs(list) };
    let get = |name| list.iter().find(|(n, _)| *n == name).map_or(0, |(_, v)| *v);
    create_surface(false, get(WIDTH), get(HEIGHT))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglCreatePixmapSurface(_: Handle, _: Handle, _: Handle, _: *const i32) -> Handle {
    fail(BAD_PARAMETER, null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglDestroySurface(_dpy: Handle, surface: Handle) -> u32 {
    if objects(|o| o.surfaces.remove(&id(surface))).is_none() {
        return fail(BAD_SURFACE, FALSE);
    }
    send(ext::DESTROY_SURFACE, |w| _ = w.put(id(surface)));
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglQuerySurface(_dpy: Handle, surface: Handle, name: i32, value: *mut i32) -> u32 {
    let Some((w, h)) = objects(|o| o.surfaces.get(&id(surface)).copied()) else {
        return fail(BAD_SURFACE, FALSE);
    };
    let v = match name {
        WIDTH => w,
        HEIGHT => h,
        0x3028 => 1,      // CONFIG_ID
        0x3086 => 0x3084, // RENDER_BUFFER: BACK_BUFFER
        0x3093 => 0x3095, // SWAP_BEHAVIOR: BUFFER_DESTROYED
        _ => return fail(BAD_ATTRIBUTE, FALSE),
    };
    if !value.is_null() {
        unsafe { *value = v };
    }
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglSurfaceAttrib(_: Handle, _: Handle, _: i32, _: i32) -> u32 {
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglBindTexImage(_: Handle, _: Handle, _: i32) -> u32 {
    fail(BAD_SURFACE, FALSE)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglReleaseTexImage(_: Handle, _: Handle, _: i32) -> u32 {
    fail(BAD_SURFACE, FALSE)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglSwapInterval(_: Handle, _: i32) -> u32 {
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglBindAPI(api: u32) -> u32 {
    if api == OPENGL_ES_API { TRUE } else { fail(BAD_PARAMETER, FALSE) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglQueryAPI() -> u32 {
    OPENGL_ES_API
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglCreateContext(
    _: Handle,
    _config: Handle,
    share: Handle,
    _: *const i32,
) -> Handle {
    // The host always creates an ES 3 context, which also runs ES 2 applications.
    let ctx = sync(ext::CREATE_CONTEXT, |w| _ = w.put(id(share)), |r| r.get().unwrap_or(0u32));
    if ctx == 0 {
        return fail(BAD_CONTEXT, null_mut());
    }
    objects(|o| o.contexts.insert(ctx, SharedContext::default()));
    handle(ctx)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglDestroyContext(_dpy: Handle, ctx: Handle) -> u32 {
    if objects(|o| o.contexts.remove(&id(ctx))).is_none() {
        return fail(BAD_CONTEXT, FALSE);
    }
    send(ext::DESTROY_CONTEXT, |w| _ = w.put(id(ctx)));
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglMakeCurrent(_dpy: Handle, draw: Handle, _read: Handle, ctx: Handle) -> u32 {
    let state = objects(|o| o.contexts.get(&id(ctx)).cloned());
    if !ctx.is_null() && state.is_none() {
        return fail(BAD_CONTEXT, FALSE);
    }
    let ok = sync(ext::MAKE_CURRENT, |w| _ = w.put(id(ctx)).put(id(draw)), |r| r.get::<u8>() == Ok(1));
    if !ok {
        return fail(BAD_SURFACE, FALSE);
    }
    state::set_current(state);
    CURRENT.set((id(ctx), id(draw)));
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetCurrentContext() -> Handle {
    handle(CURRENT.get().0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetCurrentSurface(_which: i32) -> Handle {
    handle(CURRENT.get().1)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetCurrentDisplay() -> Handle {
    if CURRENT.get().0 == 0 { null_mut() } else { DISPLAY as Handle }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglQueryContext(_dpy: Handle, ctx: Handle, name: i32, value: *mut i32) -> u32 {
    if objects(|o| !o.contexts.contains_key(&id(ctx))) {
        return fail(BAD_CONTEXT, FALSE);
    }
    let v = match name {
        0x3028 => 1,                    // CONFIG_ID
        0x3097 => OPENGL_ES_API as i32, // CONTEXT_CLIENT_TYPE
        0x3098 => 3,                    // CONTEXT_CLIENT_VERSION
        0x3086 => 0x3084,               // RENDER_BUFFER: BACK_BUFFER
        _ => return fail(BAD_ATTRIBUTE, FALSE),
    };
    if !value.is_null() {
        unsafe { *value = v };
    }
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglWaitClient() -> u32 {
    unsafe { crate::manual::glFinish() };
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglWaitGL() -> u32 {
    unsafe { eglWaitClient() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglWaitNative(_engine: i32) -> u32 {
    TRUE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglReleaseThread() -> u32 {
    unsafe { eglMakeCurrent(DISPLAY as Handle, null_mut(), null_mut(), null_mut()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglSwapBuffers(_dpy: Handle, surface: Handle) -> u32 {
    let ok = sync(ext::SWAP, |w| _ = w.put(id(surface)), |r| r.get::<u8>() == Ok(1));
    if ok { TRUE } else { fail(BAD_SURFACE, FALSE) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglCopyBuffers(_: Handle, _: Handle, _: Handle) -> u32 {
    fail(BAD_PARAMETER, FALSE)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn eglGetProcAddress(name: *const c_char) -> *const c_void {
    let Some(name) = (unsafe { c_bytes(name) }) else { return std::ptr::null() };
    match PROCS.binary_search_by(|(n, _)| n.as_bytes().cmp(name)) {
        Ok(i) => PROCS[i].1.0,
        Err(_) => std::ptr::null(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_matching_follows_egl_rules() {
        assert!(config_satisfies(&[(0x3024, 5), (0x3025, 16), (0x3040, 0x4), (0x3033, 0x4)]));
        assert!(config_satisfies(&[(0x3031, DONT_CARE)]));
        assert!(!config_satisfies(&[(0x3031, 4)]), "no multisampling");
        assert!(!config_satisfies(&[(0x3040, 0x8)]), "no desktop OpenGL");
    }

    #[test]
    fn every_entry_point_can_be_looked_up() {
        assert!(PROCS.is_sorted_by_key(|(n, _)| *n));
        let find = |n: &CStr| unsafe { eglGetProcAddress(n.as_ptr()) };
        assert_eq!(find(c"glDrawArrays"), crate::manual::glDrawArrays as *const c_void);
        assert!(find(c"glNope").is_null());
    }
}
