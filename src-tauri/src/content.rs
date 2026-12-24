use base64::Engine;
use futures::stream::{self, StreamExt};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{Emitter, Manager};

const API: &str = "https://api.modrinth.com/v2";

struct Job {
    url: String,
    sha1: String,
    rel: String,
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

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

fn safe_file(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

fn check_rel(rel: &str) -> Result<(), String> {
    let ok = !rel.is_empty()
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(format!("Небезопасный путь в сборке: {}", rel))
    }
}

fn allowed_host(url: &str) -> bool {
    [
        "https://cdn.modrinth.com/",
        "https://github.com/",
        "https://raw.githubusercontent.com/",
        "https://gitlab.com/",
    ]
    .iter()
    .any(|p| url.starts_with(p))
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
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

fn instance(app: &tauri::AppHandle, build_id: &str) -> Result<PathBuf, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    crate::builds::instance_dir(&root, build_id)
}

fn kind_folder(kind: &str) -> Result<&'static str, String> {
    match kind {
        "resourcepack" => Ok("resourcepacks"),
        "shader" => Ok("shaderpacks"),
        _ => Err("Неизвестный тип контента".to_string()),
    }
}

#[tauri::command]
pub async fn search_content(
    project_type: String,
    query: String,
    game_version: String,
    loader: String,
    categories: Vec<String>,
    sort: String,
    limit: u32,
    offset: u32,
) -> Result<Value, String> {
    let kind = match project_type.as_str() {
        "mod" | "resourcepack" | "shader" | "modpack" => project_type.as_str(),
        _ => return Err("Неизвестный тип контента".to_string()),
    };

    let mut groups: Vec<String> = vec![format!("[\"project_type:{}\"]", kind)];
    if !game_version.is_empty() {
        if !valid_name(&game_version) {
            return Err("Некорректная версия".to_string());
        }
        groups.push(format!("[\"versions:{}\"]", game_version));
    }
    if kind == "mod" {
                let loader_cats: Vec<&str> = match loader.as_str() {
            "fabric" => vec!["fabric"],
            "quilt" => vec!["quilt", "fabric"],
            "forge" => vec!["forge"],
            "neoforge" => vec!["neoforge"],
            _ => Vec::new(),
        };
        if !loader_cats.is_empty() {
            let list = loader_cats
                .iter()
                .map(|c| format!("\"categories:{}\"", c))
                .collect::<Vec<_>>()
                .join(",");
            groups.push(format!("[{}]", list));
        }
    }
    for c in &categories {
        if valid_name(c) {
            groups.push(format!("[\"categories:{}\"]", c));
        }
    }

    let facets = format!("[{}]", groups.join(","));
    let index = match sort.as_str() {
        "downloads" | "follows" | "newest" | "updated" => sort.as_str(),
        _ => "relevance",
    };
    let path = format!(
        "/search?query={}&facets={}&index={}&limit={}&offset={}",
        enc(&query),
        enc(&facets),
        index,
        limit.clamp(1, 100),
        offset
    );
    let client = mr_client()?;
    api_get(&client, &path).await
}

#[tauri::command]
pub async fn list_categories(project_type: String) -> Result<Vec<Value>, String> {
    let client = mr_client()?;
    let tags = api_get(&client, "/tag/category").await?;
    let mut out: Vec<Value> = Vec::new();
    if let Some(arr) = tags.as_array() {
        for t in arr {
            if t["project_type"].as_str() == Some(project_type.as_str()) {
                out.push(serde_json::json!({
                    "name": t["name"],
                    "header": t["header"]
                }));
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn install_pack(
    app: tauri::AppHandle,
    build_id: String,
    project_id: String,
    kind: String,
) -> Result<Vec<String>, String> {
    let folder = kind_folder(&kind)?;
    let build = crate::builds::find_build(&app, &build_id).ok_or("Сборка не найдена")?;
    let client = mr_client()?;

    let path = format!(
        "/project/{}/version?game_versions={}",
        enc(&project_id),
        enc(&format!("[\"{}\"]", build.version))
    );
    let list = api_get(&client, &path).await?;
    let version = list
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|v| v["version_type"].as_str() == Some("release"))
                .or_else(|| a.first())
        })
        .ok_or("Нет версии для выбранной версии Minecraft")?;

    let files = version["files"].as_array().ok_or("У проекта нет файлов")?;
    let file = files
        .iter()
        .find(|f| f["primary"].as_bool() == Some(true))
        .or_else(|| files.first())
        .ok_or("У проекта нет файлов")?;
    let filename = file["filename"]
        .as_str()
        .ok_or("Нет имени файла")?
        .to_string();
    let url = file["url"].as_str().ok_or("Нет ссылки на файл")?;
    if !safe_file(&filename) {
        return Err("Некорректное имя файла".to_string());
    }

    let bytes = crate::fetch_bytes(&client, url).await?;
    if let Some(expected) = file["hashes"]["sha1"].as_str() {
        if sha1_hex(&bytes) != expected {
            return Err(format!("Хеш файла не совпал: {}", filename));
        }
    }

    let dir = instance(&app, &build_id)?.join(folder);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(&filename), &bytes).map_err(|e| e.to_string())?;
    Ok(vec![filename])
}

#[tauri::command]
pub fn list_files(
    app: tauri::AppHandle,
    build_id: String,
    kind: String,
) -> Result<Vec<String>, String> {
    let dir = instance(&app, &build_id)?.join(kind_folder(&kind)?);
    let mut out: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            out.push(e.file_name().to_string_lossy().to_string());
        }
    }
    out.sort();
    Ok(out)
}

