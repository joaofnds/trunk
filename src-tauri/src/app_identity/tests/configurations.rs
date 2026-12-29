use std::path::Path;

pub(super) fn declared_identifiers() -> Vec<(String, String)> {
    let src_tauri = Path::new(env!("CARGO_MANIFEST_DIR"));
    let overrides = std::fs::read_dir(src_tauri.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("tauri.") && name.ends_with(".conf.json")
        });

    std::iter::once(src_tauri.join("tauri.conf.json"))
        .chain(overrides)
        .map(|path| {
            let config: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let identifier = config["identifier"].as_str().unwrap().to_string();

            (path.display().to_string(), identifier)
        })
        .collect()
}
