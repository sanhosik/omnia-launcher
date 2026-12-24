mod account;
mod builds;
mod content;
mod forge;
mod game;
mod installed;
mod loaders;
mod manage;
mod mods;
mod runtime;
mod schematics;

use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{Emitter, Manager};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize, Serialize)]
struct Latest {
    release: String,
    snapshot: String,
}

#[derive(Deserialize, Serialize)]
struct VersionEntry {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Deserialize, Serialize)]
struct VersionManifest {
    latest: Latest,
    versions: Vec<VersionEntry>,
}

#[derive(Clone, Serialize)]
struct Progress {
    done: usize,
    total: usize,
}

struct Task {
    url: String,
    sha1: String,
    size: u64,
    path: PathBuf,
}

async fn fetch_manifest() -> Result<VersionManifest, String> {
    http_client()?
        .get(MANIFEST_URL)
        .send()
        .await
        .map_err(net_err)?
        .json::<VersionManifest>()
        .await
        .map_err(net_err)
}

fn data_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn net_err(e: reqwest::Error) -> String {
    let mut msg = e.to_string();
    let mut src = std::error::Error::source(&e);
    while let Some(s) = src {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        src = std::error::Error::source(s);
    }
    msg
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("OmniaLauncher/0.1.0")
        .pool_max_idle_per_host(32)
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())
}


async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client.get(url).send().await.map_err(net_err)?;
    let response = response.error_for_status().map_err(net_err)?;
    let bytes = response.bytes().await.map_err(net_err)?;
    Ok(bytes.to_vec())
}

async fn download_file(
    client: &reqwest::Client,
    url: &str,
    sha1: &str,
    size: u64,
    path: &Path,
) -> Result<(), String> {
    if size > 0 {
        if let Ok(m) = tokio::fs::metadata(path).await {
            if m.len() == size {
                return Ok(());
            }
        }
    }

    let mut last_error = String::new();
    for attempt in 0..4u64 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(700 * attempt)).await;
        }
        match fetch_bytes(client, url).await {
            Ok(bytes) => {
                let mut hasher = Sha1::new();
                hasher.update(&bytes[..]);
                let digest = hasher.finalize();
                let actual: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
                if actual != sha1 {
                    last_error = format!("Хеш файла не совпал: {}", url);
                    continue;
                }
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| e.to_string())?;
                }
                return tokio::fs::write(path, &bytes)
                    .await
                    .map_err(|e| e.to_string());
            }
            Err(e) => last_error = e,
        }
    }
    Err(last_error)
}

fn current_os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn arch_matches(arch: &str) -> bool {
    match arch {
        "x86" => cfg!(target_arch = "x86"),
        "x86_64" => cfg!(target_arch = "x86_64"),
        "arm64" | "aarch64" => cfg!(target_arch = "aarch64"),
        _ => false,
    }
}

fn rule_applies(rule: &Value) -> bool {
    if rule.get("features").is_some() {
        return false;
    }
    if let Some(os) = rule.get("os") {
        if let Some(name) = os.get("name").and_then(|n| n.as_str()) {
            if name != current_os() {
                return false;
            }
        }
        if let Some(arch) = os.get("arch").and_then(|a| a.as_str()) {
            if !arch_matches(arch) {
                return false;
            }
        }
    }
    true
}

fn rules_allow(rules: Option<&Value>) -> bool {
    let Some(arr) = rules.and_then(|r| r.as_array()) else {
        return true;
    };
    if arr.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in arr {
        if rule_applies(rule) {
            allowed = rule["action"].as_str() == Some("allow");
        }
    }
    allowed
}

fn fill(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{}}}", k), v);
    }
    out
}

