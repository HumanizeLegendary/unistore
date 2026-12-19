use crate::cache;
use crate::model::{classify, App};
use crate::util::{clean_license, clean_text, curl_get, percent_encode, run_local, strip_html};
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;

pub const TTL_SEARCH: Duration = Duration::from_secs(10 * 60);
pub const TTL_DETAILS: Duration = Duration::from_secs(6 * 3600);
pub const TTL_INSTALLED: Duration = Duration::from_secs(10);

const BASE: &str = "https://api.snapcraft.io/api/v1/snaps";
const FIELDS: &str = "title,summary,description,icon_url,screenshot_urls,license,publisher,version,package_name,sections";

fn api_get(path: &str) -> Result<Value, String> {
    let url = format!("{}/{}", BASE, path);
    let raw = curl_get(
        &url,
        &[("X-Ubuntu-Series", "16"), ("Accept", "application/json")],
    )?;
    let v: Value = serde_json::from_str(&raw)
        .map_err(|_| "Snap Store: некорректный ответ API".to_string())?;

    if let Some(arr) = v.get("error-list").and_then(|x| x.as_array()) {
        if let Some(first) = arr.first() {
            let msg = first
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("ошибка API");
            return Err(format!("Snap Store: {}", msg));
        }
    }
    if v.get("result").and_then(|r| r.as_str()) == Some("error") {
        let msg = v
            .get("errors")
            .and_then(|e| e.as_array())
            .and_then(|a| a.first())
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("ошибка API");
        return Err(format!("Snap Store: {}", msg));
    }
    Ok(v)
}

