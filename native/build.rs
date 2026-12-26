fn main() {
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("omp.rc"), format!("1 ICON \"{}/../src-tauri/icons/icon.ico\"\n", std::env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/"))).unwrap();
    embed_resource::compile(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("omp.rc"), embed_resource::NONE).manifest_optional().unwrap();
}
