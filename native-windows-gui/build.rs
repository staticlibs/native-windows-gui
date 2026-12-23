fn main() {
    // `SHCreateItemFromParsingName` is not declared by winapi
    if std::env::var_os("CARGO_FEATURE_FILE_DIALOG").is_some() {
        println!("cargo:rustc-link-lib=dylib=shell32");
    }

    println!("cargo:rerun-if-changed=build.rs");
}
