fn main() {
    // On macOS, embed Info.plist into the dev binary so CoreBluetooth /
    // ScreenCaptureKit see our usage descriptions and prompt for permission.
    // In a packaged .app, the plist comes from the bundler; this branch only
    // matters for `cargo run` / `tauri dev`.
    #[cfg(target_os = "macos")]
    {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
            .expect("CARGO_MANIFEST_DIR set by cargo");
        let plist_path = format!("{manifest_dir}/Info.plist");
        // Only embed if the file exists; harmless during a fresh checkout.
        if std::path::Path::new(&plist_path).exists() {
            println!("cargo:rerun-if-changed=Info.plist");
            // Two -Wl args, one per linker flag, because rustc-link-arg only
            // takes a single argument and the linker expects them split.
            println!(
                "cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,{plist_path}"
            );
        }
    }

    tauri_build::build()
}
