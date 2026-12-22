// A build that can't compile the interface must stop.
#[allow(clippy::expect_used)]
fn main() {
    // Where phone setup meets, as the web build reads it from `werk.json`.
    println!("cargo:rerun-if-changed=../../../../werk.json");
    let werk = std::fs::read_to_string("../../../../werk.json").unwrap_or_default();
    for (key, name) in [("pairRelay", "WERK_PAIR_RELAY"), ("webUrl", "WERK_WEB_URL")] {
        let value = werk
            .split_once(&format!("\"{key}\""))
            .and_then(|(_, rest)| rest.split_once(':'))
            .and_then(|(_, rest)| rest.trim_start().strip_prefix('"'))
            .and_then(|rest| rest.split_once('"'))
            .map_or("", |(value, _)| value);
        println!("cargo:rustc-env={name}={value}");
    }
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent-dark".into())
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/app.slint", config).expect("the interface compiles");
}
