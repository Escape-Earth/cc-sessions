fn main() {
    emit_product_version();
    #[cfg(feature = "desktop")]
    {
        println!("cargo:rerun-if-changed=tauri.conf.json");
        println!("cargo:rerun-if-changed=icons/32x32.png");
        println!("cargo:rerun-if-changed=icons/128x128.png");
        println!("cargo:rerun-if-changed=icons/128x128@2x.png");
        println!("cargo:rerun-if-changed=icons/icon.icns");
        println!("cargo:rerun-if-changed=icons/icon.ico");
        tauri_build::build()
    }
}

/// 应用显示的版本来自 package.json。它可以是 X.Y.Z.N，而 Cargo 只能写三位 X.Y.Z。
fn emit_product_version() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let package_json = manifest_dir.join("../package.json");
    println!("cargo:rerun-if-changed={}", package_json.display());
    let manifest = std::fs::read_to_string(&package_json).expect("read package.json");
    let version = manifest
        .lines()
        .find_map(|line| {
            let trimmed = line.trim().trim_end_matches(',');
            trimmed
                .strip_prefix("\"version\":")
                .map(str::trim)
                .and_then(|value| value.strip_prefix('"'))
                .and_then(|value| value.strip_suffix('"'))
        })
        .expect("package.json version");
    if version.is_empty() || version.contains([' ', '\n', '\r']) {
        panic!("invalid package.json version");
    }
    println!("cargo:rustc-env=CC_SESSIONS_VERSION={version}");
}
