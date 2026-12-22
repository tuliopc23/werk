//! Links the static libass that `scripts/build-libass.sh` makes.

use std::path::PathBuf;

fn main() -> Result<(), String> {
    let env = |name: &str| std::env::var(name).map_err(|e| format!("{name}: {e}"));
    let kind = if env("CARGO_CFG_TARGET_ARCH")? == "arm" {
        "arm"
    } else {
        "host"
    };
    let libass = PathBuf::from(env("CARGO_MANIFEST_DIR")?)
        .join("../../target/libass")
        .join(kind);
    if !libass.join("lib/libass.a").exists() {
        return Err(format!("run `sh scripts/build-libass.sh {kind}` first"));
    }
    println!("cargo:rerun-if-changed={}", libass.join(".stamp").display());
    println!(
        "cargo:rustc-link-search=native={}",
        libass.join("lib").display()
    );
    for lib in ["ass", "harfbuzz", "fribidi", "freetype"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if env("CARGO_CFG_TARGET_OS")? == "macos" {
        println!("cargo:rustc-link-lib=iconv");
    }
    Ok(())
}
