fn main() {
    println!("cargo:rerun-if-changed=native/sys.cpp");
    println!("cargo:rerun-if-changed=assets/auufc.ico");
    cc::Build::new()
        .cpp(true)
        .flag("/std:c++17")
        .flag("/utf-8")
        .flag("/EHsc")
        .file("native/sys.cpp")
        .compile("auufc_native");
    for lib in ["advapi32", "shell32", "user32", "kernel32", "gdi32"] {
        println!("cargo:rustc-link-lib={lib}");
    }
    let release = format!("AUUFC BETA v{}", env!("CARGO_PKG_VERSION"));
    winresource::WindowsResource::new()
        .set_icon("assets/auufc.ico")
        .set("ProductName", &release)
        .set_version_info(
            winresource::VersionInfo::FILEFLAGS,
            winresource::VersionInfo::VS_FF_PRERELEASE,
        )
        .set("FileDescription", &release)
        .compile()
        .unwrap();
}
