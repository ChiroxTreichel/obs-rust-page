fn main() {
    println!("cargo:rerun-if-changed=src/interop.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cc::Build::new()
            .file("src/interop.c")
            .flag_if_supported("/std:c17")
            .compile("interop");
        for lib in ["d3d11", "dxguid", "opengl32"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
