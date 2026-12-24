use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tokio::sync::oneshot;

const CLIENT_ID: &str = "a207d697-0626-481d-9a92-4ad88be95b7c";
const SCOPE: &str = "XboxLive.signin offline_access";
const AUTH_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const REDIRECT_URI: &str = "http://localhost";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub skin_url: String,
}

#[derive(Serialize)]
pub struct PublicAccount {
    name: String,
    uuid: String,
    skin: Option<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_pkce_verifier() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(123456789);
    let raw = format!(
        "omnia-launcher-pkce-{}-{}-verifier-key-padding",
        nanos,
        now()
    );
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw.as_bytes())
}

fn account_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("account.json"))
        .map_err(|e| e.to_string())
}

fn load(app: &tauri::AppHandle) -> Option<Account> {
    let text = std::fs::read_to_string(account_path(app).ok()?).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(app: &tauri::AppHandle, acc: &Account) -> Result<(), String> {
    let path = account_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(acc).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())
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

fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
}

async fn post_form(
    client: &reqwest::Client,
    url: &str,
    pairs: &[(&str, &str)],
) -> Result<Value, String> {
    client
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form(pairs))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())
}

async fn post_json(client: &reqwest::Client, url: &str, body: Value) -> Result<Value, String> {
    client
        .post(url)
        .header("Accept", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())
}

async fn get_json(client: &reqwest::Client, url: &str, token: &str) -> Result<Value, String> {
    client
        .get(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())
}

fn xbox_error(code: u64) -> String {
    format!(
        "Xbox Live отказал во входе (код {}). Частые причины: у аккаунта нет профиля Xbox, это детский аккаунт или сервис недоступен в твоей стране.",
        code
    )
}

async fn authenticate_chain(
    client: &reqwest::Client,
    ms_access: &str,
    ms_refresh: &str,
) -> Result<Account, String> {
    let xbl = post_json(
        client,
        XBL_URL,
        json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", ms_access)
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }),
    )
    .await?;
    let xbl_token = xbl["Token"].as_str().ok_or("Xbox Live не вернул токен")?;
    let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or("Xbox Live не вернул идентификатор пользователя")?;

    let xsts = post_json(
        client,
        XSTS_URL,
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }),
    )
    .await?;
    if let Some(code) = xsts["XErr"].as_u64() {
        return Err(xbox_error(code));
    }
    let xsts_token = xsts["Token"].as_str().ok_or("XSTS не вернул токен")?;

    let mc = post_json(
        client,
        MC_LOGIN_URL,
        json!({ "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_token) }),
    )
    .await?;
    let mc_token = match mc["access_token"].as_str() {
        Some(t) => t,
        None => {
            let detail = mc["errorMessage"].as_str().unwrap_or("неизвестная ошибка");
            return Err(format!(
                "Minecraft Services отказал: {}. Если это Invalid app registration, Client ID ещё не одобрен Mojang.",
                detail
            ));
        }
    };
    let expires_in = mc["expires_in"].as_u64().unwrap_or(86400);

    let profile = get_json(client, PROFILE_URL, mc_token).await?;
    let uuid = profile["id"]
        .as_str()
        .ok_or("Профиль Minecraft не найден: на аккаунте нет купленной Java Edition")?;
    let name = profile["name"].as_str().unwrap_or("Player");
    let skin_url = profile["skins"]
        .as_array()
        .and_then(|skins| {
            skins
                .iter()
                .find(|s| s["state"].as_str() == Some("ACTIVE"))
                .and_then(|s| s["url"].as_str())
        })
        .unwrap_or("");

    Ok(Account {
        name: name.to_string(),
        uuid: uuid.to_string(),
        access_token: mc_token.to_string(),
        refresh_token: ms_refresh.to_string(),
        expires_at: now() + expires_in,
        skin_url: skin_url.to_string(),
    })
}

async fn skin_data_url(url: &str) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    let bytes = reqwest::get(url).await.ok()?.bytes().await.ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:image/png;base64,{}", encoded))
}

async fn to_public(acc: &Account) -> PublicAccount {
    PublicAccount {
        name: acc.name.clone(),
        uuid: acc.uuid.clone(),
        skin: skin_data_url(&acc.skin_url).await,
    }
}

