pub mod apt;
pub mod flatpak;
pub mod snap;

use crate::cache;
use crate::model::App;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

/// Популярные snap-приложения, которые показываем на главной и во вкладке «Приложения».
const SNAP_PICKS: &[&str] = &[
    "code",
    "telegram-desktop",
    "firefox",
    "gimp",
    "obs-studio",
    "blender",
    "postman",
    "docker",
];

/// Сбрасывает кэш списка установленных после завершения установки/удаления.
pub fn invalidate_installed(source: &str) {
    cache::remove(&format!("{}:installed", source));
}

/// Проставляет актуальный флаг «установлено» по данным всех источников.
pub fn refresh_installed(apps: &mut [App]) {
    if apps.is_empty() {
        return;
    }
    let snap_set = snap::installed_set();
    let fp_set = flatpak::installed_set();
    let apt_set = apt::installed_set();
    for a in apps.iter_mut() {
        a.installed = match a.source.as_str() {
            "snap" => snap_set.contains(&a.package),
            "flatpak" => fp_set.contains(&a.package),
            "apt" => apt_set.contains(&a.package),
            _ => false,
        };
    }
}

fn dedup(apps: &mut Vec<App>) {
    let mut seen = HashSet::new();
    apps.retain(|a| seen.insert(a.id.clone()));
}

