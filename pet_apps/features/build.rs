fn main() {
    if std::env::var("TARGET").unwrap().starts_with("wasm32") {
        return;
    }
    println!("cargo:rerun-if-changed=migrations");
    tauri_build::build();
}
