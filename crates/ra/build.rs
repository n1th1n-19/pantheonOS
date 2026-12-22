fn main() {
    // Glyphs are rendered at build time, so the phone needs no font files.
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer);
    slint_build::compile_with_config("ui/ra.slint", config).expect("ui/ra.slint");
}