fn app_from_value(v: &Value) -> Option<App> {
    let package = v
        .get("package_name")
        .or_else(|| v.get("name"))
        .and_then(|x| x.as_str())?
        .to_string();
    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(&package)
        .to_string();
    let summary = v
        .get("summary")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let categories: Vec<String> = v
        .get("sections")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    s.get("name")
                        .and_then(|n| n.as_str())
                        .map(|n| n.to_string())
                        .or_else(|| s.as_str().map(|n| n.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let screenshots: Vec<String> = v
        .get("screenshot_urls")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str())
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();

    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .map(strip_html)
        .filter(|s| !s.is_empty());

    let section = classify(
        "snap",
        &categories,
        &format!("{} {}", title, summary),
    );

    let homepage = clean_text(v.get("store_url").and_then(|x| x.as_str()))
        .or_else(|| Some(format!("https://snapcraft.io/{}", package)));

    Some(App {
        id: format!("snap:{}", package),
        source: "snap".into(),
        package,
        name: title,
        summary,
        description,
        icon: clean_text(v.get("icon_url").and_then(|x| x.as_str())),
        screenshots,
        license: clean_license(v.get("license").and_then(|x| x.as_str())),
        version: clean_text(v.get("version").and_then(|x| x.as_str())),
        developer: clean_text(v.get("publisher").and_then(|x| x.as_str())),
        homepage,
        categories,
        section,
        installed: false,
    })
}

/// Множество установленных snap-пакетов (кэш на 10 секунд).
pub(crate) fn installed_set() -> HashSet<String> {
    if let Some(s) = cache::get_fresh("snap:installed", TTL_INSTALLED) {
        return s
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();
    }
    let mut set = HashSet::new();
    if let Some(out) = run_local("snap", &["list"]) {
        for line in out.lines().skip(1) {
            if let Some(name) = line.split_whitespace().next() {
                if !name.is_empty() {
                    set.insert(name.to_string());
                }
            }
        }
    }
    let joined = set.iter().cloned().collect::<Vec<_>>().join("\n");
    cache::put("snap:installed", &joined);
    set
}

/// Системные snap-компоненты (базы, темы, mesa), которые не стоит показывать
/// в списке установленных приложений.
fn looks_system_snap(name: &str) -> bool {
    name == "snapd"
        || name == "snapd-desktop-integration"
        || name == "gtk-common-themes"
        || name.starts_with("core")
        || name.starts_with("gnome-")
        || name.starts_with("mesa-")
        || name.starts_with("icon-theme-")
        || name.starts_with("gaming-graphics-")
        || name.ends_with("-core22")
        || name.ends_with("-core24")
        || name.ends_with("-core26")
        || name.ends_with("-2204")
        || name.ends_with("-2404")
        || name.ends_with("-2604")
        || name.ends_with("-sdk")
}

fn installed_names() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(out) = run_local("snap", &["list"]) {
        for line in out.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }
            let name = parts[0];
            let notes = parts.last().copied().unwrap_or("");
            if matches!(notes, "base" | "snapd" | "kernel" | "core" | "gadget") {
                continue;
            }
            if looks_system_snap(name) {
                continue;
            }
            v.push(name.to_string());
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Поиск в Snap Store. Пустой запрос работает только вместе с разделом (section).
pub fn search(q: &str, section: Option<&str>, limit: usize) -> Result<Vec<App>, String> {
    if q.trim().is_empty() && section.is_none() {
        return Ok(Vec::new());
    }
    let key = format!(
        "snap:search:{}:{}:{}",
        section.unwrap_or(""),
        limit,
        q.trim().to_lowercase()
    );
    if let Some(s) = cache::get_fresh(&key, TTL_SEARCH) {
        if let Ok(v) = serde_json::from_str::<Vec<App>>(&s) {
            return Ok(v);
        }
    }

    let mut path = format!(
        "search?q={}&fields={}&size={}",
        percent_encode(q.trim()),
        FIELDS,
        limit
    );
    if let Some(sec) = section {
        path.push_str(&format!("&section={}", percent_encode(sec)));
    }

    let v = api_get(&path)?;
    let installed = installed_set();
    let mut apps = Vec::new();
    if let Some(arr) = v
        .get("_embedded")
        .and_then(|e| e.get("clickindex:package"))
        .and_then(|a| a.as_array())
    {
        for item in arr {
            if let Some(mut app) = app_from_value(item) {
                app.installed = installed.contains(&app.package);
                apps.push(app);
            }
        }
    }
    cache::put(&key, &serde_json::to_string(&apps).unwrap_or_default());
    Ok(apps)
}

/// Подробная карточка snap-пакета (с описанием, иконкой и скриншотами).
pub fn details(name: &str) -> Result<App, String> {
    let key = format!("snap:details:{}", name);
    if let Some(s) = cache::get_fresh(&key, TTL_DETAILS) {
        if let Ok(mut app) = serde_json::from_str::<App>(&s) {
            app.installed = installed_set().contains(&app.package);
            return Ok(app);
        }
    }
    let v = api_get(&format!(
        "details/{}?fields={}",
        percent_encode(name),
        FIELDS
    ))?;
    let mut app =
        app_from_value(&v).ok_or_else(|| "Snap Store: приложение не найдено".to_string())?;
    app.installed = installed_set().contains(&app.package);
    cache::put(&key, &serde_json::to_string(&app).unwrap_or_default());
    Ok(app)
}

/// Несколько карточек параллельно (чанками, чтобы не перегружать API).
pub fn details_many(names: &[&str]) -> Vec<App> {
    let mut out = Vec::new();
    for chunk in names.chunks(6) {
        let part: Vec<App> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|n| {
                    let name = *n;
                    s.spawn(move || details(name).ok())
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok().flatten())
                .collect()
        });
        out.extend(part);
    }
    out
}

/// Установленные snap-приложения в виде карточек.
pub fn installed_apps() -> Vec<App> {
    let names = installed_names();
    let refs: Vec<&str> = names.iter().take(24).map(|s| s.as_str()).collect();
    let mut apps = details_many(&refs);
    // То, что не удалось получить из сети, показываем хотя бы базовой карточкой.
    for name in &names {
        if !apps.iter().any(|a| &a.package == name) {
            let mut app = App::new("snap", name);
            app.name = name.clone();
            app.summary = "Установлено из Snap Store".into();
            app.installed = true;
            apps.push(app);
        }
    }
    apps
}
