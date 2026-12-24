use tauri::Manager;

#[tauri::command]
pub fn list_installed(app: tauri::AppHandle) -> Vec<String> {
    let Ok(root) = app.path().app_data_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(root.join("versions")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().join(".installed").exists())
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .collect();
    out.sort();
    out
}
