//! Off-screen contexts and surfaces from the system's EGL.

use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::io;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use libloading::Library;

use crate::gl::Gl;

type Ptr = *mut c_void;

const NONE: i32 = 0x3038;
const PLATFORM_SURFACELESS_MESA: u32 = 0x31DD;
const OPENGL_ES_API: u32 = 0x30A0;
const MAX_SIZE: i32 = 4096;

struct Fns {
    get_proc_address: unsafe extern "C" fn(*const c_char) -> *const c_void,
    initialize: unsafe extern "C" fn(Ptr, *mut i32, *mut i32) -> u32,
    bind_api: unsafe extern "C" fn(u32) -> u32,
    choose_config: unsafe extern "C" fn(Ptr, *const i32, *mut Ptr, i32, *mut i32) -> u32,
    create_context: unsafe extern "C" fn(Ptr, Ptr, Ptr, *const i32) -> Ptr,
    destroy_context: unsafe extern "C" fn(Ptr, Ptr) -> u32,
    create_pbuffer: unsafe extern "C" fn(Ptr, Ptr, *const i32) -> Ptr,
    destroy_surface: unsafe extern "C" fn(Ptr, Ptr) -> u32,
    make_current: unsafe extern "C" fn(Ptr, Ptr, Ptr, Ptr) -> u32,
}

#[derive(Clone, Copy)]
pub struct Surface {
    ptr: Ptr,
    pub width: i32,
    pub height: i32,
    /// Frames of window surfaces are published; the others are scratch space.
    pub window: bool,
}

// SAFETY: EGL objects are plain handles; EGL itself is thread-safe.
unsafe impl Send for Surface {}

#[derive(Clone, Copy)]
struct Context(Ptr);
unsafe impl Send for Context {}

pub struct Egl {
    fns: Fns,
    display: Ptr,
    config: Ptr,
    window_size: (i32, i32),
    contexts: Mutex<HashMap<u32, Context>>,
    surfaces: Mutex<HashMap<u32, Surface>>,
    next_id: AtomicU32,
    pub(crate) gl: Gl,
    _libs: [Library; 2],
}

// SAFETY: as above; the raw pointers are handles owned by the EGL library.
unsafe impl Send for Egl {}
unsafe impl Sync for Egl {}

fn err(what: impl Into<String>) -> io::Error {
    io::Error::other(what.into())
}

impl Egl {
    /// `window_size` is the size of the emulated screen.
    pub fn open(window_size: (i32, i32)) -> io::Result<Self> {
        // SAFETY: loading the system's OpenGL libraries, which have no special requirements.
        let open = |name: &str| unsafe { Library::new(name) }.map_err(|e| err(format!("{name}: {e}")));
        let (egl, gles) = (open("libEGL.so.1")?, open("libGLESv2.so.2")?);
        macro_rules! sym {
            ($name:literal) => {
                // SAFETY: the field types above are the EGL 1.4 signatures.
                *unsafe { egl.get($name) }.map_err(|e| err(e.to_string()))?
            };
        }
        let fns = Fns {
            get_proc_address: sym!(b"eglGetProcAddress\0"),
            initialize: sym!(b"eglInitialize\0"),
            bind_api: sym!(b"eglBindAPI\0"),
            choose_config: sym!(b"eglChooseConfig\0"),
            create_context: sym!(b"eglCreateContext\0"),
            destroy_context: sym!(b"eglDestroyContext\0"),
            create_pbuffer: sym!(b"eglCreatePbufferSurface\0"),
            destroy_surface: sym!(b"eglDestroySurface\0"),
            make_current: sym!(b"eglMakeCurrent\0"),
        };
        // SAFETY: EGL calls with valid arguments, per specification.
        let (display, config) = unsafe {
            let f = (fns.get_proc_address)(c"eglGetPlatformDisplayEXT".as_ptr());
            if f.is_null() {
                return Err(err("this EGL has no platform displays"));
            }
            let get_display: unsafe extern "C" fn(u32, Ptr, *const i32) -> Ptr = std::mem::transmute(f);
            let display = get_display(PLATFORM_SURFACELESS_MESA, null_mut(), std::ptr::null());
            if display.is_null() || (fns.initialize)(display, null_mut(), null_mut()) == 0 {
                return Err(err("cannot open a surfaceless EGL display (is Mesa installed?)"));
            }
            (fns.bind_api)(OPENGL_ES_API);
            #[rustfmt::skip]
            let want = [
                0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, // RGBA
                0x3025, 24, 0x3026, 8,                      // depth, stencil
                0x3033, 1,                                  // SURFACE_TYPE: pbuffer
                0x3040, 0x40,                               // RENDERABLE_TYPE: ES 3
                NONE,
            ];
            let (mut config, mut n) = (null_mut(), 0);
            if (fns.choose_config)(display, want.as_ptr(), &mut config, 1, &mut n) == 0 || n == 0 {
                return Err(err("no RGBA8888 OpenGL ES 3 configuration"));
            }
            (display, config)
        };
        let gl = Gl::load(|name| {
            let c = CString::new(*name).expect("no NUL in function names");
            // SAFETY: only the address is taken here.
            unsafe {
                match gles.get::<*const c_void>(c.as_bytes_with_nul()) {
                    Ok(p) => *p,
                    Err(_) => (fns.get_proc_address)(c.as_ptr()),
                }
            }
        });
        Ok(Self {
            fns,
            display,
            config,
            window_size,
            contexts: Mutex::default(),
            surfaces: Mutex::default(),
            next_id: AtomicU32::new(1),
            gl,
            _libs: [egl, gles],
        })
    }

