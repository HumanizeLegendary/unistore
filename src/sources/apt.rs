use crate::cache;
use crate::icons;
use crate::model::{classify, App};
use crate::util::{clean_text, run_local};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

pub const TTL_SEARCH: Duration = Duration::from_secs(10 * 60);
pub const TTL_DETAILS: Duration = Duration::from_secs(6 * 3600);
pub const TTL_INSTALLED: Duration = Duration::from_secs(15);

/// Языки программирования и среды разработки, доступные в APT.
pub const CURATED_LANGS: &[&str] = &[
    "python3", "nodejs", "rustc", "cargo", "golang-go", "default-jdk", "gcc", "g++",
    "clang", "php-cli", "ruby", "lua5.4", "ghc", "elixir", "erlang", "nim", "perl",
    "r-base-core", "dotnet-sdk-8.0", "typescript", "kotlin", "scala", "dart", "zig",
    "ocaml", "racket", "swi-prolog", "guile-3.0", "tcl", "nasm",
];

/// Популярные библиотеки и заголовочные файлы для разработки.
pub const CURATED_LIBS: &[&str] = &[
    "libssl-dev", "zlib1g-dev", "libcurl4-openssl-dev", "libsqlite3-dev",
    "libboost-all-dev", "libgtk-4-dev", "qt6-base-dev", "libsdl2-dev",
    "libglfw3-dev", "libopenblas-dev", "libffi-dev", "libxml2-dev", "libpq-dev",
    "libyaml-dev", "libpcre2-dev", "libreadline-dev", "libncurses-dev",
    "libpng-dev", "libjpeg-dev", "libwebp-dev", "libavcodec-dev",
    "libusb-1.0-0-dev", "libgit2-dev", "libevent-dev", "libuv1-dev",
    "libzmq3-dev", "libprotobuf-dev", "libeigen3-dev",
];

/// Базовые инструменты разработчика из APT.
pub const CURATED_DEV: &[&str] = &[
    "build-essential", "git", "cmake", "ninja-build", "pkg-config", "gdb",
    "make", "docker.io", "sqlite3", "redis-server", "nginx", "neovim", "tmux",
    "htop", "jq", "ripgrep", "fd-find", "fzf", "curl", "wget", "openssh-client",
];

/// Установленные пакеты APT (кэш на 15 секунд).
pub(crate) fn installed_set() -> HashSet<String> {
    if let Some(s) = cache::get_fresh("apt:installed", TTL_INSTALLED) {
        return s
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();
    }
    let mut set = HashSet::new();
    if let Some(out) = run_local(
        "dpkg-query",
        &["-W", "-f=${Package}\t${db:Status-Status}\n"],
    ) {
        for line in out.lines() {
            let mut parts = line.split('\t');
            let name = parts.next().unwrap_or("").trim();
            let status = parts.next().unwrap_or("").trim();
            if !name.is_empty() && status == "installed" {
                set.insert(name.to_string());
            }
        }
    }
    let joined = set.iter().cloned().collect::<Vec<_>>().join("\n");
    cache::put("apt:installed", &joined);
    set
}

