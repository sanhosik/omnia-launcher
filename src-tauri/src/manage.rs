use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

#[derive(Serialize)]
pub struct JavaInfo {
    kind: String,
    component: String,
    major: u32,
    path: String,
    size_mb: u64,
}

#[derive(Serialize)]
pub struct JavaOption {
    component: String,
    version: String,
}

#[derive(Serialize)]
pub struct VersionDir {
    id: String,
    size_mb: u64,
}

#[derive(Serialize)]
pub struct Storage {
    versions: Vec<VersionDir>,
    shared_mb: u64,
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                total += dir_size(&p);
            } else if let Ok(m) = e.metadata() {
                total += m.len();
            }
        }
    }
    total
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn major_of(version: &str) -> u32 {
    version
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

#[tauri::command]
pub async fn list_java(app: tauri::AppHandle) -> Result<Vec<JavaInfo>, String> {
    let root = crate::data_root(&app)?;
    let mut out: Vec<JavaInfo> = Vec::new();

    if let Ok(entries) = std::fs::read_dir(root.join("runtime")) {
        for e in entries.flatten() {
            let dir = e.path();
            if !dir.join(".installed").exists() {
                continue;
            }
            let component = e.file_name().to_string_lossy().to_string();
            let exe = dir
                .join("bin")
                .join(if cfg!(windows) { "java.exe" } else { "java" });
            let path = exe.to_string_lossy().to_string();
            out.push(JavaInfo {
                kind: "launcher".to_string(),
                component,
                major: crate::java_major(&path).unwrap_or(0),
                path,
                size_mb: dir_size(&dir) / 1_048_576,
            });
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    for candidate in crate::find_java_candidates() {
        let path = candidate.to_string_lossy().to_string();
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Some(major) = crate::java_major(&path) {
            out.push(JavaInfo {
                kind: "system".to_string(),
                component: String::new(),
                major,
                path,
                size_mb: 0,
            });
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn available_java() -> Result<Vec<JavaOption>, String> {
    let key = crate::runtime::platform_key().ok_or("Эта система не поддерживается")?;
    let client = crate::http_client()?;
    let response = client
        .get(crate::runtime::RUNTIME_INDEX)
        .send()
        .await
        .map_err(crate::net_err)?;
    let response = response.error_for_status().map_err(crate::net_err)?;
    let index = response.json::<Value>().await.map_err(crate::net_err)?;

    let mut out: Vec<JavaOption> = Vec::new();
    if let Some(components) = index[key].as_object() {
        for (name, list) in components {
            let usable = name == "jre-legacy"
                || (name.starts_with("java-runtime-") && !name.ends_with("snapshot"));
            if !usable {
                continue;
            }
            let Some(first) = list.get(0) else {
                continue;
            };
            out.push(JavaOption {
                component: name.clone(),
                version: first["version"]["name"].as_str().unwrap_or("").to_string(),
            });
        }
    }
    out.sort_by_key(|o| major_of(&o.version));
    Ok(out)
}

#[tauri::command]
pub fn delete_java(app: tauri::AppHandle, component: String) -> Result<(), String> {
    if !valid_name(&component) {
        return Err("Некорректный компонент Java".to_string());
    }
    let dir = crate::data_root(&app)?.join("runtime").join(&component);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| {
            format!(
                "Не удалось удалить Java (закрой игру и попробуй снова): {}",
                e
            )
        })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_versions(app: tauri::AppHandle) -> Result<Storage, String> {
    let root = crate::data_root(&app)?;
    let mut versions: Vec<VersionDir> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("versions")) {
        for e in entries.flatten() {
            let dir = e.path();
            if !dir.join(".installed").exists() {
                continue;
            }
            versions.push(VersionDir {
                id: e.file_name().to_string_lossy().to_string(),
                size_mb: dir_size(&dir) / 1_048_576,
            });
        }
    }
    versions.sort_by(|a, b| a.id.cmp(&b.id));
    let shared = dir_size(&root.join("assets")) + dir_size(&root.join("libraries"));
    Ok(Storage {
        versions,
        shared_mb: shared / 1_048_576,
    })
}

#[tauri::command]
pub async fn clear_shared(app: tauri::AppHandle) -> Result<(), String> {
    let root = crate::data_root(&app)?;
    for name in ["assets", "libraries"] {
        let dir = root.join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| {
                format!(
                    "Не удалось очистить файлы (закрой игру и попробуй снова): {}",
                    e
                )
            })?;
        }
    }
    if let Ok(entries) = std::fs::read_dir(root.join("versions")) {
        for e in entries.flatten() {
            let marker = e.path().join(".installed");
            if marker.exists() {
                let _ = std::fs::remove_file(marker);
            }
        }
    }
    Ok(())
}