pub async fn fresh_account(app: &tauri::AppHandle) -> Result<Option<Account>, String> {
    let Some(acc) = load(app) else {
        return Ok(None);
    };
    if acc.expires_at > now() + 300 {
        return Ok(Some(acc));
    }

    let client = http()?;
    let t = post_form(
        &client,
        TOKEN_URL,
        &[
            ("client_id", CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", acc.refresh_token.as_str()),
            ("scope", SCOPE),
        ],
    )
    .await?;
    let access = t["access_token"]
        .as_str()
        .ok_or("Сессия истекла, войди в аккаунт заново")?;
    let refresh = t["refresh_token"]
        .as_str()
        .unwrap_or(acc.refresh_token.as_str());

    let renewed = authenticate_chain(&client, access, refresh).await?;
    save(app, &renewed)?;
    Ok(Some(renewed))
}

#[tauri::command]
pub async fn get_account(app: tauri::AppHandle) -> Option<PublicAccount> {
    let acc = load(&app)?;
    Some(to_public(&acc).await)
}

#[tauri::command]
pub fn sign_out(app: tauri::AppHandle) -> Result<(), String> {
    let path = account_path(&app)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn sign_in(app: tauri::AppHandle) -> Result<PublicAccount, String> {
    if CLIENT_ID.is_empty() {
        return Err("Не указан Client ID приложения Azure".to_string());
    }

    if let Some(existing) = app.get_webview_window("ms-auth") {
        let _ = existing.close();
    }

    let verifier = generate_pkce_verifier();

    let login_url = format!(
        "{}?{}",
        AUTH_URL,
        form(&[
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", REDIRECT_URI),
            ("scope", SCOPE),
            ("prompt", "select_account"),
            ("code_challenge", verifier.as_str()),
            ("code_challenge_method", "plain"),
        ])
    );

    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx_nav = Arc::new(Mutex::new(Some(tx)));
    let tx_close = tx_nav.clone();

    let parsed_url = login_url
        .parse()
        .map_err(|e| format!("Ошибка URL: {}", e))?;
    let app_for_nav = app.clone();

    let auth_window = WebviewWindowBuilder::new(&app, "ms-auth", WebviewUrl::External(parsed_url))
        .title("Вход в аккаунт Microsoft")
        .inner_size(460.0, 660.0)
        .resizable(false)
        .center()
        .on_navigation(move |url| {
            let url_str = url.as_str();
            if url_str.starts_with(REDIRECT_URI) {
                let code = url
                    .query_pairs()
                    .find(|(k, _)| k == "code")
                    .map(|(_, v)| v.into_owned());
                let err = url
                    .query_pairs()
                    .find(|(k, _)| k == "error_description" || k == "error")
                    .map(|(_, v)| v.into_owned());

                if let Some(sender) = tx_nav.lock().unwrap().take() {
                    if let Some(c) = code {
                        let _ = sender.send(Ok(c));
                    } else {
                        let _ = sender.send(Err(err.unwrap_or_else(|| "Вход отменён".into())));
                    }
                }

                if let Some(win) = app_for_nav.get_webview_window("ms-auth") {
                    let _ = win.close();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| format!("Не удалось открыть окно входа: {}", e))?;

    auth_window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            if let Some(sender) = tx_close.lock().unwrap().take() {
                let _ = sender.send(Err("Окно входа закрыто пользователем".into()));
            }
        }
    });

    let code = rx
        .await
        .map_err(|_| "Процесс авторизации был прерван".to_string())??;

    let client = http()?;
    let t = post_form(
        &client,
        TOKEN_URL,
        &[
            ("client_id", CLIENT_ID),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT_URI),
            ("scope", SCOPE),
            ("code_verifier", verifier.as_str()),
        ],
    )
    .await?;

    let access = t["access_token"].as_str().ok_or_else(|| {
        let desc = t["error_description"]
            .as_str()
            .unwrap_or("неизвестная ошибка");
        format!("Microsoft не выдал токен: {}", desc)
    })?;
    let refresh = t["refresh_token"].as_str().unwrap_or("");

    let acc = authenticate_chain(&client, access, refresh).await?;
    save(&app, &acc)?;
    Ok(to_public(&acc).await)
}
