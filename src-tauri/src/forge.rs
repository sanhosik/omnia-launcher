use serde_json::Value;
use std::io::Read;
use std::path::Path;
use tauri::Emitter;

const FORGE_PROMOS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEO_VERSIONS: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const NEO_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let response = client.get(url).send().await.map_err(crate::net_err)?;
    let response = response.error_for_status().map_err(crate::net_err)?;
    response.json::<Value>().await.map_err(crate::net_err)
}

fn safe_version(v: &str) -> bool {
    !v.is_empty()
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn version_key(v: &str) -> Vec<u32> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect()
}

async fn forge_build(
    client: &reqwest::Client,
    mc: &str,
    preferred: &str,
) -> Result<String, String> {
    let prefix = format!("{}-", mc);
    if !preferred.is_empty() {
        return Ok(if preferred.starts_with(&prefix) {
            preferred.to_string()
        } else {
            format!("{}{}", prefix, preferred)
        });
    }
    let promos = get_json(client, FORGE_PROMOS).await?;
    let table = &promos["promos"];
    let recommended = format!("{}recommended", prefix);
    let latest = format!("{}latest", prefix);
    let version = table[recommended.as_str()]
        .as_str()
        .or_else(|| table[latest.as_str()].as_str())
        .ok_or("Для этой версии Minecraft нет Forge")?;
    Ok(format!("{}{}", prefix, version))
}

async fn neo_version(
    client: &reqwest::Client,
    mc: &str,
    preferred: &str,
) -> Result<String, String> {
    if !preferred.is_empty() {
        return Ok(preferred.to_string());
    }
    if mc == "1.20.1" {
        return Err("NeoForge поддерживается с версии Minecraft 1.20.2".to_string());
    }

    let mut parts: Vec<&str> = mc.split('.').collect();
    if parts.first() == Some(&"1") {
        parts.remove(0);
    }
    let major = parts.first().copied().unwrap_or("");
    let minor = parts.get(1).copied().unwrap_or("0");
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if !digits(major) || !digits(minor) {
        return Err("NeoForge доступен только для релизных версий Minecraft".to_string());
    }
    let prefix = format!("{}.{}.", major, minor);

    let list = get_json(client, NEO_VERSIONS).await?;
    let all: Vec<String> = list["versions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let mut matching: Vec<&String> = all.iter().filter(|v| v.starts_with(&prefix)).collect();
    matching.sort_by_key(|v| version_key(v));
    let pick = matching
        .iter()
        .rev()
        .find(|v| !v.contains("beta") && !v.contains("alpha") && !v.contains("rc"))
        .or_else(|| matching.last())
        .ok_or("Для этой версии Minecraft нет NeoForge")?;
    Ok((**pick).clone())
}

fn installer_version_id(installer: &Path) -> Result<String, String> {
    let file = std::fs::File::open(installer).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut entry = archive
        .by_name("install_profile.json")
        .map_err(|_| "В установщике нет install_profile.json".to_string())?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let profile: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    profile["version"]
        .as_str()
        .or_else(|| profile["install"]["target"].as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "Не удалось определить версию установки".to_string())
}

fn run_installer(java: &str, installer: &Path, root: &Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new(java);
    cmd.arg("-jar")
        .arg(installer)
        .arg("--installClient")
        .arg(root)
        .current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить установщик: {}", e))?;
    if output.status.success() {
        return Ok(());
    }
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(12);
    let tail = lines.split_off(start).join("\n");
    Err(format!("Установщик завершился с ошибкой:\n{}", tail))
}

pub async fn install(
    app: &tauri::AppHandle,
    loader: &str,
    mc: &str,
    preferred: &str,
) -> Result<String, String> {
    let root = crate::data_root(app)?;
    let client = crate::http_client()?;

    let (label, name, url) = if loader == "forge" {
        let build = forge_build(&client, mc, preferred).await?;
        if !safe_version(&build) {
            return Err("Некорректная версия Forge".to_string());
        }
        (
            "Forge",
            format!("forge-{}-installer.jar", build),
            format!("{}/{}/forge-{}-installer.jar", FORGE_MAVEN, build, build),
        )
    } else {
        let version = neo_version(&client, mc, preferred).await?;
        if !safe_version(&version) {
            return Err("Некорректная версия NeoForge".to_string());
        }
        (
            "NeoForge",
            format!("neoforge-{}-installer.jar", version),
            format!("{}/{}/neoforge-{}-installer.jar", NEO_MAVEN, version, version),
        )
    };

    let installer = root.join("installers").join(&name);
    if !installer.exists() {
        let _ = app.emit("install-phase", format!("Скачиваю установщик {}...", label));
        let bytes = crate::fetch_bytes(&client, &url).await?;
        if let Some(parent) = installer.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&installer, &bytes).map_err(|e| e.to_string())?;
    }

    let meta = crate::loaders::load_meta(&root, mc)?;
    let java = crate::runtime::pick_java(&root, &meta)?;

    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, "{\"profiles\":{}}").map_err(|e| e.to_string())?;
    }

    let id = installer_version_id(&installer)?;
    if !safe_version(&id) {
        return Err("Некорректный идентификатор версии".to_string());
    }

    let _ = app.emit(
        "install-phase",
        format!("Устанавливаю {} (это может занять пару минут)...", label),
    );

    let installer_run = installer.clone();
    let root_run = root.clone();
    tauri::async_runtime::spawn_blocking(move || run_installer(&java, &installer_run, &root_run))
        .await
        .map_err(|e| e.to_string())??;

    let dir = root.join("versions").join(&id);
    if !dir.join(format!("{}.json", id)).exists() {
        return Err("Установщик завершился, но файл версии не появился".to_string());
    }
    std::fs::write(dir.join(".installed"), b"v2").map_err(|e| e.to_string())?;
    let _ = app.emit("install-phase", String::new());
    Ok(id)
}