fn collect_args(list: &Value, vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(arr) = list.as_array() {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.push(fill(s, vars));
            } else if rules_allow(item.get("rules")) {
                match &item["value"] {
                    Value::String(s) => out.push(fill(s, vars)),
                    Value::Array(a) => {
                        for v in a {
                            if let Some(s) = v.as_str() {
                                out.push(fill(s, vars));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn native_classifier(lib: &Value) -> Option<String> {
    let key = lib["natives"][current_os()].as_str()?;
    let arch = if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    };
    Some(key.replace("${arch}", arch))
}

fn unzip_natives(jar: &Path, dest: &Path, excludes: &[String]) -> Result<(), String> {
    let file = std::fs::File::open(jar).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|e| e.to_string())?.to_string();
        if excludes.iter().any(|ex| name.starts_with(ex.as_str())) {
            continue;
        }
        let Some(file_name) = Path::new(&name).file_name() else {
            continue;
        };
        let target = dest.join(file_name);
        if target.exists() {
            continue;
        }
        let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_natives(root: &Path, meta: &Value, natives_dir: &Path) -> Result<(), String> {
    let Some(libs) = meta["libraries"].as_array() else {
        return Ok(());
    };
    for lib in libs {
        if !rules_allow(lib.get("rules")) {
            continue;
        }
        let Some(key) = native_classifier(lib) else {
            continue;
        };
        let Some(rel) = lib["downloads"]["classifiers"][key.as_str()]["path"].as_str() else {
            continue;
        };
        let jar = root.join("libraries").join(rel);
        if !jar.exists() {
            continue;
        }
        let excludes: Vec<String> = lib["extract"]["exclude"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        unzip_natives(&jar, natives_dir, &excludes)?;
    }
    Ok(())
}

fn prepare_assets(root: &Path, game_dir: &Path, index_id: &str) -> Result<PathBuf, String> {
    let default = root.join("assets");
    let index_path = default.join("indexes").join(format!("{}.json", index_id));
    let Ok(text) = std::fs::read_to_string(&index_path) else {
        return Ok(default);
    };
    let idx: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let is_virtual = idx["virtual"].as_bool().unwrap_or(false);
    let to_resources = idx["map_to_resources"].as_bool().unwrap_or(false);
    if !is_virtual && !to_resources {
        return Ok(default);
    }

    let target = if to_resources {
        game_dir.join("resources")
    } else {
        default.join("virtual").join(index_id)
    };
    if let Some(objects) = idx["objects"].as_object() {
        for (name, o) in objects {
            let Some(hash) = o["hash"].as_str() else {
                continue;
            };
            let dest = target.join(name);
            if dest.exists() {
                continue;
            }
            let src = default.join("objects").join(&hash[..2]).join(hash);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(target)
}

fn java_exe() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

fn scan_for_java(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let candidate = dir.join("bin").join(java_exe());
    if candidate.exists() {
        out.push(candidate);
        return;
    }
    if depth == 0 {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                scan_for_java(&p, depth - 1, out);
            }
        }
    }
}

fn find_java_candidates() -> Vec<PathBuf> {
    let exe = java_exe();
    let mut list: Vec<PathBuf> = Vec::new();

    if let Ok(home) = std::env::var("JAVA_HOME") {
        list.push(Path::new(&home).join("bin").join(exe));
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            list.push(dir.join(exe));
        }
    }

    let mut roots: Vec<(PathBuf, u32)> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(var) {
            let base = PathBuf::from(base);
            for sub in [
                "Java",
                "Eclipse Adoptium",
                "Microsoft",
                "Zulu",
                "BellSoft",
                "Amazon Corretto",
                "Semeru",
            ] {
                roots.push((base.join(sub), 2));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push((
            PathBuf::from(local)
                .join("Programs")
                .join("Eclipse Adoptium"),
            2,
        ));
    }
    if let Ok(roaming) = std::env::var("APPDATA") {
        roots.push((PathBuf::from(roaming).join(".minecraft").join("runtime"), 3));
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        roots.push((PathBuf::from(profile).join(".jdks"), 2));
    }
    for (root, depth) in roots {
        scan_for_java(&root, depth, &mut list);
    }

    list.retain(|p| p.exists());
    list
}

fn java_major(java: &str) -> Option<u32> {
    let mut cmd = std::process::Command::new(java);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let start = text.find("version \"")? + 9;
    let rest = &text[start..];
    let ver = &rest[..rest.find('"')?];
    let mut parts = ver.split(|c| c == '.' || c == '_' || c == '-');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn pick_java(required: u32) -> Result<String, String> {
    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<(u32, String)> = Vec::new();
    for c in find_java_candidates() {
        let s = c.to_string_lossy().to_string();
        if !seen.insert(s.clone()) {
            continue;
        }
        if let Some(major) = java_major(&s) {
            found.push((major, s));
        }
    }

    let mut ok: Vec<(u32, String)> = found
        .iter()
        .filter(|(m, _)| *m >= required)
        .cloned()
        .collect();
    ok.sort_by_key(|(m, _)| *m);
    if let Some((_, path)) = ok.into_iter().next() {
        return Ok(path);
    }

    let mut majors: Vec<u32> = found.iter().map(|(m, _)| *m).collect();
    majors.sort();
    majors.dedup();
    let have = if majors.is_empty() {
        "Java на этом компьютере не найдена".to_string()
    } else {
        format!(
            "найдены версии: {}",
            majors
                .iter()
                .map(|m| m.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Err(format!(
        "Для этой версии Minecraft нужна Java {} или новее ({}). Установи Java {} с adoptium.net или выбери более старую версию игры.",
        required, have, required
    ))
}


#[tauri::command]
async fn get_versions() -> Result<VersionManifest, String> {
    fetch_manifest().await
}

#[tauri::command]
fn is_installed(app: tauri::AppHandle, version_id: String) -> bool {
    data_root(&app)
        .ok()
        .and_then(|r| {
            std::fs::read_to_string(r.join("versions").join(&version_id).join(".installed")).ok()
        })
        .map(|s| s.trim() == "v2")
        .unwrap_or(false)
}

#[tauri::command]
async fn install_version(app: tauri::AppHandle, version_id: String) -> Result<String, String> {
    let root = data_root(&app)?;
    let client = http_client()?;

    let manifest = fetch_manifest().await?;
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == version_id)
        .ok_or("Версия не найдена")?;

    let meta: Value = client
        .get(&entry.url)
        .send()
        .await
        .map_err(net_err)?
        .json()
        .await
        .map_err(net_err)?;

    let dir = root.join("versions").join(&version_id);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| e.to_string())?;
    let meta_bytes = serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?;
    tokio::fs::write(dir.join(format!("{}.json", version_id)), meta_bytes)
        .await
        .map_err(|e| e.to_string())?;

    let mut tasks: Vec<Task> = Vec::new();

    let c = &meta["downloads"]["client"];
    tasks.push(Task {
        url: c["url"].as_str().ok_or("Нет ссылки на клиент")?.to_string(),
        sha1: c["sha1"].as_str().ok_or("Нет хеша клиента")?.to_string(),
        size: c["size"].as_u64().unwrap_or(0),
        path: dir.join(format!("{}.jar", version_id)),
    });

    if let Some(libs) = meta["libraries"].as_array() {
        for lib in libs {
            if !rules_allow(lib.get("rules")) {
                continue;
            }
            let art = &lib["downloads"]["artifact"];
            if let (Some(path), Some(url), Some(sha1)) = (
                art["path"].as_str(),
                art["url"].as_str(),
                art["sha1"].as_str(),
            ) {
                tasks.push(Task {
                    url: url.to_string(),
                    sha1: sha1.to_string(),
                    size: art["size"].as_u64().unwrap_or(0),
                    path: root.join("libraries").join(path),
                });
            }
            if let Some(key) = native_classifier(lib) {
                let cl = &lib["downloads"]["classifiers"][key.as_str()];
                if let (Some(path), Some(url), Some(sha1)) =
                    (cl["path"].as_str(), cl["url"].as_str(), cl["sha1"].as_str())
                {
                    tasks.push(Task {
                        url: url.to_string(),
                        sha1: sha1.to_string(),
                        size: cl["size"].as_u64().unwrap_or(0),
                        path: root.join("libraries").join(path),
                    });
                }
            }
        }
    }

    let ai = &meta["assetIndex"];
    let ai_id = ai["id"].as_str().ok_or("Нет индекса ассетов")?;
    let ai_path = root
        .join("assets")
        .join("indexes")
        .join(format!("{}.json", ai_id));
    download_file(
        &client,
        ai["url"].as_str().ok_or("Нет ссылки на индекс ассетов")?,
        ai["sha1"].as_str().ok_or("Нет хеша индекса ассетов")?,
        ai["size"].as_u64().unwrap_or(0),
        &ai_path,
    )
    .await?;

    let idx_bytes = tokio::fs::read(&ai_path).await.map_err(|e| e.to_string())?;
    let idx: Value = serde_json::from_slice(&idx_bytes).map_err(|e| e.to_string())?;
    if let Some(objects) = idx["objects"].as_object() {
        for (_name, o) in objects {
            if let Some(hash) = o["hash"].as_str() {
                let prefix = &hash[..2];
                tasks.push(Task {
                    url: format!(
                        "https://resources.download.minecraft.net/{}/{}",
                        prefix, hash
                    ),
                    sha1: hash.to_string(),
                    size: o["size"].as_u64().unwrap_or(0),
                    path: root.join("assets").join("objects").join(prefix).join(hash),
                });
            }
        }
    }

    let total = tasks.len();
    let mut done = 0usize;
    let mut downloads = stream::iter(tasks.into_iter().map(|t| {
        let client = client.clone();
        async move { download_file(&client, &t.url, &t.sha1, t.size, &t.path).await }
    }))
    .buffer_unordered(32);

    while let Some(res) = downloads.next().await {
        res?;
        done += 1;
        if done % 25 == 0 || done == total {
            let _ = app.emit("install-progress", Progress { done, total });
        }
    }

    tokio::fs::write(dir.join(".installed"), b"v2")
        .await
        .map_err(|e| e.to_string())?;

    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
async fn launch_version(
    app: tauri::AppHandle,
    version_id: String,
    build_id: String,
    username: String,
) -> Result<String, String> {
    let root = data_root(&app)?;
    let dir = root.join("versions").join(&version_id);

    let meta = loaders::load_meta(&root, &version_id)?;
    let jar_id = meta["_jar_id"].as_str().unwrap_or(&version_id).to_string();
            let (player_name, player_uuid, player_token) = match account::fresh_account(&app).await? {
        Some(a) => (a.name, a.uuid, a.access_token),
        None => return Err("Сначала войдите в аккаунт Microsoft".to_string()),
    };


    let java = runtime::pick_java(&root, &meta)?;

    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cp: Vec<String> = Vec::new();
    if let Some(libs) = meta["libraries"].as_array() {
        for lib in libs {
            if !rules_allow(lib.get("rules")) {
                continue;
            }
            if let Some(p) = lib["downloads"]["artifact"]["path"].as_str() {
                cp.push(root.join("libraries").join(p).to_string_lossy().to_string());
            }
        }
    }
    cp.push(
        root.join("versions")
            .join(&jar_id)
            .join(format!("{}.jar", jar_id))
            .to_string_lossy()
            .to_string(),
    );
    let classpath = cp.join(sep);

    let game_dir = builds::instance_dir(&root, &build_id)?;
    let natives_dir = dir.join("natives");
    let log_dir = game_dir.join("logs");
    std::fs::create_dir_all(&natives_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;

    extract_natives(&root, &meta, &natives_dir)?;

    let index_id = meta["assetIndex"]["id"].as_str().unwrap_or("").to_string();
    let game_assets = prepare_assets(&root, &game_dir, &index_id)?;

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", player_name);
    vars.insert("version_name", version_id.clone());
    vars.insert("game_directory", game_dir.to_string_lossy().to_string());
    vars.insert(
        "assets_root",
        root.join("assets").to_string_lossy().to_string(),
    );
    vars.insert("game_assets", game_assets.to_string_lossy().to_string());
    vars.insert("assets_index_name", index_id);
    vars.insert("auth_uuid", player_uuid.clone());
    vars.insert("auth_access_token", player_token.clone());
    vars.insert(
        "auth_session",
        format!("token:{}:{}", player_token, player_uuid),
    );
    vars.insert("user_properties", "{}".to_string());
    vars.insert("profile_properties", "{}".to_string());
    vars.insert("clientid", "0".to_string());
    vars.insert("auth_xuid", "0".to_string());
    vars.insert("user_type", "msa".to_string());
    vars.insert(
        "version_type",
        meta["type"].as_str().unwrap_or("release").to_string(),
    );
    vars.insert(
        "natives_directory",
        natives_dir.to_string_lossy().to_string(),
    );
    vars.insert("launcher_name", "Omnia".to_string());
    vars.insert("launcher_version", "0.1.0".to_string());
    vars.insert("classpath", classpath.clone());
        vars.insert("library_directory", root.join("libraries").to_string_lossy().to_string());
    vars.insert("classpath_separator", sep.to_string());

    let (jvm, game) = if !meta["arguments"].is_null() {
        (
            collect_args(&meta["arguments"]["jvm"], &vars),
            collect_args(&meta["arguments"]["game"], &vars),
        )
    } else {
        let template = meta["minecraftArguments"]
            .as_str()
            .ok_or("В описании версии нет аргументов запуска")?;
        let game: Vec<String> = template
            .split_whitespace()
            .map(|s| fill(s, &vars))
            .collect();
        let jvm = vec![
            format!("-Djava.library.path={}", natives_dir.to_string_lossy()),
            "-Dminecraft.launcher.brand=Omnia".to_string(),
            "-Dminecraft.launcher.version=0.1.0".to_string(),
            "-cp".to_string(),
            classpath,
        ];
        (jvm, game)
    };

    let main_class = meta["mainClass"].as_str().ok_or("Нет главного класса")?;

    game::spawn_and_watch(
        &app,
        &java,
        &jvm,
        main_class,
        &game,
        &game_dir,
        &log_dir.join("omnia-launch.log"),
    )?;

    Ok("Игра запускается...".to_string())
}

#[tauri::command]
async fn delete_version(app: tauri::AppHandle, version_id: String) -> Result<(), String> {
    if version_id.is_empty()
        || version_id.contains("..")
        || version_id.chars().any(|c| c == '/' || c == '\\')
    {
        return Err("Некорректная версия".to_string());
    }
    let dir = data_root(&app)?.join("versions").join(&version_id);
    if dir.exists() {
        tokio::fs::remove_dir_all(&dir)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_versions,
            install_version,
            is_installed,
            launch_version,
            delete_version,
            installed::list_installed,
            account::get_account,
            account::sign_in,
            account::sign_out,
            builds::list_builds,
            builds::create_build,
            builds::delete_build,
            builds::delete_build,
            loaders::install_build,
            loaders::is_build_installed,
            loaders::launch_build,
            mods::search_mods,
            mods::install_mod,
            mods::list_mods,
            mods::remove_mod,
            mods::remove_mod,
            runtime::install_java,
            runtime::install_java,
            manage::list_java,
            manage::available_java,
            manage::delete_java,
            manage::list_versions,
            manage::clear_shared,
            manage::clear_shared,
            content::search_content,
            content::list_categories,
            content::install_pack,
            content::list_files,
            content::remove_file,
            content::install_modpack,
            schematics::search_schematics
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}