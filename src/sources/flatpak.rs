use crate::cache;
use crate::model::{classify, App};
use crate::util::{
    clean_license, clean_text, curl_get, curl_post_json, percent_encode, run_local, strip_html,
};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

pub const TTL_SEARCH: Duration = Duration::from_secs(10 * 60);
pub const TTL_DETAILS: Duration = Duration::from_secs(6 * 3600);
pub const TTL_INSTALLED: Duration = Duration::from_secs(10);

const SEARCH_URL: &str = "https://flathub.org/api/v2/search";
const APPSTREAM_URL: &str = "https://flathub.org/api/v2/appstream/";

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str())
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn app_from_hit(h: &Value, installed: &HashSet<String>) -> Option<App> {
    let package = h
        .get("app_id")
        .or_else(|| h.get("id"))
        .and_then(|x| x.as_str())?
        .to_string();
    let name = h
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(&package)
        .to_string();
    let summary = h
        .get("summary")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let mut categories = str_list(h.get("main_categories"));
    categories.extend(str_list(h.get("sub_categories")));

    let description = h
        .get("description")
        .and_then(|x| x.as_str())
        .map(strip_html)
        .filter(|s| !s.is_empty());

    let section = classify("flatpak", &categories, &format!("{} {}", name, summary));

    let icon = h
        .get("icon")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Some(App {
        id: format!("flatpak:{}", package),
        source: "flatpak".into(),
        installed: installed.contains(&package),
        package,
        name,
        summary,
        description,
        icon,
        screenshots: Vec::new(), // догружаются в details()
        license: clean_license(h.get("project_license").and_then(|x| x.as_str())),
        version: clean_text(h.get("version").and_then(|x| x.as_str())),
        developer: clean_text(h.get("developer_name").and_then(|x| x.as_str())),
        homepage: clean_text(
            h.get("homepage")
                .or_else(|| h.get("url"))
                .and_then(|x| x.as_str()),
        ),
        categories,
        section,
    })
}

fn pick_screenshot(ss: &Value) -> Option<String> {
    let sizes = ss.get("sizes")?.as_array()?;
    let width_of = |s: &Value| -> u32 {
        s.get("width")
            .and_then(|w| {
                w.as_str()
                    .and_then(|x| x.parse::<u32>().ok())
                    .or_else(|| w.as_u64().map(|x| x as u32))
            })
            .unwrap_or(0)
    };
    // Берём наименьший вариант шириной >= 1000px, иначе — самый широкий.
    let mut best: Option<(u32, String)> = None;
    for s in sizes {
        let src = match s.get("src").and_then(|x| x.as_str()) {
            Some(x) => x,
            None => continue,
        };
        let w = width_of(s);
        if w >= 1000 && best.as_ref().map(|(bw, _)| w < *bw).unwrap_or(true) {
            best = Some((w, src.to_string()));
        }
    }
    if best.is_none() {
        for s in sizes {
            if let Some(src) = s.get("src").and_then(|x| x.as_str()) {
                let w = width_of(s);
                if best.as_ref().map(|(bw, _)| w > *bw).unwrap_or(true) {
                    best = Some((w, src.to_string()));
                }
            }
        }
    }
    best.map(|(_, s)| s)
}

/// Установленные flatpak-приложения (application id).
pub(crate) fn installed_set() -> HashSet<String> {
    if let Some(s) = cache::get_fresh("flatpak:installed", TTL_INSTALLED) {
        return s
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();
    }
    let mut set = HashSet::new();
    if let Some(out) = run_local(
        "flatpak",
        &["list", "--app", "--columns=application"],
    ) {
        for line in out.lines() {
            let name = line.trim();
            if !name.is_empty() {
                set.insert(name.to_string());
            }
        }
    }
    let joined = set.iter().cloned().collect::<Vec<_>>().join("\n");
    cache::put("flatpak:installed", &joined);
    set
}

/// Установленные приложения с именами и версиями (для вкладки «Установлено»).
fn installed_basic() -> Vec<App> {
    let mut out = Vec::new();
    if let Some(text) = run_local(
        "flatpak",
        &[
            "list",
            "--app",
            "--columns=application,name,version",
        ],
    ) {
        for line in text.lines() {
            let mut parts = line.split('\t');
            let id = parts.next().unwrap_or("").trim();
            if id.is_empty() {
                continue;
            }
            let name = parts.next().unwrap_or("").trim();
            let version = parts.next().unwrap_or("").trim();
            let mut app = App::new("flatpak", id);
            app.name = if name.is_empty() {
                id.to_string()
            } else {
                name.to_string()
            };
            app.version = clean_text(Some(version));
            app.summary = "Установлено из Flathub".into();
            app.installed = true;
            out.push(app);
        }
    }
    out
}

pub fn installed_apps() -> Vec<App> {
    let basic = installed_basic();
    let mut apps: Vec<App> = basic
        .iter()
        .take(24)
        .filter_map(|a| details(&a.package).ok())
        .collect();
    for b in basic {
        if !apps.iter().any(|a| a.package == b.package) {
            apps.push(b);
        }
    }
    apps
}

