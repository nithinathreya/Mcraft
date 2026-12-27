fn main() {
    #[cfg(target_os = "macos")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
            println!("cargo:rerun-if-changed=src/security/macos_touchid.m");
            cc::Build::new()
                .file("src/security/macos_touchid.m")
                .flag("-fobjc-arc")
                .compile("mcraft_macos_touchid");
            println!("cargo:rustc-link-lib=framework=LocalAuthentication");
            println!("cargo:rustc-link-lib=framework=Foundation");
        }
    }
    tauri_build::build()
}
