use futures::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

const GITHUB_API: &str = "https://api.github.com";
const SHULKR_BASE: &str = "https://www.shulkr.com";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub source: String,
    pub mod_id: String,
    pub format: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub is_icon_preview: bool,
    pub download_url: Option<String>,
    pub project_url: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderError {
    pub provider: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchematicSearchResponse {
    pub items: Vec<SchematicItem>,
    pub errors: Vec<ProviderError>,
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

fn schematics_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("OmniaLauncher/0.1.0")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(crate::net_err)
}

fn is_non_schematic_project(title: &str, description: &str, full_name: &str) -> bool {
    let text = format!("{} {} {}", title, description, full_name).to_lowercase();
    let blocked = [
        "awesome-",
        "viewer",
        "editor",
        "converter",
        "toolset",
        "api",
        "sdk",
        "parser",
        "library",
        "npm",
        "modpack",
        "datapack",
        "data pack",
        "resource pack",
        "resourcepack",
        "texture pack",
        "translation",
        "language",
        "checklist",
        "schematiclear",
    ];
    blocked.iter().any(|word| text.contains(word))
}

/// Возвращает мод и формат только тогда, когда метаданные содержат явное
/// указание на формат. Поисковый фильтр сам по себе не считается доказательством.
fn detect_mod_and_format(text: &str) -> Option<(String, String)> {
    let lower = text.to_lowercase();

    let format = if lower.contains(".litematic") {
        ".litematic"
    } else if lower.contains(".schematic") {
        ".schematic"
    } else if lower.contains(".schem") {
        ".schem"
    } else if lower.contains(".nbt") {
        ".nbt"
    } else {
        return None;
    };

    let mod_id = match format {
        ".litematic" => "litematica",
        ".schem" | ".schematic" => "worldedit",
        ".nbt" if lower.contains("create") => "create",
        // NBT используется не только Create, поэтому без явного упоминания
        // Create не приписываем схему этому моду.
        ".nbt" => return None,
        _ => return None,
    };

    Some((mod_id.to_string(), format.to_string()))
}

pub trait SchematicProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn search<'a>(
        &'a self,
        client: &'a reqwest::Client,
        query: &'a str,
        mod_filter: &'a str,
        limit: u32,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SchematicItem>, String>> + Send + 'a>>;
}

/// Провайдер Shulkr (https://www.shulkr.com/en/schematics)
pub struct ShulkrSchematicsProvider;

impl ShulkrSchematicsProvider {
    fn extract_json_objects(html: &str) -> Vec<Value> {
        let mut found = Vec::new();
        let markers = [
            r#"<script id="__NEXT_DATA__" type="application/json">"#,
            r#"<script type="application/ld+json">"#,
        ];
        for marker in markers {
            let mut rest = html;
            while let Some(start) = rest.find(marker) {
                let after = &rest[start + marker.len()..];
                if let Some(end) = after.find("</script>") {
                    let raw = after[..end].trim();
                    if let Ok(val) = serde_json::from_str::<Value>(raw) {
                        found.push(val);
                    }
                    rest = &after[end + 9..];
                } else {
                    break;
                }
            }
        }
        found
    }