fn pretty_name(pkg: &str) -> String {
    match pkg {
        "python3" => "Python 3".into(),
        "python3-pip" => "pip (Python)".into(),
        "python3-venv" => "venv (Python)".into(),
        "nodejs" => "Node.js".into(),
        "npm" => "npm".into(),
        "rustc" => "Rust (rustc)".into(),
        "cargo" => "Cargo".into(),
        "golang-go" => "Go (golang)".into(),
        "default-jdk" => "Java (OpenJDK)".into(),
        "gcc" => "GCC (C)".into(),
        "g++" => "G++ (C++)".into(),
        "clang" => "Clang (C/C++)".into(),
        "php-cli" => "PHP".into(),
        "ruby" => "Ruby".into(),
        "lua5.4" => "Lua 5.4".into(),
        "ghc" => "Haskell (GHC)".into(),
        "elixir" => "Elixir".into(),
        "erlang" => "Erlang".into(),
        "nim" => "Nim".into(),
        "perl" => "Perl".into(),
        "r-base-core" => "R".into(),
        "dotnet-sdk-8.0" => ".NET SDK 8".into(),
        "typescript" => "TypeScript".into(),
        "kotlin" => "Kotlin".into(),
        "scala" => "Scala".into(),
        "dart" => "Dart".into(),
        "zig" => "Zig".into(),
        "ocaml" => "OCaml".into(),
        "racket" => "Racket".into(),
        "swi-prolog" => "Prolog (SWI)".into(),
        "guile-3.0" => "Guile (Scheme)".into(),
        "tcl" => "Tcl".into(),
        "nasm" => "NASM (ассемблер)".into(),
        "build-essential" => "Build Essential (gcc/make)".into(),
        "git" => "Git".into(),
        "cmake" => "CMake".into(),
        "ninja-build" => "Ninja".into(),
        "pkg-config" => "pkg-config".into(),
        "gdb" => "GDB".into(),
        "make" => "Make".into(),
        "docker.io" => "Docker".into(),
        "sqlite3" => "SQLite 3".into(),
        "redis-server" => "Redis".into(),
        "nginx" => "Nginx".into(),
        "neovim" => "Neovim".into(),
        "tmux" => "tmux".into(),
        "htop" => "htop".into(),
        "jq" => "jq".into(),
        "ripgrep" => "ripgrep".into(),
        "fd-find" => "fd".into(),
        "fzf" => "fzf".into(),
        "curl" => "curl".into(),
        "wget" => "Wget".into(),
        "openssh-client" => "OpenSSH Client".into(),
        _ => pkg.to_string(),
    }
}

