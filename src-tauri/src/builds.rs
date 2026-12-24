use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;

fn default_loader() -> String {
    "vanilla".to_string()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Build {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_loader")]
    pub loader: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub loader_version: String,
}

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn builds_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    data_dir(app).map(|d| d.join("builds.json"))
}

fn read_builds(app: &tauri::AppHandle) -> Vec<Build> {
    let Ok(path) = builds_file(app) else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_builds(app: &tauri::AppHandle, builds: &[Build]) -> Result<(), String> {
    let path = builds_file(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(builds).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

pub fn instance_dir(root: &Path, id: &str) -> Result<PathBuf, String> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err("Некорректная сборка".to_string());
    }
    Ok(root.join("instances").join(id))
}

pub fn find_build(app: &tauri::AppHandle, id: &str) -> Option<Build> {
    read_builds(app).into_iter().find(|b| b.id == id)
}

pub fn set_profile(app: &tauri::AppHandle, id: &str, profile: &str) -> Result<(), String> {
    let mut builds = read_builds(app);
    for b in builds.iter_mut() {
        if b.id == id {
            b.profile = profile.to_string();
        }
    }
    write_builds(app, &builds)
}

pub fn set_loader_version(app: &tauri::AppHandle, id: &str, version: &str) -> Result<(), String> {
    let mut builds = read_builds(app);
    for b in builds.iter_mut() {
        if b.id == id {
            b.loader_version = version.to_string();
        }
    }
    write_builds(app, &builds)
}

pub fn add_build(
    app: &tauri::AppHandle,
    name: &str,
    version: &str,
    loader: &str,
    icon: &str,
) -> Result<Build, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Введи название сборки".to_string());
    }
    if version.trim().is_empty() {
        return Err("Выбери версию".to_string());
    }
    if !["vanilla", "fabric", "quilt", "forge", "neoforge"].contains(&loader) {
        return Err("Этот загрузчик пока не поддерживается".to_string());
    }
    if icon.len() > 400_000 {
        return Err("Иконка слишком большая".to_string());
    }

    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let build = Build {
        id: format!("b{}", millis),
        name,
        version: version.to_string(),
        loader: loader.to_string(),
        profile: String::new(),
        icon: icon.to_string(),
        loader_version: String::new(),
    };

    let root = data_dir(app)?;
    std::fs::create_dir_all(instance_dir(&root, &build.id)?).map_err(|e| e.to_string())?;

    let mut builds = read_builds(app);
    builds.push(build.clone());
    write_builds(app, &builds)?;
    Ok(build)
}

#[tauri::command]
pub fn list_builds(app: tauri::AppHandle) -> Vec<Build> {
    read_builds(&app)
}

#[tauri::command]
pub fn create_build(
    app: tauri::AppHandle,
    name: String,
    version: String,
    loader: String,
    icon: String,
) -> Result<Build, String> {
    add_build(&app, &name, &version, &loader, &icon)
}

#[tauri::command]
pub fn delete_build(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let root = data_dir(&app)?;
    let dir = instance_dir(&root, &id)?;

    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| {
            format!("Не удалось удалить файлы сборки (закрой игру и попробуй снова): {}", e)
        })?;
    }

    let mut builds = read_builds(&app);
    builds.retain(|b| b.id != id);
    write_builds(&app, &builds)
}