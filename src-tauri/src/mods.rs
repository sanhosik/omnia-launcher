use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;
use tauri::Manager;

const API: &str = "https://api.modrinth.com/v2";

#[derive(Clone, Serialize, Deserialize)]
pub struct ModEntry {
    pub project_id: String,
    pub title: String,
    pub filename: String,
    pub version: String,
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn mr_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("OmniaLauncher/0.1.0")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

async fn api_get(client: &reqwest::Client, path: &str) -> Result<Value, String> {
    let response = client
        .get(format!("{}{}", API, path))
        .send()
        .await
        .map_err(crate::net_err)?;
    if !response.status().is_success() {
        return Err(format!("Modrinth вернул ошибку {}", response.status()));
    }
    response.json::<Value>().await.map_err(crate::net_err)
}

fn loader_filter(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        _ => Vec::new(),
    }
}
fn instance(app: &tauri::AppHandle, build_id: &str) -> Result<PathBuf, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    crate::builds::instance_dir(&root, build_id)
}

fn read_index(app: &tauri::AppHandle, build_id: &str) -> Result<Vec<ModEntry>, String> {
    let path = instance(app, build_id)?.join("omnia-mods.json");
    Ok(std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

fn write_index(app: &tauri::AppHandle, build_id: &str, list: &[ModEntry]) -> Result<(), String> {
    let path = instance(app, build_id)?.join("omnia-mods.json");
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

async fn pick_version(
    client: &reqwest::Client,
    project_id: &str,
    game_version: &str,
    loaders: &[&str],
) -> Result<Option<Value>, String> {
    let loader_list = loaders
        .iter()
        .map(|l| format!("\"{}\"", l))
        .collect::<Vec<_>>()
        .join(",");
    let path = format!(
        "/project/{}/version?loaders={}&game_versions={}",
        enc(project_id),
        enc(&format!("[{}]", loader_list)),
        enc(&format!("[\"{}\"]", game_version))
    );
    let list = api_get(client, &path).await?;
    let Some(arr) = list.as_array() else {
        return Ok(None);
    };
    let best = arr
        .iter()
        .find(|v| v["version_type"].as_str() == Some("release"))
        .or_else(|| arr.first());
    Ok(best.cloned())
}

async fn project_title(client: &reqwest::Client, project_id: &str) -> String {
    api_get(client, &format!("/project/{}", enc(project_id)))
        .await
        .ok()
        .and_then(|p| p["title"].as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| project_id.to_string())
}

#[tauri::command]
pub async fn search_mods(
    query: String,
    game_version: String,
    loader: String,
    offset: u32,
) -> Result<Value, String> {
    let loaders = loader_filter(&loader);
    if loaders.is_empty() {
        return Err("Для этого загрузчика моды не поддерживаются".to_string());
    }
    let categories = loaders
        .iter()
        .map(|l| format!("\"categories:{}\"", l))
        .collect::<Vec<_>>()
        .join(",");
    let facets = format!(
        "[[{}],[\"versions:{}\"],[\"project_type:mod\"]]",
        categories, game_version
    );
    let path = format!(
        "/search?query={}&facets={}&limit=20&offset={}",
        enc(&query),
        enc(&facets),
        offset
    );
    let client = mr_client()?;
    api_get(&client, &path).await
}

#[tauri::command]
pub async fn install_mod(
    app: tauri::AppHandle,
    build_id: String,
    project_id: String,
) -> Result<Vec<String>, String> {
    let build = crate::builds::find_build(&app, &build_id).ok_or("Сборка не найдена")?;
    let loaders = loader_filter(&build.loader);
    if loaders.is_empty() {
        return Err("Для этого загрузчика моды не поддерживаются".to_string());
    }

    let client = mr_client()?;
    let mods_dir = instance(&app, &build_id)?.join("mods");
    std::fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
    let mut index = read_index(&app, &build_id)?;

    let mut queue = vec![project_id.clone()];
    let mut seen: HashSet<String> = HashSet::new();
    let mut installed: Vec<String> = Vec::new();

    while let Some(pid) = queue.pop() {
        if !seen.insert(pid.clone()) || seen.len() > 30 {
            continue;
        }
        if index.iter().any(|m| m.project_id == pid) {
            continue;
        }

        let Some(version) = pick_version(&client, &pid, &build.version, &loaders).await? else {
            if pid == project_id {
                return Err(
                    "Нет версии этого мода для выбранной версии Minecraft и загрузчика".to_string(),
                );
            }
            continue;
        };

        let files = version["files"].as_array().ok_or("У мода нет файлов")?;
        let file = files
            .iter()
            .find(|f| f["primary"].as_bool() == Some(true))
            .or_else(|| files.first())
            .ok_or("У мода нет файлов")?;
        let filename = file["filename"]
            .as_str()
            .ok_or("Нет имени файла")?
            .to_string();
        let url = file["url"]
            .as_str()
            .ok_or("Нет ссылки на файл")?
            .to_string();
        if !safe_name(&filename) {
            return Err("Некорректное имя файла".to_string());
        }

        let bytes = crate::fetch_bytes(&client, &url).await?;
        if let Some(expected) = file["hashes"]["sha1"].as_str() {
            let mut hasher = Sha1::new();
            hasher.update(&bytes[..]);
            let actual: String = hasher
                .finalize()
                .iter()
                .map(|b| format!("{:02x}", b))
                .collect();
            if actual != expected {
                return Err(format!("Хеш файла не совпал: {}", filename));
            }
        }
        std::fs::write(mods_dir.join(&filename), &bytes).map_err(|e| e.to_string())?;

        let title = project_title(&client, &pid).await;
        index.push(ModEntry {
            project_id: pid.clone(),
            title,
            filename: filename.clone(),
            version: version["version_number"].as_str().unwrap_or("").to_string(),
        });
        installed.push(filename);

        if let Some(deps) = version["dependencies"].as_array() {
            for d in deps {
                if d["dependency_type"].as_str() == Some("required") {
                    if let Some(dep_id) = d["project_id"].as_str() {
                        queue.push(dep_id.to_string());
                    }
                }
            }
        }
    }

    write_index(&app, &build_id, &index)?;
    Ok(installed)
}

#[tauri::command]
pub fn list_mods(app: tauri::AppHandle, build_id: String) -> Result<Vec<ModEntry>, String> {
    let mods_dir = instance(&app, &build_id)?.join("mods");
    let mut index = read_index(&app, &build_id)?;
    index.retain(|m| mods_dir.join(&m.filename).exists());
    if let Ok(entries) = std::fs::read_dir(&mods_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(".jar") && !index.iter().any(|m| m.filename == name) {
                index.push(ModEntry {
                    project_id: String::new(),
                    title: name.clone(),
                    filename: name,
                    version: String::new(),
                });
            }
        }
    }
    Ok(index)
}

#[tauri::command]
pub fn remove_mod(app: tauri::AppHandle, build_id: String, filename: String) -> Result<(), String> {
    if !safe_name(&filename) {
        return Err("Некорректное имя файла".to_string());
    }
    let path = instance(&app, &build_id)?.join("mods").join(&filename);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    let mut index = read_index(&app, &build_id)?;
    index.retain(|m| m.filename != filename);
    write_index(&app, &build_id, &index)
}
