//! A Wayland window of the app's own with an EGL context, drawn by Slint's
//! FemtoVG renderer. The window is transparent where nothing is drawn, so the
//! TV's video, in a window beneath, shows through.

use std::cell::Cell;
use std::error::Error;
use std::ffi::{CStr, c_void};
use std::num::NonZeroU32;
use std::rc::Rc;

use slint::platform::femtovg_renderer::{FemtoVGRenderer, OpenGLInterface};
use slint::platform::{Renderer, WindowAdapter};
use slint::{PhysicalSize, PlatformError};

use crate::keys::GRABBED;
use crate::log;
use crate::sys::*;

struct Surface {
    egl: Egl,
    gles: Gles,
    display: Ptr,
    surface: Ptr,
    context: Ptr,
}

impl Surface {
    fn new(width: u32, height: u32) -> Result<Self, String> {
        let wl2 = Wl2::load()?;
        let wl_egl = WlEgl::load()?;
        let egl = Egl::load()?;
        let gles = Gles::load()?;
        // SAFETY: the calls and their arguments follow EFL's and EGL's
        // contracts, and each result is checked before use.
        unsafe {
            if (wl2.ecore_wl2_init)() == 0 {
                return Err("ecore_wl2 didn't start".into());
            }
            let wayland = (wl2.ecore_wl2_display_connect)(std::ptr::null());
            if wayland.is_null() {
                return Err("no Wayland display".into());
            }
            let window = (wl2.ecore_wl2_window_new)(
                wayland,
                std::ptr::null_mut(),
                0,
                0,
                width as i32,
                height as i32,
            );
            if window.is_null() {
                return Err("no window".into());
            }
            (wl2.ecore_wl2_window_type_set)(window, WINDOW_TOPLEVEL);
            (wl2.ecore_wl2_window_alpha_set)(window, 1);
            (wl2.ecore_wl2_window_show)(window);
            for key in GRABBED {
                if (wl2.ecore_wl2_window_keygrab_set)(
                    window,
                    key.as_ptr(),
                    0,
                    0,
                    0,
                    KEYGRAB_TOPMOST,
                ) == 0
                {
                    log::line(&format!("key not grabbed: {key:?}"));
                }
            }

            let wl_surface = (wl2.ecore_wl2_window_surface_get)(window);
            if wl_surface.is_null() {
                return Err("the window has no surface".into());
            }
            let egl_window = (wl_egl.wl_egl_window_create)(wl_surface, width as i32, height as i32);
            if egl_window.is_null() {
                return Err("no EGL window".into());
            }
            let display = (egl.eglGetDisplay)((wl2.ecore_wl2_display_get)(wayland));
            let mut version = (0, 0);
            if display.is_null()
                || (egl.eglInitialize)(display, &mut version.0, &mut version.1) == 0
            {
                return Err("EGL didn't start".into());
            }
            (egl.eglBindAPI)(EGL_OPENGL_ES_API);
            #[rustfmt::skip]
            let wanted = [
                EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
                EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                EGL_RED_SIZE, 8,
                EGL_GREEN_SIZE, 8,
                EGL_BLUE_SIZE, 8,
                EGL_ALPHA_SIZE, 8,
                EGL_STENCIL_SIZE, 8,
                EGL_NONE,
            ];
            let mut config = std::ptr::null_mut();
            let mut found = 0;
            if (egl.eglChooseConfig)(display, wanted.as_ptr(), &mut config, 1, &mut found) == 0
                || found == 0
            {
                return Err("no EGL configuration with alpha and stencil".into());
            }
            let es2 = [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];
            let context =
                (egl.eglCreateContext)(display, config, std::ptr::null_mut(), es2.as_ptr());
            let surface =
                (egl.eglCreateWindowSurface)(display, config, egl_window, std::ptr::null());
            if context.is_null() || surface.is_null() {
                return Err(format!("EGL error {:#x}", (egl.eglGetError)()));
            }
            if (egl.eglMakeCurrent)(display, surface, surface, context) == 0 {
                return Err(format!("EGL error {:#x}", (egl.eglGetError)()));
            }
            (egl.eglSwapInterval)(display, 1);
            log::line(&format!(
                "window {width}x{height}, EGL {}.{}",
                version.0, version.1
            ));
            Ok(Surface {
                egl,
                gles,
                display,
                surface,
                context,
            })
        }
    }
}

type GlError = Box<dyn Error + Send + Sync>;

// SAFETY: the context is made once, on the thread that draws, and lives as
// long as the renderer.
unsafe impl OpenGLInterface for Surface {
    fn ensure_current(&self) -> Result<(), GlError> {
        // SAFETY: the display, surface and context made in `new`.
        let ok = unsafe {
            (self.egl.eglMakeCurrent)(self.display, self.surface, self.surface, self.context)
        };
        (ok != 0)
            .then_some(())
            .ok_or_else(|| "eglMakeCurrent failed".into())
    }

    fn swap_buffers(&self) -> Result<(), GlError> {
        // SAFETY: the display and surface made in `new`.
        let ok = unsafe { (self.egl.eglSwapBuffers)(self.display, self.surface) };
        (ok != 0)
            .then_some(())
            .ok_or_else(|| "eglSwapBuffers failed".into())
    }

    fn resize(&self, _width: NonZeroU32, _height: NonZeroU32) -> Result<(), GlError> {
        // A TV's screen keeps its size.
        Ok(())
    }

    fn get_proc_address(&self, name: &CStr) -> *const c_void {
        if let Some(found) = name.to_str().ok().and_then(|n| self.gles.find(n)) {
            return found;
        }
        // SAFETY: a NUL-terminated name.
        unsafe { (self.egl.eglGetProcAddress)(name.as_ptr()) }
    }
}

pub struct TvWindow {
    window: slint::Window,
    pub renderer: FemtoVGRenderer,
    size: PhysicalSize,
    /// Set when the interface asks to be drawn again.
    pub dirty: Cell<bool>,
}

impl TvWindow {
    pub fn new(width: u32, height: u32) -> Result<Rc<Self>, PlatformError> {
        let surface = Surface::new(width, height).map_err(PlatformError::Other)?;
        let renderer = FemtoVGRenderer::new(surface)?;
        Ok(Rc::new_cyclic(|weak| TvWindow {
            window: slint::Window::new(weak.clone() as _),
            renderer,
            size: PhysicalSize::new(width, height),
            dirty: Cell::new(true),
        }))
    }
}

impl WindowAdapter for TvWindow {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn size(&self) -> PhysicalSize {
        self.size
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn request_redraw(&self) {
        self.dirty.set(true);
        crate::runloop::wake();
    }
}
