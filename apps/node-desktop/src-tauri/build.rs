fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "dashboard",
            "save_settings",
            "start_node",
            "stop_node",
            "import_object",
        ]),
    ))
    .expect("configure desktop command permissions");
}
