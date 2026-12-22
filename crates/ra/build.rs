fn main() {
    // The font file is embedded whole and drawn at run time, so text the assistant writes (any
    // size, any character in the font) renders; the phone still needs no font files.
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/ra.slint", config).expect("ui/ra.slint");
}
