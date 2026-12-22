//! Compiles the remuxer and links it to the static FFmpeg that
//! `scripts/build-ffmpeg.sh` makes.

use std::path::PathBuf;

fn main() -> Result<(), String> {
    let env = |name: &str| std::env::var(name).map_err(|e| format!("{name}: {e}"));
    let kind = if env("CARGO_CFG_TARGET_ARCH")? == "arm" {
        "arm"
    } else {
        "host"
    };
    let ffmpeg = PathBuf::from(env("CARGO_MANIFEST_DIR")?)
        .join("../../target/ffmpeg")
        .join(kind);
    if !ffmpeg.join("lib/libavformat.a").exists() {
        return Err(format!("run `sh scripts/build-ffmpeg.sh {kind}` first"));
    }
    println!("cargo:rerun-if-changed=c");
    println!("cargo:rerun-if-changed={}", ffmpeg.join(".stamp").display());
    cc::Build::new()
        .files(["c/dts_remux.c", "c/engine.c"])
        .include("c")
        .include(ffmpeg.join("include"))
        .define("NV_DTS_FFMPEG", None)
        .define("NV_TPK", None)
        .warnings(false)
        .try_compile("werk_remux")
        .map_err(|e| e.to_string())?;
    println!(
        "cargo:rustc-link-search=native={}",
        ffmpeg.join("lib").display()
    );
    for lib in ["avformat", "avcodec", "swresample", "avutil"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    Ok(())
}
