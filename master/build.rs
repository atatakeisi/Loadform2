fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "master_dir",
        "load_catalog_local",
        "save_catalog_local",
        "load_publish_key_local",
        "save_case_local",
        "list_cases_local",
        "load_case_local",
        "save_plate_photo_local",
        "open_storage_dir",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("Tauri app permission manifest");
}
