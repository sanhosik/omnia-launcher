use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::path::Path;

fn meta_base(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" => Some("https://meta.fabricmc.net/v2"),
        "quilt" => Some("https://meta.quiltmc.org/v3"),
        _ => None,
    }
}

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let response = client.get(url).send().await.map_err(crate::net_err)?;
    let response = response.error_for_status().map_err(crate::net_err)?;
    response.json::<Value>().await.map_err(crate::net_err)
}

fn maven_path(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group = parts[0].replace('.', "/");
    let file = match parts.get(3) {
        Some(classifier) => format!("{}-{}-{}.jar", parts[1], parts[2], classifier),
        None => format!("{}-{}.jar", parts[1], parts[2]),
    };
    Some(format!("{}/{}/{}/{}", group, parts[1], parts[2], file))
}

fn normalize_lib(lib: &Value) -> Value {
    if !lib["downloads"].is_null() {
        return lib.clone();
    }
    let Some(name) = lib["name"].as_str() else {
        return lib.clone();
    };
    let Some(path) = maven_path(name) else {
        return lib.clone();
    };
    let mut base = lib["url"]
        .as_str()
        .unwrap_or("https://libraries.minecraft.net/")
        .to_string();
    if !base.ends_with('/') {
        base.push('/');
    }
    let url = format!("{}{}", base, path);
    let mut artifact = json!({ "path": path, "url": url });
    if let Some(sha1) = lib["sha1"].as_str() {
        artifact["sha1"] = json!(sha1);
    }
    if let Some(size) = lib["size"].as_u64() {
        artifact["size"] = json!(size);
    }
    json!({ "name": name, "downloads": { "artifact": artifact } })
}

fn lib_key(lib: &Value) -> String {
    let name = lib["name"].as_str().unwrap_or("");
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() >= 4 {
        format!("{}:{}:{}", parts[0], parts[1], parts[3])
    } else if parts.len() >= 2 {
        format!("{}:{}", parts[0], parts[1])
    } else {
        name.to_string()
    }
}

fn read_version(root: &Path, id: &str) -> Result<Value, String> {
    let path = root.join("versions").join(id).join(format!("{}.json", id));
    let text = std::fs::read_to_string(path).map_err(|_| "Версия не установлена".to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn load_meta(root: &Path, version_id: &str) -> Result<Value, String> {
    let meta = read_version(root, version_id)?;
    let Some(parent_id) = meta["inheritsFrom"].as_str().map(|s| s.to_string()) else {
        return Ok(meta);
    };
    let parent = read_version(root, &parent_id)?;

    let mut merged = parent.clone();
    merged["id"] = meta["id"].clone();
    merged["_jar_id"] = json!(parent_id);
    if let Some(main) = meta["mainClass"].as_str() {
        merged["mainClass"] = json!(main);
    }
    if let Some(args) = meta["minecraftArguments"].as_str() {
        merged["minecraftArguments"] = json!(args);
    }
    let mut libs: Vec<Value> = Vec::new();
    if let Some(arr) = meta["libraries"].as_array() {
        for lib in arr {
            libs.push(normalize_lib(lib));
        }
    }
    let own: HashSet<String> = libs.iter().map(lib_key).collect();
    if let Some(arr) = parent["libraries"].as_array() {
        for lib in arr {
            if !own.contains(&lib_key(lib)) {
                libs.push(lib.clone());
            }
        }
    }
    merged["libraries"] = Value::Array(libs);

    if let Some(args) = meta["arguments"].as_object() {
        for key in ["jvm", "game"] {
            if let Some(extra) = args.get(key).and_then(|v| v.as_array()) {
                let mut base = merged["arguments"][key]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                base.extend(extra.iter().cloned());
                merged["arguments"][key] = Value::Array(base);
            }
        }
    }
    Ok(merged)
}

async fn fetch_lib(
    client: &reqwest::Client,
    url: &str,
    sha1: Option<&str>,
    path: &Path,
) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    let bytes = crate::fetch_bytes(client, url).await?;
    if let Some(expected) = sha1 {
        let mut hasher = Sha1::new();
        hasher.update(&bytes[..]);
        let actual: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        if actual != expected {
            return Err(format!("Хеш файла не совпал: {}", url));
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, &bytes).map_err(|e| e.to_string())
}

async fn install_loader(
    app: &tauri::AppHandle,
    loader: &str,
    game_version: &str,
) -> Result<String, String> {
    let base = meta_base(loader).ok_or("Этот загрузчик пока не поддерживается")?;
    let root = crate::data_root(app)?;
    let client = crate::http_client()?;

    let list = get_json(
        &client,
        &format!("{}/versions/loader/{}", base, game_version),
    )
    .await?;
    let loader_version = list
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|e| e["loader"]["stable"].as_bool().unwrap_or(true))
                .or_else(|| a.first())
        })
        .and_then(|e| e["loader"]["version"].as_str())
        .ok_or("Для этой версии Minecraft нет такого загрузчика")?
        .to_string();

    let profile = get_json(
        &client,
        &format!(
            "{}/versions/loader/{}/{}/profile/json",
            base, game_version, loader_version
        ),
    )
    .await?;
    let profile_id = profile["id"]
        .as_str()
        .ok_or("Профиль загрузчика без идентификатора")?
        .to_string();

    let dir = root.join("versions").join(&profile_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&profile).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{}.json", profile_id)), bytes).map_err(|e| e.to_string())?;

    if let Some(libs) = profile["libraries"].as_array() {
        for lib in libs {
            let lib = normalize_lib(lib);
            let art = &lib["downloads"]["artifact"];
            let (Some(path), Some(url)) = (art["path"].as_str(), art["url"].as_str()) else {
                continue;
            };
            fetch_lib(
                &client,
                url,
                art["sha1"].as_str(),
                &root.join("libraries").join(path),
            )
            .await?;
        }
    }

    std::fs::write(dir.join(".installed"), b"v2").map_err(|e| e.to_string())?;
    Ok(profile_id)
}

#[tauri::command]
pub async fn install_build(app: tauri::AppHandle, build_id: String) -> Result<(), String> {
    let build = crate::builds::find_build(&app, &build_id).ok_or("Сборка не найдена")?;
    crate::install_version(app.clone(), build.version.clone()).await?;
        if build.loader != "vanilla" {
        let profile = match build.loader.as_str() {
            "forge" | "neoforge" => {
                crate::forge::install(&app, &build.loader, &build.version, &build.loader_version)
                    .await?
            }
            _ => install_loader(&app, &build.loader, &build.version).await?,
        };
        crate::builds::set_profile(&app, &build_id, &profile)?;
    }
    Ok(())
}

#[tauri::command]
pub fn is_build_installed(app: tauri::AppHandle, build_id: String) -> bool {
    let Some(build) = crate::builds::find_build(&app, &build_id) else {
        return false;
    };
    if !crate::is_installed(app.clone(), build.version.clone()) {
        return false;
    }
    if build.loader == "vanilla" {
        return true;
    }
    if build.profile.is_empty() {
        return false;
    }
    crate::is_installed(app, build.profile.clone())
}

#[tauri::command]
pub async fn launch_build(
    app: tauri::AppHandle,
    build_id: String,
    username: String,
) -> Result<String, String> {
    let build = crate::builds::find_build(&app, &build_id).ok_or("Сборка не найдена")?;
    let version_id = if build.loader == "vanilla" {
        build.version.clone()
    } else if build.profile.is_empty() {
        return Err("Сначала установи сборку".to_string());
    } else {
        build.profile.clone()
    };
    crate::launch_version(app, version_id, build_id, username).await
}
