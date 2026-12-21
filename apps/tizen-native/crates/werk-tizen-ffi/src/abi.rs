use std::ffi::{c_char, c_void};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WerkKey {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Enter = 4,
    Back = 5,
    Play = 6,
    Pause = 7,
    PlayPause = 8,
    Stop = 9,
    FastForward = 10,
    Rewind = 11,
    ChannelUp = 12,
    ChannelDown = 13,
    PreviousChannel = 14,
    Info = 15,
    Guide = 16,
    Red = 17,
    Green = 18,
    Yellow = 19,
    Blue = 20,
    Exit = 21,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WerkLifecycle {
    Pause = 0,
    Resume = 1,
    LowMemory = 2,
    Terminate = 3,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WerkSfx {
    Chime = 0,
    Focus = 1,
    Confirm = 2,
    Back = 3,
}

#[repr(C)]
pub struct WerkHostConfig {
    pub data_dir: *const c_char,
    pub cache_dir: *const c_char,
    pub res_dir: *const c_char,
    pub tizen_version: *const c_char,
    pub model_name: *const c_char,
    pub device_id: *const c_char,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WerkHostCallbacks {
    pub user_data: *mut c_void,
    pub gl_get_proc_address:
        Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_void>,
    pub gl_make_current: Option<unsafe extern "C" fn(*mut c_void) -> bool>,
    pub gl_swap_buffers: Option<unsafe extern "C" fn(*mut c_void) -> bool>,
    pub request_redraw: Option<unsafe extern "C" fn(*mut c_void)>,
    pub sfx_play: Option<unsafe extern "C" fn(*mut c_void, WerkSfx)>,
    pub app_exit: Option<unsafe extern "C" fn(*mut c_void)>,
    pub player_open: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *const c_char, // url
            *const c_char, // user_agent
            *const c_char, // cookie
            i32,           // start_ms
            bool,          // use_blank_srt
        ),
    >,
    pub player_set_paused: Option<unsafe extern "C" fn(*mut c_void, bool)>,
    pub player_seek: Option<unsafe extern "C" fn(*mut c_void, i32)>,
    pub player_set_audio_track: Option<unsafe extern "C" fn(*mut c_void, i32)>,
    pub player_set_display_mode: Option<unsafe extern "C" fn(*mut c_void, u8)>,
    pub player_set_speed: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    pub player_stop: Option<unsafe extern "C" fn(*mut c_void)>,
}

// Safety: C host callbacks are thread-safe or marshaled back onto EcoreMainloop by the .NET host.
unsafe impl Send for WerkHostCallbacks {}
unsafe impl Sync for WerkHostCallbacks {}
