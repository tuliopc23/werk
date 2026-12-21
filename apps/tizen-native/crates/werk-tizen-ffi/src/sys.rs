//! The parts of EFL, Wayland and EGL the window needs, opened by name so that
//! one build runs on every Tizen version.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};

pub type Ptr = *mut c_void;
pub type Callback = unsafe extern "C" fn(Ptr) -> u8;
pub type EventCallback = unsafe extern "C" fn(Ptr, c_int, Ptr) -> u8;

pub const RENEW: u8 = 1;
pub const CANCEL: u8 = 0;
pub const PASS_ON: u8 = 1;

pub const WINDOW_TOPLEVEL: c_int = 1;
pub const KEYGRAB_TOPMOST: c_int = 2;

pub const EGL_OPENGL_ES_API: c_uint = 0x30A0;
pub const EGL_NONE: i32 = 0x3038;
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_ALPHA_SIZE: i32 = 0x3021;
pub const EGL_STENCIL_SIZE: i32 = 0x3026;
pub const EGL_SURFACE_TYPE: i32 = 0x3033;
pub const EGL_WINDOW_BIT: i32 = 0x0004;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;

/// The head of `Ecore_Event_Key`.
#[repr(C)]
pub struct KeyEvent {
    pub keyname: *const c_char,
    pub key: *const c_char,
}

struct Library(Ptr);

impl Library {
    fn open(names: &[&CStr]) -> Result<Self, String> {
        for name in names {
            // SAFETY: a NUL-terminated name; the handle is kept for the
            // process's life.
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
            if !handle.is_null() {
                return Ok(Library(handle));
            }
        }
        Err(format!("the TV has no {names:?}"))
    }

    fn find(&self, name: &str) -> Option<Ptr> {
        let name = CString::new(name).ok()?;
        // SAFETY: a live handle and a NUL-terminated name.
        let symbol = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        (!symbol.is_null()).then_some(symbol)
    }
}

macro_rules! library {
    ($table:ident from [$($so:literal),+] { $(fn $name:ident($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        #[allow(non_snake_case)]
        pub struct $table {
            $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        impl $table {
            pub fn load() -> Result<Self, String> {
                let library = Library::open(&[$($so),+])?;
                Ok($table {
                    $($name: {
                        let symbol = library
                            .find(stringify!($name))
                            .ok_or_else(|| format!("the TV has no {}", stringify!($name)))?;
                        // SAFETY: the symbol is the C function of this signature.
                        unsafe {
                            std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(symbol)
                        }
                    },)*
                })
            }
        }
    };
}

library! {
    Ecore from [c"libecore.so.1"] {
        fn ecore_animator_add(Callback, Ptr) -> Ptr;
        fn ecore_animator_frametime_set(f64);
        fn ecore_timer_add(f64, Callback, Ptr) -> Ptr;
        fn ecore_timer_del(Ptr) -> Ptr;
        fn ecore_event_handler_add(c_int, EventCallback, Ptr) -> Ptr;
        fn ecore_main_loop_thread_safe_call_async(unsafe extern "C" fn(Ptr), Ptr);
    }
}

library! {
    Wl2 from [c"libecore_wl2.so.1"] {
        fn ecore_wl2_init() -> c_int;
        fn ecore_wl2_display_connect(*const c_char) -> Ptr;
        fn ecore_wl2_display_get(Ptr) -> Ptr;
        fn ecore_wl2_window_new(Ptr, Ptr, c_int, c_int, c_int, c_int) -> Ptr;
        fn ecore_wl2_window_show(Ptr);
        fn ecore_wl2_window_surface_get(Ptr) -> Ptr;
        fn ecore_wl2_window_alpha_set(Ptr, u8);
        fn ecore_wl2_window_type_set(Ptr, c_int);
        fn ecore_wl2_window_keygrab_set(Ptr, *const c_char, c_int, c_int, c_int, c_int) -> u8;
    }
}

library! {
    WlEgl from [c"libwayland-egl.so.1", c"libwayland-egl.so"] {
        fn wl_egl_window_create(Ptr, c_int, c_int) -> Ptr;
    }
}

library! {
    Egl from [c"libEGL.so.1", c"libEGL.so"] {
        fn eglGetDisplay(Ptr) -> Ptr;
        fn eglInitialize(Ptr, *mut i32, *mut i32) -> c_uint;
        fn eglBindAPI(c_uint) -> c_uint;
        fn eglChooseConfig(Ptr, *const i32, *mut Ptr, i32, *mut i32) -> c_uint;
        fn eglCreateContext(Ptr, Ptr, Ptr, *const i32) -> Ptr;
        fn eglCreateWindowSurface(Ptr, Ptr, Ptr, *const i32) -> Ptr;
        fn eglMakeCurrent(Ptr, Ptr, Ptr, Ptr) -> c_uint;
        fn eglSwapBuffers(Ptr, Ptr) -> c_uint;
        fn eglSwapInterval(Ptr, i32) -> c_uint;
        fn eglGetProcAddress(*const c_char) -> Ptr;
        fn eglGetError() -> i32;
    }
}

/// GL's own functions: EGL 1.4 need only look up extensions.
pub struct Gles(Library);

impl Gles {
    pub fn load() -> Result<Self, String> {
        Library::open(&[c"libGLESv2.so.2", c"libGLESv2.so"]).map(Gles)
    }

    pub fn find(&self, name: &str) -> Option<Ptr> {
        self.0.find(name)
    }
}

/// The `ECORE_EVENT_KEY_*` numbers, which are variables of the input library.
pub fn key_event_types() -> Result<(c_int, c_int), String> {
    let library = Library::open(&[c"libecore_input.so.1"])?;
    let read = |name: &str| {
        library
            .find(name)
            // SAFETY: the symbol is an `int` the library has set.
            .map(|symbol| unsafe { *(symbol as *const c_int) })
            .ok_or_else(|| format!("the TV has no {name}"))
    };
    Ok((read("ECORE_EVENT_KEY_DOWN")?, read("ECORE_EVENT_KEY_UP")?))
}
