mod small;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
compile_error!("the desktop shell only supports Windows, Linux and macOS");

/// Shared `gpu-next` HDR/Dolby Vision, scaling, debanding, and dithering defaults
/// tuned for both 4K HDR/DV movies and SDR/HDR animation.
#[cfg(any(target_os = "macos", windows))]
pub(super) fn gpu_next_quality_options() -> Vec<(&'static str, String)> {
    vec![
        ("tone-mapping", "spline".into()),
        ("hdr-compute-peak", "yes".into()),
        ("allow-delayed-peak-detect", "yes".into()),
        ("gamut-mapping-mode", "perceptual".into()),
        ("scale", "ewa_lanczossharp".into()),
        ("cscale", "ewa_lanczossharp".into()),
        ("dscale", "mitchell".into()),
        ("correct-downscaling", "yes".into()),
        ("linear-downscaling", "yes".into()),
        ("sigmoid-upscaling", "yes".into()),
        ("deband", "yes".into()),
        ("deband-iterations", "1".into()),
        ("deband-threshold", "32".into()),
        ("deband-range", "16".into()),
        ("deband-grain", "16".into()),
        ("dither-depth", "auto".into()),
        ("temporal-dither", "yes".into()),
    ]
}

#[cfg(unix)]
pub fn total_memory() -> Option<u64> {
    // SAFETY: sysconf only reads system values.
    let (pages, size) = unsafe {
        (
            libc::sysconf(libc::_SC_PHYS_PAGES),
            libc::sysconf(libc::_SC_PAGESIZE),
        )
    };
    (pages > 0 && size > 0).then(|| pages as u64 * size as u64)
}

/// Only the Mac app picks what draws the video, and switches the display's HDR for it.
#[cfg(not(target_os = "macos"))]
mod fixed_video {
    use aiostreams_desktop_core::playback::Fit;

    pub fn update_hdr(_gamma: Option<String>, _primaries: Option<String>) {}

    pub fn fit_video(fit: Fit) -> Fit {
        fit
    }

    pub fn video_outputs() -> (Vec<&'static str>, &'static str, &'static str) {
        (Vec::new(), "mpv", "mpv")
    }

    pub fn choose_video_output(_output: &str) {}

    pub fn relaunch() -> bool {
        false
    }
}
#[cfg(not(target_os = "macos"))]
pub use fixed_video::*;

/// Only Windows has a graphics card upscaler that mpv can ask for.
#[cfg(not(windows))]
mod no_super_resolution {
    use aiostreams_desktop_core::upscale::DisplayProbe;

    pub fn check_super_resolution() {}

    pub fn super_resolution() -> bool {
        false
    }

    pub fn display_probe(_video: &super::VideoSurface) -> Option<DisplayProbe> {
        None
    }
}
#[cfg(not(windows))]
pub use no_super_resolution::*;
