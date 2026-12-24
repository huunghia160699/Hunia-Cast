fn main() {
    println!("cargo:rerun-if-env-changed=HUNIA_CAST_UPDATE_BASE_URL");
    println!("cargo:rerun-if-env-changed=HUNIA_CAST_UPDATE_PUBLIC_KEY");
    tauri_build::build();
}
