fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "master_dir",
        "save_case_local",
        "list_cases_local",
        "load_case_local",
        "save_plate_photo_local",
        "open_storage_dir",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("Tauri app permission manifest");
}
