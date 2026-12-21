fn main() {
    // Where Homebrew keeps libmpv.
    if cfg!(target_os = "macos") {
        println!("cargo:rustc-link-search=/opt/homebrew/lib");
    }
}