/// Лицензия APT-пакета берётся из /usr/share/doc/<пакет>/copyright.
fn read_license(pkg: &str) -> Option<String> {
    let path = format!("/usr/share/doc/{}/copyright", pkg);
    let content = std::fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("License:") {
            let v = rest.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

struct ShowInfo {
    package: String,
    version: Option<String>,
    section: Option<String>,
    homepage: Option<String>,
    summary: String,
    description: String,
}

impl ShowInfo {
    fn to_app(&self) -> App {
        let section_raw = self.section.clone().unwrap_or_default();
        let section_norm = section_raw.rsplit('/').next().unwrap_or("").to_string();
        let cats = if section_norm.is_empty() {
            Vec::new()
        } else {
            vec![section_norm]
        };
        let mut app = App::new("apt", &self.package);
        app.name = pretty_name(&self.package);
        app.summary = if self.summary.is_empty() {
            "Пакет APT".into()
        } else {
            self.summary.clone()
        };
        app.description = clean_text(Some(&self.description));
        app.version = self.version.clone();
        app.homepage = self.homepage.clone();
        app.license = read_license(&self.package);
        // Логотип подгружается через прокси-эндпоинт /api/icon/apt/<пакет>.
        app.icon = Some(icons::apt_icon_url(&self.package));
        app.categories = cats.clone();
        app.section = classify("apt", &cats, &app.summary);
        // Языки программирования всегда относим к разделу «Разработка»,
        // даже если секция APT у них неочевидная (например, web у nodejs).
        if CURATED_LANGS.contains(&self.package.as_str()) {
            app.section = "dev".into();
        }
        app
    }
}

/// Разбор вывода `apt-cache show` (несколько пакетов и версий).
fn parse_show(raw: &str) -> HashMap<String, ShowInfo> {
    let mut map: HashMap<String, ShowInfo> = HashMap::new();
    for block in raw.split("\n\n") {
        let mut pkg: Option<String> = None;
        let mut version = None;
        let mut section = None;
        let mut homepage = None;
        // В русской локали apt-cache выводит Description-ru вместо Description,
        // поэтому собираем основной и локализованный варианты отдельно.
        let mut desc_en: Vec<String> = Vec::new();
        let mut desc_local: Vec<String> = Vec::new();
        let mut desc_slot: Option<u8> = None;

        for line in block.lines() {
            if let Some(slot) = desc_slot {
                if line.starts_with(' ') || line.starts_with('\t') {
                    let l = line.trim();
                    let target = if slot == 0 { &mut desc_en } else { &mut desc_local };
                    if l == "." {
                        target.push(String::new());
                    } else if !l.is_empty() {
                        target.push(l.to_string());
                    }
                    continue;
                }
                desc_slot = None;
            }
            if let Some((key, val)) = line.split_once(':') {
                let val = val.trim();
                if key == "Package" {
                    pkg = Some(val.to_string());
                } else if key == "Version" {
                    if version.is_none() {
                        version = Some(val.to_string());
                    }
                } else if key == "Section" {
                    section = Some(val.to_string());
                } else if key == "Homepage" {
                    homepage = Some(val.to_string());
                } else if key == "Description" {
                    desc_slot = Some(0);
                    if !val.is_empty() {
                        desc_en.push(val.to_string());
                    }
                } else if key.starts_with("Description-") && desc_local.is_empty() {
                    desc_slot = Some(1);
                    if !val.is_empty() {
                        desc_local.push(val.to_string());
                    }
                }
            }
        }

        let desc_lines = if !desc_en.is_empty() { desc_en } else { desc_local };

        if let Some(p) = pkg {
            if !map.contains_key(&p) {
                let summary = desc_lines.first().cloned().unwrap_or_default();
                let description = if desc_lines.len() > 1 {
                    desc_lines[1..].join("\n")
                } else {
                    summary.clone()
                };
                map.insert(
                    p.clone(),
                    ShowInfo {
                        package: p,
                        version,
                        section,
                        homepage,
                        summary,
                        description,
                    },
                );
            }
        }
    }
    map
}

fn cached_app(pkg: &str) -> Option<App> {
    let s = cache::get_fresh(&format!("apt:details:{}", pkg), TTL_DETAILS)?;
    let mut app: App = serde_json::from_str(&s).ok()?;
    app.installed = installed_set().contains(&app.package);
    Some(app)
}

/// Карточка APT-пакета.
pub fn details(package: &str) -> Result<App, String> {
    if let Some(app) = cached_app(package) {
        return Ok(app);
    }
    let raw = run_local("apt-cache", &["show", package])
        .ok_or_else(|| "APT: пакет не найден".to_string())?;
    let parsed = parse_show(&raw);
    let info = parsed
        .get(package)
        .ok_or_else(|| "APT: пакет не найден".to_string())?;
    let mut app = info.to_app();
    app.installed = installed_set().contains(&app.package);
    cache::put(
        &format!("apt:details:{}", package),
        &serde_json::to_string(&app).unwrap_or_default(),
    );
    Ok(app)
}

/// Несколько карточек APT-пакетов за один вызов `apt-cache show`.
pub fn details_many(packages: &[&str]) -> Vec<App> {
    let mut result: Vec<Option<App>> = Vec::with_capacity(packages.len());
    let mut missing: Vec<&str> = Vec::new();
    for p in packages {
        match cached_app(p) {
            Some(a) => result.push(Some(a)),
            None => {
                result.push(None);
                missing.push(p);
            }
        }
    }
    if !missing.is_empty() {
        let mut args: Vec<&str> = vec!["show"];
        args.extend(missing.iter().copied());
        let raw = run_local("apt-cache", &args).unwrap_or_default();
        let parsed = parse_show(&raw);
        for (i, p) in packages.iter().enumerate() {
            if result[i].is_none() {
                if let Some(info) = parsed.get(*p) {
                    let mut app = info.to_app();
                    app.installed = installed_set().contains(&app.package);
                    cache::put(
                        &format!("apt:details:{}", p),
                        &serde_json::to_string(&app).unwrap_or_default(),
                    );
                    result[i] = Some(app);
                }
            }
        }
    }
    result.into_iter().flatten().collect()
}

/// Поиск по APT (имя и описание пакета).
pub fn search(q: &str) -> Result<Vec<App>, String> {
    let q_trim = q.trim();
    if q_trim.is_empty() {
        return Ok(Vec::new());
    }
    let key = format!("apt:search:{}", q_trim.to_lowercase());
    if let Some(s) = cache::get_fresh(&key, TTL_SEARCH) {
        if let Ok(v) = serde_json::from_str::<Vec<App>>(&s) {
            return Ok(v);
        }
    }

    let raw = run_local("apt-cache", &["search", q_trim]).unwrap_or_default();
    let ql = q_trim.to_lowercase();
    // (релевантность, штраф за документацию/отладку, длина имени, имя)
    let mut names: Vec<(u8, u8, usize, String)> = Vec::new();
    for line in raw.lines() {
        let name = line.split(" - ").next().unwrap_or("").trim();
        if name.is_empty() || name.contains(' ') || name.contains('\t') {
            continue;
        }
        let nl = name.to_lowercase();
        let rank = if nl == ql {
            0
        } else if nl.starts_with(&ql) {
            1
        } else if nl.contains(&ql) {
            2
        } else {
            3
        };
        let noisy = nl.contains("-doc")
            || nl.contains("-dbg")
            || nl.contains("-dbgsym")
            || nl.contains("-locale")
            || nl.ends_with("-data")
            || nl.ends_with("-common")
            || nl.contains("-examples");
        names.push((rank, if noisy { 1 } else { 0 }, name.len(), name.to_string()));
    }
    names.sort_by(|a, b| {
        (a.0, a.1, a.2, &a.3).cmp(&(b.0, b.1, b.2, &b.3))
    });
    names.dedup_by(|a, b| a.3 == b.3);

    let selected: Vec<&str> = names
        .iter()
        .take(16)
        .map(|(_, _, _, n)| n.as_str())
        .collect();
    let apps = details_many(&selected);
    cache::put(&key, &serde_json::to_string(&apps).unwrap_or_default());
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_localized_description_and_picks_first_version() {
        let raw = "Package: git\nVersion: 1:2.43.0-1\nSection: universe/vcs\nHomepage: https://git-scm.com/\nDescription-ru: распределённая система контроля версий\n Git — это популярная система.\n .\n Второй абзац.\n\nPackage: git\nVersion: 1:2.40.0-1\nDescription: older version\n Old.\n";
        let map = parse_show(raw);
        let git = map.get("git").expect("git must be parsed");
        assert_eq!(git.version.as_deref(), Some("1:2.43.0-1"));
        assert_eq!(git.section.as_deref(), Some("universe/vcs"));
        assert_eq!(git.summary, "распределённая система контроля версий");
        assert!(git.description.contains("Второй абзац."));
        assert_eq!(git.to_app().section, "dev");
        assert_eq!(git.to_app().name, "Git");
    }

    #[test]
    fn prefers_english_description_when_both_present() {
        let raw = "Package: demo\nVersion: 1.0\nDescription: short en\n Long en.\nDescription-ru: короткое ru\n Длинное ru.\n";
        let map = parse_show(raw);
        let d = map.get("demo").unwrap();
        assert_eq!(d.summary, "short en");
        assert_eq!(d.description, "Long en.");
    }

    #[test]
    fn language_package_is_always_dev() {
        let raw = "Package: nodejs\nVersion: 18\nSection: universe/web\nDescription: evented I/O for V8 javascript\n Node.js.\n";
        let map = parse_show(raw);
        let app = map.get("nodejs").unwrap().to_app();
        assert_eq!(app.section, "dev");
        assert_eq!(app.name, "Node.js");
    }
}