#[tauri::command]
pub fn remove_file(
    app: tauri::AppHandle,
    build_id: String,
    kind: String,
    filename: String,
) -> Result<(), String> {
    if !safe_file(&filename) {
        return Err("Некорректное имя файла".to_string());
    }
    let path = instance(&app, &build_id)?
        .join(kind_folder(&kind)?)
        .join(&filename);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_overrides(
    archive: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>,
    dir: &Path,
) -> Result<(), String> {
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|e| e.to_string())?.to_string();
        let rel = if let Some(r) = name.strip_prefix("overrides/") {
            r
        } else if let Some(r) = name.strip_prefix("client-overrides/") {
            r
        } else {
            continue;
        };
        check_rel(rel)?;
        let target = dir.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn download_all(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    jobs: Vec<(String, String, PathBuf)>,
) -> Result<(), String> {
    let total = jobs.len();
    let mut done = 0usize;
    let mut downloads = stream::iter(jobs.into_iter().map(|(url, sha1, path)| {
        let client = client.clone();
        async move {
            let bytes = crate::fetch_bytes(&client, &url).await?;
            if !sha1.is_empty() && sha1_hex(&bytes) != sha1 {
                return Err(format!("Хеш файла не совпал: {}", url));
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, &bytes).map_err(|e| e.to_string())
        }
    }))
    .buffer_unordered(6);

    while let Some(res) = downloads.next().await {
        res?;
        done += 1;
        let _ = app.emit("modpack-progress", crate::Progress { done, total });
    }
    Ok(())
}

async fn icon_data_url(client: &reqwest::Client, url: &str) -> String {
    if !url.starts_with("https://cdn.modrinth.com/") {
        return String::new();
    }
    match crate::fetch_bytes(client, url).await {
        Ok(bytes) if bytes.len() < 300_000 => format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ),
        _ => String::new(),
    }
}

#[tauri::command]
pub async fn install_modpack(
    app: tauri::AppHandle,
    project_id: String,
    name: String,
    icon_url: String,
) -> Result<crate::builds::Build, String> {
    let client = mr_client()?;
    let versions = api_get(&client, &format!("/project/{}/version", enc(&project_id))).await?;
    let list = versions.as_array().ok_or("У сборки нет версий")?;

    let pick = |release_only: bool| {
        list.iter().find_map(|v| {
            if release_only && v["version_type"].as_str() != Some("release") {
                return None;
            }
            v["files"]
                .as_array()?
                .iter()
                .find(|f| {
                    f["filename"]
                        .as_str()
                        .map_or(false, |n| n.ends_with(".mrpack"))
                })
                .cloned()
        })
    };
    let file = pick(true)
        .or_else(|| pick(false))
        .ok_or("У сборки нет файла .mrpack")?;
    let url = file["url"].as_str().ok_or("Нет ссылки на файл")?;

    let bytes = crate::fetch_bytes(&client, url).await?;
    if let Some(expected) = file["hashes"]["sha1"].as_str() {
        if sha1_hex(&bytes) != expected {
            return Err("Хеш сборки не совпал".to_string());
        }
    }

    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let index: Value = {
        let mut entry = archive
            .by_name("modrinth.index.json")
            .map_err(|_| "В сборке нет файла modrinth.index.json".to_string())?;
        let mut text = String::new();
        entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())?
    };

    let deps = &index["dependencies"];
    let mc = deps["minecraft"]
        .as_str()
        .ok_or("В сборке не указана версия Minecraft")?
        .to_string();
        let (loader, loader_version) = if deps["fabric-loader"].is_string() {
        ("fabric", deps["fabric-loader"].as_str().unwrap_or(""))
    } else if deps["quilt-loader"].is_string() {
        ("quilt", deps["quilt-loader"].as_str().unwrap_or(""))
    } else if deps["neoforge"].is_string() {
        ("neoforge", deps["neoforge"].as_str().unwrap_or(""))
    } else if deps["forge"].is_string() {
        ("forge", deps["forge"].as_str().unwrap_or(""))
    } else {
        ("vanilla", "")
    };

    let mut jobs: Vec<Job> = Vec::new();
    if let Some(files) = index["files"].as_array() {
        for f in files {
            if f["env"]["client"].as_str() == Some("unsupported") {
                continue;
            }
            let rel = f["path"].as_str().ok_or("Некорректный файл в сборке")?;
            check_rel(rel)?;
            let file_url = f["downloads"][0]
                .as_str()
                .ok_or("У файла сборки нет ссылки")?;
            if !allowed_host(file_url) {
                return Err(format!("Недоверенный источник файла: {}", file_url));
            }
            jobs.push(Job {
                url: file_url.to_string(),
                sha1: f["hashes"]["sha1"].as_str().unwrap_or("").to_string(),
                rel: rel.to_string(),
            });
        }
    }

    let display = if name.trim().is_empty() {
        index["name"].as_str().unwrap_or("Сборка").to_string()
    } else {
        name
    };
    let icon = icon_data_url(&client, &icon_url).await;
    let build = crate::builds::add_build(&app, &display, &mc, loader, &icon)?;
        crate::builds::set_loader_version(&app, &build.id, loader_version)?;

    let root = crate::data_root(&app)?;
    let dir = crate::builds::instance_dir(&root, &build.id)?;
    let full: Vec<(String, String, PathBuf)> = jobs
        .into_iter()
        .map(|j| (j.url, j.sha1, dir.join(&j.rel)))
        .collect();

    let outcome = async {
        extract_overrides(&mut archive, &dir)?;
        download_all(&app, &client, full).await
    }
    .await;
    if let Err(e) = outcome {
        let _ = crate::builds::delete_build(app.clone(), build.id.clone());
        return Err(e);
    }
    Ok(build)
}