    fn collect_shulkr_from_json(
        val: &Value,
        out: &mut Vec<SchematicItem>,
        seen: &mut HashSet<String>,
    ) {
        match val {
            Value::Array(arr) => {
                for item in arr {
                    Self::collect_shulkr_from_json(item, out, seen);
                }
            }
            Value::Object(map) => {
                let slug = map.get("slug").and_then(|v| v.as_str()).unwrap_or("");
                let title = map
                    .get("title")
                    .or_else(|| map.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                if !slug.is_empty()
                    && !title.is_empty()
                    && (map.contains_key("downloads")
                        || map.contains_key("format")
                        || map.contains_key("thumbnailUrl")
                        || map.contains_key("previewUrl")
                        || map.contains_key("imageUrl"))
                    && seen.insert(slug.to_string())
                {
                    let author = map
                        .get("authorName")
                        .or_else(|| {
                            map.get("author")
                                .and_then(|a| a.get("username").or_else(|| a.get("name")))
                        })
                        .or_else(|| map.get("username"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Shulkr Creator")
                        .to_string();

                    let description = map
                        .get("description")
                        .or_else(|| map.get("summary"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Схема постройки из каталога Shulkr.")
                        .to_string();

                    let raw_img = map
                        .get("thumbnailUrl")
                        .or_else(|| map.get("previewUrl"))
                        .or_else(|| map.get("imageUrl"))
                        .or_else(|| map.get("coverImage"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| {
                            if s.starts_with("http") {
                                s.to_string()
                            } else if s.starts_with('/') {
                                format!("{}{}", SHULKR_BASE, s)
                            } else {
                                format!("{}/{}", SHULKR_BASE, s)
                            }
                        });

                    let raw_fmt = map
                        .get("format")
                        .or_else(|| map.get("fileFormat"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    let combined = format!("{} {} {} {}", title, description, raw_fmt, slug);
                    let Some((mod_id, format)) = detect_mod_and_format(&combined) else {
                        // Не показываем запись с выдуманным форматом или модом.
                        for v in map.values() {
                            Self::collect_shulkr_from_json(v, out, seen);
                        }
                        return;
                    };

                    out.push(SchematicItem {
                        id: format!("shulkr:{}", slug),
                        title: title.to_string(),
                        author,
                        source: "Shulkr".to_string(),
                        mod_id,
                        format,
                        description,
                        preview_url: raw_img,
                        is_icon_preview: false,
                        download_url: None,
                        project_url: Some(format!("{}/en/schematics/{}", SHULKR_BASE, slug)),
                        project_id: Some(slug.to_string()),
                    });
                }

                for v in map.values() {
                    Self::collect_shulkr_from_json(v, out, seen);
                }
            }
            _ => {}
        }
    }

    async fn search_inner(
        client: &reqwest::Client,
        query: &str,
        mod_filter: &str,
        limit: u32,
    ) -> Result<Vec<SchematicItem>, String> {
        let base_q = query.trim();
        let url = if base_q.is_empty() {
            format!("{}/en/schematics", SHULKR_BASE)
        } else {
            format!("{}/en/schematics?q={}", SHULKR_BASE, enc(base_q))
        };

        let resp = client
            .get(&url)
            .header("Accept", "text/html,application/xhtml+xml")
            .send()
            .await
            .map_err(crate::net_err)?;

        if !resp.status().is_success() {
            return Err(format!("Shulkr вернул статус {}", resp.status()));
        }

        let html = resp.text().await.map_err(crate::net_err)?;
        let mut items = Vec::new();
        let mut seen = HashSet::new();

        for json_val in Self::extract_json_objects(&html) {
            Self::collect_shulkr_from_json(&json_val, &mut items, &mut seen);
        }

        if items.is_empty() {
            return Err("Каталог Shulkr загружается через клиентский скрипт без открытого JSON в HTML".to_string());
        }

        let q_lower = base_q.to_lowercase();
        let filtered = items
            .into_iter()
            .filter(|item| {
                let mod_ok =
                    mod_filter.is_empty() || mod_filter == "all" || item.mod_id == mod_filter;
                if !mod_ok {
                    return false;
                }
                if q_lower.is_empty() {
                    return true;
                }
                item.title.to_lowercase().contains(&q_lower)
                    || item.author.to_lowercase().contains(&q_lower)
                    || item.description.to_lowercase().contains(&q_lower)
                    || item.format.to_lowercase().contains(&q_lower)
            })
            .take(limit as usize)
            .collect();

        Ok(filtered)
    }
}

impl SchematicProvider for ShulkrSchematicsProvider {
    fn name(&self) -> &'static str {
        "Shulkr"
    }

    fn search<'a>(
        &'a self,
        client: &'a reqwest::Client,
        query: &'a str,
        mod_filter: &'a str,
        limit: u32,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SchematicItem>, String>> + Send + 'a>> {
        Box::pin(Self::search_inner(client, query, mod_filter, limit))
    }
}

/// Провайдер GitHub Search API (репозитории со схематиками построек)
pub struct GitHubSchematicsProvider;

impl GitHubSchematicsProvider {
    async fn fetch_repos(
        client: &reqwest::Client,
        topic_q: &str,
        per_page: u32,
    ) -> Result<Vec<Value>, String> {
        let url = format!(
            "{}/search/repositories?q={}&sort=stars&order=desc&per_page={}",
            GITHUB_API,
            enc(topic_q),
            per_page.clamp(1, 30)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(crate::net_err)?;

        if !resp.status().is_success() {
            return Err(format!("GitHub API вернул статус {}", resp.status()));
        }

        let json: Value = resp.json().await.map_err(crate::net_err)?;
        Ok(json["items"].as_array().cloned().unwrap_or_default())
    }

    async fn search_inner(
        client: &reqwest::Client,
        query: &str,
        mod_filter: &str,
        limit: u32,
    ) -> Result<Vec<SchematicItem>, String> {
        let base_q = query.trim();

        let queries: Vec<String> = match mod_filter {
            "create" => vec![if base_q.is_empty() {
                "\"create\" schematic nbt minecraft".to_string()
            } else {
                format!("{} create schematic nbt", base_q)
            }],
            "worldedit" => vec![if base_q.is_empty() {
                "\"worldedit\" schematic schem minecraft".to_string()
            } else {
                format!("{} worldedit schem schematic", base_q)
            }],
            "litematica" => vec![if base_q.is_empty() {
                "\"litematica\" schematic minecraft".to_string()
            } else {
                format!("{} litematica", base_q)
            }],
            _ => {
                if base_q.is_empty() {
                    vec![
                        "\"create\" schematic nbt minecraft".to_string(),
                        "\"worldedit\" schem minecraft".to_string(),
                        "\"litematica\" schematic minecraft".to_string(),
                    ]
                } else {
                    vec![
                        format!("{} create schematic nbt", base_q),
                        format!("{} worldedit schem", base_q),
                        format!("{} litematica", base_q),
                    ]
                }
            }
        };

        let per_query = if queries.len() > 1 {
            (limit / queries.len() as u32).clamp(6, 12)
        } else {
            limit.clamp(1, 25)
        };

        let mut seen_repo_ids = HashSet::new();
        let mut out = Vec::new();

        for topic_q in queries {
            let repos = Self::fetch_repos(client, &topic_q, per_query).await?;
            for repo in repos {
                let repo_id = repo["id"].as_u64().unwrap_or(0);
                if repo_id == 0 || !seen_repo_ids.insert(repo_id) {
                    continue;
                }
                let full_name = repo["full_name"].as_str().unwrap_or("");
                if full_name.is_empty() {
                    continue;
                }

                let raw_name = repo["name"].as_str().unwrap_or(full_name);
                let title = raw_name.replace(['-', '_'], " ");
                let author = repo["owner"]["login"]
                    .as_str()
                    .unwrap_or("GitHub User")
                    .to_string();
                let description = repo["description"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Репозиторий со схематиками построек Minecraft.")
                    .to_string();

                if is_non_schematic_project(&title, &description, full_name) {
                    continue;
                }

                let avatar_url = repo["owner"]["avatar_url"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string());
                let html_url = repo["html_url"]
                    .as_str()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("https://github.com/{}", full_name));
                let topics_text = repo["topics"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();

                let combined_meta = format!("{} {} {} {}", title, description, topics_text, full_name);
                let Some((mod_id, format)) = detect_mod_and_format(&combined_meta) else {
                    continue;
                };
                if mod_filter != "" && mod_filter != "all" && mod_id != mod_filter {
                    continue;
                }

                out.push(SchematicItem {
                    id: format!("github:{}", repo_id),
                    title,
                    author,
                    source: "GitHub".to_string(),
                    mod_id,
                    format,
                    description,
                    preview_url: avatar_url,
                    is_icon_preview: true,
                    // ZIP репозитория не является файлом схемы; не выдаём его
                    // за прямую ссылку на .nbt/.schem/.litematic.
                    download_url: None,
                    project_url: Some(html_url),
                    project_id: Some(full_name.to_string()),
                });
            }
        }

        Ok(out)
    }
}

impl SchematicProvider for GitHubSchematicsProvider {
    fn name(&self) -> &'static str {
        "GitHub"
    }

    fn search<'a>(
        &'a self,
        client: &'a reqwest::Client,
        query: &'a str,
        mod_filter: &'a str,
        limit: u32,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SchematicItem>, String>> + Send + 'a>> {
        Box::pin(Self::search_inner(client, query, mod_filter, limit))
    }
}

#[tauri::command]
pub async fn search_schematics(
    query: String,
    mod_filter: String,
    limit: Option<u32>,
) -> Result<SchematicSearchResponse, String> {
    let client = schematics_client()?;
    let cap = limit.unwrap_or(30).clamp(1, 50);
    let normalized_mod = mod_filter.trim().to_lowercase();

    let providers: Vec<Box<dyn SchematicProvider>> = vec![
        Box::new(ShulkrSchematicsProvider),
        Box::new(GitHubSchematicsProvider),
    ];

    let futures = providers.into_iter().map(|provider| {
        let client = client.clone();
        let query = query.clone();
        let mod_filter = normalized_mod.clone();
        async move {
            let name = provider.name().to_string();
            let res = provider.search(&client, &query, &mod_filter, cap).await;
            (name, res)
        }
    });

    let results = join_all(futures).await;
    let mut groups: Vec<Vec<SchematicItem>> = Vec::new();
    let mut errors = Vec::new();

    for (provider_name, res) in results {
        match res {
            Ok(found) if !found.is_empty() => groups.push(found),
            Ok(_) => {}
            Err(message) => errors.push(ProviderError {
                provider: provider_name,
                message,
            }),
        }
    }

    let mut items = Vec::new();
    let max_len = groups.iter().map(|g| g.len()).max().unwrap_or(0);
    for idx in 0..max_len {
        for group in &groups {
            if let Some(item) = group.get(idx) {
                items.push(item.clone());
            }
        }
    }

    Ok(SchematicSearchResponse { items, errors })
}