/// Поиск по Flathub (пустой запрос возвращает популярные приложения).
pub fn search(q: &str) -> Result<Vec<App>, String> {
    let q_trim = q.trim();
    let key = format!("flatpak:search:{}", q_trim.to_lowercase());
    if let Some(s) = cache::get_fresh(&key, TTL_SEARCH) {
        if let Ok(v) = serde_json::from_str::<Vec<App>>(&s) {
            return Ok(v);
        }
    }

    let body = json!({ "query": q_trim, "filters": [] }).to_string();
    let raw = curl_post_json(SEARCH_URL, &body)?;
    let v: Value = serde_json::from_str(&raw)
        .map_err(|_| "Flathub: некорректный ответ API".to_string())?;
    if let Some(detail) = v.get("detail").and_then(|d| d.as_str()) {
        return Err(format!("Flathub: {}", detail));
    }

    let installed = installed_set();
    let mut apps = Vec::new();
    if let Some(hits) = v.get("hits").and_then(|h| h.as_array()) {
        for h in hits {
            if let Some(mut app) = app_from_hit(h, &installed) {
                // В выдаче поиска скриншотов нет — они приходят в details().
                app.screenshots.clear();
                apps.push(app);
            }
        }
    }
    cache::put(&key, &serde_json::to_string(&apps).unwrap_or_default());
    Ok(apps)
}

/// Подробная карточка из Flathub: иконка, скриншоты, лицензия, описание.
pub fn details(app_id: &str) -> Result<App, String> {
    let key = format!("flatpak:details:{}", app_id);
    if let Some(s) = cache::get_fresh(&key, TTL_DETAILS) {
        if let Ok(mut app) = serde_json::from_str::<App>(&s) {
            app.installed = installed_set().contains(&app.package);
            return Ok(app);
        }
    }

    let url = format!("{}{}", APPSTREAM_URL, percent_encode(app_id));
    let raw = curl_get(&url, &[("Accept", "application/json")])?;
    let v: Value = serde_json::from_str(&raw)
        .map_err(|_| "Flathub: некорректный ответ API".to_string())?;
    if v.get("id").is_none() {
        return Err("Flathub: приложение не найдено".into());
    }

    let package = v
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or(app_id)
        .to_string();
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(&package)
        .to_string();
    let summary = v
        .get("summary")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let mut categories = str_list(v.get("categories"));
    categories.extend(str_list(v.get("main_categories")));

    let screenshots: Vec<String> = v
        .get("screenshots")
        .and_then(|x| x.as_array())
        .map(|arr| arr.iter().filter_map(pick_screenshot).collect())
        .unwrap_or_default();

    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .map(strip_html)
        .filter(|s| !s.is_empty());

    let version = v
        .get("releases")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .and_then(|r| r.get("version"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());

    let homepage = v
        .get("urls")
        .and_then(|u| u.get("homepage"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());

    let section = classify("flatpak", &categories, &format!("{} {}", name, summary));

    let app = App {
        id: format!("flatpak:{}", package),
        source: "flatpak".into(),
        installed: installed_set().contains(&package),
        package,
        name,
        summary,
        description,
        icon: clean_text(v.get("icon").and_then(|x| x.as_str())),
        screenshots,
        license: clean_license(v.get("project_license").and_then(|x| x.as_str())),
        version: clean_text(version.as_deref()),
        developer: clean_text(v.get("developer_name").and_then(|x| x.as_str())),
        homepage: clean_text(homepage.as_deref()),
        categories,
        section,
    };
    cache::put(&key, &serde_json::to_string(&app).unwrap_or_default());
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_smallest_screenshot_at_least_1000px_wide() {
        let shot = json!({"sizes": [
            {"width": "1892", "src": "https://x/orig.png"},
            {"width": "1248", "src": "https://x/mid.png"},
            {"width": "752", "src": "https://x/small.png"}
        ]});
        assert_eq!(pick_screenshot(&shot).as_deref(), Some("https://x/mid.png"));
    }

    #[test]
    fn screenshot_fallback_is_widest_available() {
        let shot = json!({"sizes": [
            {"width": "300", "src": "https://x/a.png"},
            {"width": "640", "src": "https://x/b.png"}
        ]});
        assert_eq!(pick_screenshot(&shot).as_deref(), Some("https://x/b.png"));
        assert_eq!(pick_screenshot(&json!({"sizes": []})), None);
    }

    #[test]
    fn parses_flathub_hit() {
        let hit = json!({
            "app_id": "org.example.App",
            "name": "Example",
            "summary": "Demo app",
            "icon": "https://x/icon.png",
            "project_license": "GPL-3.0",
            "developer_name": "Dev",
            "main_categories": ["Development"],
            "description": "<p>Hello</p>"
        });
        let app = app_from_hit(&hit, &HashSet::new()).unwrap();
        assert_eq!(app.id, "flatpak:org.example.App");
        assert_eq!(app.section, "dev");
        assert_eq!(app.license.as_deref(), Some("GPL-3.0"));
        assert_eq!(app.description.as_deref(), Some("Hello"));
        assert!(!app.installed);
    }
}