    fn id(&self) -> u32 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn create_context(&self, share: u32) -> Option<u32> {
        let mut contexts = self.contexts.lock().unwrap();
        let share = if share == 0 { null_mut() } else { contexts.get(&share)?.0 };
        // SAFETY: the display, configuration and shared context are alive.
        let ptr = unsafe {
            (self.fns.bind_api)(OPENGL_ES_API); // per thread
            (self.fns.create_context)(self.display, self.config, share, [0x3098, 3, NONE].as_ptr())
        };
        let id = self.id();
        (!ptr.is_null()).then(|| contexts.insert(id, Context(ptr)))?;
        Some(id)
    }

    pub fn destroy_context(&self, id: u32) {
        if let Some(c) = self.contexts.lock().unwrap().remove(&id) {
            // SAFETY: EGL defers this while the context is current somewhere.
            unsafe { (self.fns.destroy_context)(self.display, c.0) };
        }
    }

    pub fn create_surface(&self, window: bool, width: i32, height: i32) -> Option<(u32, Surface)> {
        let (width, height) = if window { self.window_size } else { (width.max(1), height.max(1)) };
        if width > MAX_SIZE || height > MAX_SIZE {
            return None;
        }
        // SAFETY: valid display, configuration and attribute list.
        let ptr = unsafe {
            (self.fns.create_pbuffer)(
                self.display,
                self.config,
                [0x3057, width, 0x3056, height, NONE].as_ptr(),
            )
        };
        let (id, surface) = (self.id(), Surface { ptr, width, height, window });
        (!ptr.is_null()).then(|| self.surfaces.lock().unwrap().insert(id, surface))?;
        Some((id, surface))
    }

    pub fn destroy_surface(&self, id: u32) {
        if let Some(s) = self.surfaces.lock().unwrap().remove(&id) {
            // SAFETY: as in destroy_context.
            unsafe { (self.fns.destroy_surface)(self.display, s.ptr) };
        }
    }

    /// Binds a context to this thread. Returns its surface, or an error for unknown ids.
    pub fn make_current(&self, context: u32, surface: u32) -> Option<Option<Surface>> {
        let context = match context {
            0 => null_mut(),
            id => self.contexts.lock().unwrap().get(&id)?.0,
        };
        let surface = match surface {
            0 => None,
            id => Some(*self.surfaces.lock().unwrap().get(&id)?),
        };
        let s = surface.map_or(null_mut(), |s| s.ptr);
        // SAFETY: handles come from the tables above.
        let ok = unsafe {
            (self.fns.bind_api)(OPENGL_ES_API);
            (self.fns.make_current)(self.display, s, s, context)
        };
        (ok != 0).then_some(surface)
    }
}