/// Общий поиск по Flathub, Snap Store и APT.
pub fn search(q: &str, source: &str) -> (Vec<App>, BTreeMap<String, String>) {
    let q = q.trim();
    let mut errors: BTreeMap<String, String> = BTreeMap::new();
    if q.is_empty() {
        return (Vec::new(), errors);
    }
    let mut apps: Vec<App> = Vec::new();

    let internal = || "внутренняя ошибка".to_string();
    let (fp, sn, ap) = std::thread::scope(|s| {
        let fp_h = if source == "all" || source == "flatpak" {
            Some(s.spawn(|| flatpak::search(q)))
        } else {
            None
        };
        let sn_h = if source == "all" || source == "snap" {
            Some(s.spawn(|| snap::search(q, None, 24)))
        } else {
            None
        };
        let ap_h = if source == "all" || source == "apt" {
            Some(s.spawn(|| apt::search(q)))
        } else {
            None
        };
        (
            fp_h.map(|h| h.join().unwrap_or_else(|_| Err(internal()))),
            sn_h.map(|h| h.join().unwrap_or_else(|_| Err(internal()))),
            ap_h.map(|h| h.join().unwrap_or_else(|_| Err(internal()))),
        )
    });

    if let Some(r) = fp {
        match r {
            Ok(v) => apps.extend(v),
            Err(e) => {
                errors.insert("flatpak".into(), e);
            }
        }
    }
    if let Some(r) = sn {
        match r {
            Ok(v) => apps.extend(v),
            Err(e) => {
                errors.insert("snap".into(), e);
            }
        }
    }
    if let Some(r) = ap {
        match r {
            Ok(v) => apps.extend(v),
            Err(e) => {
                errors.insert("apt".into(), e);
            }
        }
    }

    dedup(&mut apps);

    let ql = q.to_lowercase();
    let src_rank = |s: &str| match s {
        "flatpak" => 0u8,
        "snap" => 1,
        "apt" => 2,
        _ => 3,
    };
    apps.sort_by(|a, b| {
        let score = |app: &App| -> (u8, u8, u8, usize) {
            let n = app.name.to_lowercase();
            let p = app.package.to_lowercase();
            let exact = if n == ql || p == ql {
                0
            } else if n.starts_with(&ql) || p.starts_with(&ql) {
                1
            } else {
                2
            };
            (
                exact,
                if app.installed { 0 } else { 1 },
                src_rank(&app.source),
                app.name.chars().count(),
            )
        };
        score(a)
            .cmp(&score(b))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps.truncate(60);
    refresh_installed(&mut apps);
    (apps, errors)
}

fn games() -> Vec<App> {
    let mut out = snap::search("", Some("games"), 24).unwrap_or_default();
    let fp = flatpak::search("game").unwrap_or_default();
    out.extend(fp.into_iter().filter(|a| a.section == "games").take(12));
    dedup(&mut out);
    refresh_installed(&mut out);
    out
}

/// Главная страница: подборки приложений, игр и языков программирования.
pub fn home() -> Value {
    let (popular, snap_picks, games, langs) = std::thread::scope(|s| {
        let a = s.spawn(|| {
            flatpak::search("")
                .unwrap_or_default()
                .into_iter()
                .take(12)
                .collect::<Vec<_>>()
        });
        let b = s.spawn(|| snap::details_many(SNAP_PICKS));
        let c = s.spawn(games);
        let d = s.spawn(|| apt::details_many(&apt::CURATED_LANGS[..10]));
        (
            a.join().unwrap_or_default(),
            b.join().unwrap_or_default(),
            c.join().unwrap_or_default(),
            d.join().unwrap_or_default(),
        )
    });
    let mut popular = popular;
    let mut snap_picks = snap_picks;
    let mut langs = langs;
    refresh_installed(&mut popular);
    refresh_installed(&mut snap_picks);
    refresh_installed(&mut langs);
    json!({
        "popular": popular,
        "snap_picks": snap_picks,
        "games": games.into_iter().take(8).collect::<Vec<_>>(),
        "langs": langs,
        "langs_total": apt::CURATED_LANGS.len(),
    })
}

/// Вкладки-разделы магазина.
pub fn browse(tab: &str) -> Value {
    let mut apps: Vec<App> = match tab {
        "apps" => {
            let mut v = flatpak::search("").unwrap_or_default();
            v.truncate(30);
            v.extend(snap::details_many(SNAP_PICKS));
            v
        }
        "dev" => {
            let mut v = snap::search("", Some("development"), 24).unwrap_or_default();
            let fp: Vec<App> = flatpak::search("code")
                .unwrap_or_default()
                .into_iter()
                .filter(|a| a.section == "dev")
                .take(8)
                .collect();
            v.extend(fp);
            v.extend(apt::details_many(apt::CURATED_DEV));
            v
        }
        "games" => games(),
        "langs" => apt::details_many(apt::CURATED_LANGS),
        "packages" => apt::details_many(apt::CURATED_LIBS),
        _ => Vec::new(),
    };
    dedup(&mut apps);
    refresh_installed(&mut apps);
    json!({ "tab": tab, "results": apps })
}

/// Установленные snap- и flatpak-приложения.
pub fn installed() -> Value {
    let (mut snap_apps, mut fp_apps) = std::thread::scope(|s| {
        let a = s.spawn(snap::installed_apps);
        let b = s.spawn(flatpak::installed_apps);
        (
            a.join().unwrap_or_default(),
            b.join().unwrap_or_default(),
        )
    });
    for a in snap_apps.iter_mut().chain(fp_apps.iter_mut()) {
        a.installed = true;
    }
    let mut all = snap_apps;
    all.extend(fp_apps);
    all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let total = all.len();
    json!({ "results": all, "total": total })
}

/// Детальная карточка из нужного источника.
pub fn details(source: &str, id: &str) -> Result<App, String> {
    let mut app = match source {
        "flatpak" => flatpak::details(id)?,
        "snap" => snap::details(id)?,
        "apt" => apt::details(id)?,
        _ => return Err("неизвестный источник".into()),
    };
    refresh_installed(std::slice::from_mut(&mut app));
    Ok(app)
}

/// Проверка, что имя пакета безопасно подставить в команду установки.
pub fn valid_package(source: &str, id: &str) -> bool {
    if id.is_empty() || id.len() > 200 {
        return false;
    }
    match source {
        "flatpak" => id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-'),
        "snap" => id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "apt" => id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'.' || b == b'-'),
        _ => false,
    }
}
