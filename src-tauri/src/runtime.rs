use futures::stream::{self, StreamExt};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tauri::Emitter;

pub const RUNTIME_INDEX: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

pub fn platform_key() -> Option<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some("windows-x64")
    } else if cfg!(all(windows, target_arch = "x86")) {
        Some("windows-x86")
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        Some("windows-arm64")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("mac-os-arm64")
    } else if cfg!(target_os = "macos") {
        Some("mac-os")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux")
    } else if cfg!(target_os = "linux") {
        Some("linux-i386")
    } else {
        None
    }
}

fn runtime_dir(root: &Path, component: &str) -> PathBuf {
    root.join("runtime").join(component)
}

fn runtime_java(root: &Path, component: &str) -> PathBuf {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    runtime_dir(root, component).join("bin").join(exe)
}

fn requirement(meta: &Value) -> (String, u32) {
    let component = meta["javaVersion"]["component"]
        .as_str()
        .unwrap_or("jre-legacy")
        .to_string();
    let major = meta["javaVersion"]["majorVersion"].as_u64().unwrap_or(8) as u32;
    (component, major)
}

fn suitable(found: u32, required: u32) -> bool {
    if required <= 8 {
        found == 8
    } else {
        found >= required
    }
}

pub fn pick_java(root: &Path, meta: &Value) -> Result<String, String> {
    let (component, required) = requirement(meta);

    let own = runtime_java(root, &component);
    if own.exists() && runtime_dir(root, &component).join(".installed").exists() {
        return Ok(own.to_string_lossy().to_string());
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut best: Option<(u32, String)> = None;
    for candidate in crate::find_java_candidates() {
        let path = candidate.to_string_lossy().to_string();
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Some(major) = crate::java_major(&path) {
            let better = best.as_ref().map_or(true, |(m, _)| major < *m);
            if suitable(major, required) && better {
                best = Some((major, path));
            }
        }
    }

    match best {
        Some((_, path)) => Ok(path),
        None => Err(format!("JAVA_MISSING|{}|{}", component, required)),
    }
}

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let response = client.get(url).send().await.map_err(crate::net_err)?;
    let response = response.error_for_status().map_err(crate::net_err)?;
    response.json::<Value>().await.map_err(crate::net_err)
}

#[tauri::command]
pub async fn install_java(app: tauri::AppHandle, component: String) -> Result<(), String> {
    let valid = !component.is_empty()
        && component
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return Err("Некорректный компонент Java".to_string());
    }
    let key = platform_key().ok_or("Эта система не поддерживается")?;
    let root = crate::data_root(&app)?;
    let client = crate::http_client()?;

    let index = get_json(&client, RUNTIME_INDEX).await?;
    let manifest_url = index[key][component.as_str()]
        .get(0)
        .and_then(|e| e["manifest"]["url"].as_str())
        .ok_or("Для этой системы нет нужной Java")?
        .to_string();
    let manifest = get_json(&client, &manifest_url).await?;
    let files = manifest["files"]
        .as_object()
        .ok_or("Пустой список файлов Java")?;

    let base = runtime_dir(&root, &component);
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;

    let mut tasks: Vec<crate::Task> = Vec::new();
    let mut executables: Vec<PathBuf> = Vec::new();
    for (rel, entry) in files {
        if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') {
            continue;
        }
        let target = base.join(rel);
        match entry["type"].as_str() {
            Some("directory") => {
                std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            }
            Some("file") => {
                let raw = &entry["downloads"]["raw"];
                let (Some(url), Some(sha1)) = (raw["url"].as_str(), raw["sha1"].as_str()) else {
                    continue;
                };
                if entry["executable"].as_bool() == Some(true) {
                    executables.push(target.clone());
                }
                tasks.push(crate::Task {
                    url: url.to_string(),
                    sha1: sha1.to_string(),
                    size: raw["size"].as_u64().unwrap_or(0),
                    path: target,
                });
            }
            _ => {}
        }
    }

    let total = tasks.len();
    let mut done = 0usize;
    let mut downloads = stream::iter(tasks.into_iter().map(|t| {
        let client = client.clone();
        async move { crate::download_file(&client, &t.url, &t.sha1, t.size, &t.path).await }
    }))
    .buffer_unordered(8);

    while let Some(res) = downloads.next().await {
        res?;
        done += 1;
        if done % 10 == 0 || done == total {
            let _ = app.emit("java-progress", crate::Progress { done, total });
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in &executables {
            if let Ok(meta) = std::fs::metadata(path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
    }

    std::fs::write(base.join(".installed"), b"ok").map_err(|e| e.to_string())?;
    Ok(())
}
