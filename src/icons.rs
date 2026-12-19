//! Логотипы для APT-пакетов (включая языки программирования).
//!
//! Источник — открытый API иконок Iconify (Simple Icons, SVG Logos, Devicon и др.).
//! Иконки запрашиваются пакетно по префиксам и кэшируются в памяти и на диске
//! (`~/.cache/unistore/icons`), а для неизвестных пакетов ищутся по названию.

use crate::sources::apt;
use crate::util::percent_encode;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const HOSTS: &[&str] = &[
    "https://api.simplesvg.com",
    "https://api.unisvg.com",
    "https://api.iconify.design",
];

/// Цвет монохромных иконок (Simple Icons и подобных, где используется currentColor).
const MONO_COLOR: &str = "#3584e4";

const MISS_TTL: Duration = Duration::from_secs(24 * 3600);
const FAIL_COOLDOWN: Duration = Duration::from_secs(20);

/// Точно подобранные логотипы для ключевых пакетов APT.
const CURATED_EXACT: &[(&str, &str)] = &[
    // Языки программирования
    ("python3", "logos:python"),
    ("nodejs", "logos:nodejs-icon"),
    ("rustc", "logos:rust"),
    ("cargo", "logos:rust"),
    ("golang-go", "logos:go"),
    ("default-jdk", "logos:java"),
    ("gcc", "devicon:gcc"),
    ("g++", "devicon:cplusplus"),
    ("clang", "simple-icons:llvm"),
    ("php-cli", "logos:php"),
    ("ruby", "logos:ruby"),
    ("lua5.4", "logos:lua"),
    ("ghc", "logos:haskell"),
    ("elixir", "logos:elixir"),
    ("erlang", "logos:erlang"),
    ("nim", "logos:nim-lang"),
    ("perl", "logos:perl"),
    ("r-base-core", "logos:r-lang"),
    ("dotnet-sdk-8.0", "logos:dotnet"),
    ("typescript", "logos:typescript-icon"),
    ("kotlin", "logos:kotlin-icon"),
    ("scala", "logos:scala"),
    ("dart", "logos:dart"),
    ("zig", "logos:zig"),
    ("ocaml", "logos:ocaml"),
    ("racket", "devicon:racket"),
    ("swi-prolog", "devicon:prolog"),
    ("guile-3.0", "logos:gnu"),
    ("tcl", "material-icon-theme:tcl"),
    ("nasm", "logos:nasm"),
    // Инструменты разработчика
    ("build-essential", "logos:gnu"),
    ("git", "logos:git-icon"),
    ("cmake", "devicon:cmake"),
    ("ninja-build", "mdi:hammer-wrench"),
    ("pkg-config", "mdi:wrench"),
    ("gdb", "file-icons:gdb"),
    ("make", "vscode-icons:file-type-makefile"),
    ("docker.io", "logos:docker-icon"),
    ("sqlite3", "logos:sqlite"),
    ("redis-server", "logos:redis"),
    ("nginx", "logos:nginx"),
    ("neovim", "logos:neovim"),
    ("tmux", "devicon:tmux"),
    ("htop", "simple-icons:htop"),
    ("jq", "mdi:code-json"),
    ("ripgrep", "mdi:file-search-outline"),
    ("fd-find", "mdi:folder-search-outline"),
    ("fzf", "mdi:filter-variant"),
    ("curl", "logos:curl"),
    ("wget", "file-icons:wget"),
    ("openssh-client", "devicon:ssh"),
    // Библиотеки и заголовочные файлы
    ("libssl-dev", "simple-icons:openssl"),
    ("zlib1g-dev", "mdi:folder-zip-outline"),
    ("libcurl4-openssl-dev", "logos:curl"),
    ("libsqlite3-dev", "logos:sqlite"),
    ("libboost-all-dev", "simple-icons:boost"),
    ("libgtk-4-dev", "simple-icons:gtk"),
    ("qt6-base-dev", "logos:qt"),
    ("libsdl2-dev", "devicon:sdl"),
    ("libglfw3-dev", "mdi:window-maximize"),
    ("libopenblas-dev", "mdi:matrix"),
    ("libffi-dev", "mdi:puzzle-outline"),
    ("libxml2-dev", "devicon:xml"),
    ("libpq-dev", "logos:postgresql"),
    ("libyaml-dev", "logos:yaml"),
    ("libpcre2-dev", "mdi:regex"),
    ("libreadline-dev", "logos:gnu"),
    ("libncurses-dev", "mdi:console"),
    ("libpng-dev", "vscode-icons:file-type-image"),
    ("libjpeg-dev", "simple-icons:jpeg"),
    ("libwebp-dev", "vscode-icons:file-type-image"),
    ("libavcodec-dev", "logos:ffmpeg-icon"),
    ("libusb-1.0-0-dev", "mdi:usb"),
    ("libgit2-dev", "logos:git-icon"),
    ("libevent-dev", "mdi:flash"),
    ("libuv1-dev", "simple-icons:libuv"),
    ("libzmq3-dev", "devicon:zeromq"),
    ("libprotobuf-dev", "vscode-icons:file-type-protobuf"),
    ("libeigen3-dev", "mdi:matrix"),
];

/// Правила для семейств пакетов (версии, варианты имён и т. п.).
fn curated_icon(package: &str) -> Option<&'static str> {
    if let Some((_, icon)) = CURATED_EXACT.iter().find(|(pkg, _)| *pkg == package) {
        return Some(icon);
    }
    let p = package;
    let has_prefix = |prefix: &str| p.starts_with(prefix);

    // --- Языки программирования ---
    if p.starts_with("python") || p.starts_with("idle-python") || p == "ipython3" {
        if p.contains("pip") && !p.contains("pipenv") {
            return Some("logos:pypi");
        }
        return Some("logos:python");
    }
    if p == "typescript" || p == "node-typescript" || p == "ts-node" || p.starts_with("node-typescript") {
        return Some("logos:typescript-icon");
    }
    if p == "npm" || has_prefix("npm-") {
        return Some("logos:npm-icon");
    }
    if p == "yarnpkg" || p == "yarn" || has_prefix("yarn-") {
        return Some("logos:yarn");
    }
    if p == "nodejs" || has_prefix("nodejs-") || has_prefix("node-") || has_prefix("libnode") {
        return Some("logos:nodejs-icon");
    }
    if p == "rustc" || has_prefix("rustc-") || has_prefix("cargo") || has_prefix("librust-") || p == "rust-all" {
        return Some("logos:rust");
    }
    if p == "golang" || has_prefix("golang") {
        return Some("logos:go");
    }
    if p == "gcc" || has_prefix("gcc-") || has_prefix("libgcc") || p == "cpp" || has_prefix("cpp-") {
        return Some("devicon:gcc");
    }
    if p == "g++" || has_prefix("g++-") {
        return Some("devicon:cplusplus");
    }
    if has_prefix("clang") || has_prefix("llvm") || has_prefix("libclang") || has_prefix("libllvm") {
        return Some("simple-icons:llvm");
    }
    if p.starts_with("openjdk") || p.starts_with("default-jdk") || p.starts_with("default-jre")
        || p.starts_with("java") || p.starts_with("libopenjdk") || p.starts_with("icedtea")
    {
        return Some("logos:java");
    }
    if p.starts_with("php") {
        return Some("logos:php");
    }
    if p.starts_with("ruby") {
        return Some("logos:ruby");
    }
    if p.starts_with("lua") {
        return Some("logos:lua");
    }
    if p.starts_with("ghc") || p.starts_with("haskell") {
        return Some("logos:haskell");
    }
    if p.starts_with("elixir") {
        return Some("logos:elixir");
    }
    if p.starts_with("erlang") {
        return Some("logos:erlang");
    }
    if p == "nim" || p == "nimble" || p.starts_with("nim-") {
        return Some("logos:nim-lang");
    }
    if p.starts_with("perl") {
        return Some("logos:perl");
    }
    if p.starts_with("r-base") || p.starts_with("r-cran-") || p == "r-recommended" {
        return Some("logos:r-lang");
    }
    if p.starts_with("dotnet") {
        return Some("logos:dotnet");
    }
    if p.starts_with("kotlin") {
        return Some("logos:kotlin-icon");
    }
    if p.starts_with("scala") {
        return Some("logos:scala");
    }
    if p.starts_with("dart") {
        return Some("logos:dart");
    }
    if p.starts_with("zig") {
        return Some("logos:zig");
    }
    if p.starts_with("ocaml") {
        return Some("logos:ocaml");
    }
    if p.starts_with("racket") {
        return Some("devicon:racket");
    }
    if p.starts_with("swi-prolog") || p.starts_with("prolog") {
        return Some("devicon:prolog");
    }
    if p.starts_with("guile") {
        return Some("logos:gnu");
    }
    if p.starts_with("nasm") {
        return Some("logos:nasm");
    }
    if p.starts_with("tcl") {
        return Some("material-icon-theme:tcl");
    }

    // --- Инструменты разработчика ---
    if p.starts_with("github") {
        return Some("logos:github-icon");
    }
    if p.starts_with("git") {
        return Some("logos:git-icon");
    }
    if p.starts_with("docker") || p.starts_with("containerd") {
        return Some("logos:docker-icon");
    }
    if p.starts_with("nginx") {
        return Some("logos:nginx");
    }
    if p.starts_with("redis") {
        return Some("logos:redis");
    }
    if p.starts_with("sqlite") {
        return Some("logos:sqlite");
    }
    if p.starts_with("neovim") || p == "nvim" {
        return Some("logos:neovim");
    }
    if p == "vim" || p.starts_with("vim-") {
        return Some("logos:vim");
    }
    if p == "emacs" || p.starts_with("emacs") {
        return Some("logos:emacs");
    }
    if p == "bash" || p.starts_with("bash-") || p == "bash-completion" {
        return Some("logos:bash-icon");
    }
    if p == "zsh" || p.starts_with("zsh-") {
        return Some("logos:zsh");
    }
    if p == "fish" || p == "fish-shell" {
        return Some("simple-icons:fishshell");
    }
    if p.starts_with("curl") {
        return Some("logos:curl");
    }
    if p.starts_with("wget") {
        return Some("file-icons:wget");
    }
    if p.starts_with("cmake") {
        return Some("devicon:cmake");
    }
    if p.starts_with("gdb") {
        return Some("file-icons:gdb");
    }
    if p == "make" || p.starts_with("make-") || p == "make-guile" {
        return Some("vscode-icons:file-type-makefile");
    }
    if p.starts_with("ninja") {
        return Some("mdi:hammer-wrench");
    }
    if p.starts_with("pkg-config") || p.starts_with("pkgconf") {
        return Some("mdi:wrench");
    }
    if p.starts_with("tmux") {
        return Some("devicon:tmux");
    }
    if p.starts_with("htop") {
        return Some("simple-icons:htop");
    }
    if p.starts_with("jq") || p.starts_with("libjq") {
        return Some("mdi:code-json");
    }
    if p.starts_with("ripgrep") {
        return Some("mdi:file-search-outline");
    }
    if p.starts_with("fd-find") {
        return Some("mdi:folder-search-outline");
    }
    if p.starts_with("fzf") {
        return Some("mdi:filter-variant");
    }
    if p.starts_with("openssh") || p == "ssh" || p.starts_with("ssh-") {
        return Some("devicon:ssh");
    }

    // --- Библиотеки ---
    if p.starts_with("openssl") || p.starts_with("libssl") {
        return Some("simple-icons:openssl");
    }
    if p.starts_with("zlib") || p == "libz-dev" {
        return Some("mdi:folder-zip-outline");
    }
    if p.starts_with("libboost") || p == "boost" || p.starts_with("boost-") {
        return Some("simple-icons:boost");
    }
    if p.starts_with("libgtk") || p.starts_with("gtk") {
        return Some("simple-icons:gtk");
    }
    if p.starts_with("qt") || p.starts_with("libqt") {
        return Some("logos:qt");
    }
    if p.starts_with("libsdl") || p.starts_with("sdl") {
        return Some("devicon:sdl");
    }
    if p.starts_with("libglfw") || p.starts_with("glfw") {
        return Some("mdi:window-maximize");
    }
    if p.starts_with("libopenblas") || p.starts_with("openblas") || p.starts_with("libeigen") {
        return Some("mdi:matrix");
    }
    if p.starts_with("libffi") || p == "ffi" {
        return Some("mdi:puzzle-outline");
    }
    if p.starts_with("libxml") || p.starts_with("xml") {
        return Some("devicon:xml");
    }
    if p.starts_with("libpq") || p.starts_with("postgresql") {
        return Some("logos:postgresql");
    }
    if p.starts_with("libyaml") || p.starts_with("yaml") {
        return Some("logos:yaml");
    }
    if p.starts_with("libpcre") || p.starts_with("pcre") {
        return Some("mdi:regex");
    }
    if p.starts_with("libreadline") {
        return Some("logos:gnu");
    }
    if p.starts_with("libncurses") || p.starts_with("ncurses") {
        return Some("mdi:console");
    }
    if p.starts_with("libpng") || p.starts_with("png") {
        return Some("vscode-icons:file-type-image");
    }
    if p.starts_with("libjpeg") || p.starts_with("jpeg") {
        return Some("simple-icons:jpeg");
    }
    if p.starts_with("libwebp") || p.starts_with("webp") {
        return Some("vscode-icons:file-type-image");
    }
    if p.starts_with("libavcodec") || p.starts_with("libavformat") || p.starts_with("ffmpeg") {
        return Some("logos:ffmpeg-icon");
    }
    if p.starts_with("libusb") || p.starts_with("usb") {
        return Some("mdi:usb");
    }
    if p.starts_with("libgit2") {
        return Some("logos:git-icon");
    }
    if p.starts_with("libuv") {
        return Some("simple-icons:libuv");
    }
    if p.starts_with("libzmq") || p.starts_with("zeromq") {
        return Some("devicon:zeromq");
    }
    if p.starts_with("libprotobuf") || p.starts_with("protobuf") {
        return Some("vscode-icons:file-type-protobuf");
    }
    if p.starts_with("libevent") {
        return Some("mdi:flash");
    }
    None
}

/// URL эндпоинта с логотипом APT-пакета.
pub fn apt_icon_url(package: &str) -> String {
    format!("/api/icon/apt/{}", percent_encode(package))
}

// ---------- Кэш на диске ----------

fn cache_root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let base = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
        Some(base.join("unistore").join("icons"))
    })
    .as_deref()
}

fn safe_component(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn read_nonempty(path: &Path) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn write_cached(path: &Path, data: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, data).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

// ---------- Рендер SVG из Iconify JSON ----------

fn render_svg(meta: &Value, icon: &Value) -> Option<String> {
    let body = icon.get("body")?.as_str()?;
    let lower = body.to_ascii_lowercase();
    if lower.contains("<script") || lower.contains("javascript:") || lower.contains("<foreignobject") {
        return None;
    }
    let root_w = meta.get("width").and_then(|v| v.as_u64()).unwrap_or(24);
    let root_h = meta.get("height").and_then(|v| v.as_u64()).unwrap_or(root_w);
    let w = icon.get("width").and_then(|v| v.as_u64()).unwrap_or(root_w).max(1);
    let h = icon.get("height").and_then(|v| v.as_u64()).unwrap_or(root_h).max(1);

    let h_flip = icon.get("hFlip").and_then(|v| v.as_bool()).unwrap_or(false);
    let v_flip = icon.get("vFlip").and_then(|v| v.as_bool()).unwrap_or(false);
    let rotate = icon.get("rotate").and_then(|v| v.as_i64()).unwrap_or(0);

    let mut inner = body.replace("currentColor", MONO_COLOR);
    if h_flip || v_flip || rotate != 0 {
        let sx = if h_flip { -1 } else { 1 };
        let sy = if v_flip { -1 } else { 1 };
        inner = format!(
            "<g transform=\"translate({cx} {cy}) rotate({rot}) scale({sx} {sy}) translate({nx} {ny})\">{inner}</g>",
            cx = w as f64 / 2.0,
            cy = h as f64 / 2.0,
            rot = rotate,
            sx = sx,
            sy = sy,
            nx = -(w as f64) / 2.0,
            ny = -(h as f64) / 2.0,
        );
    }
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">{inner}</svg>"
    ))
}

// ---------- Сеть ----------

fn fetch_json(url: &str) -> Result<Value, String> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "20",
            "--connect-timeout",
            "8",
            "-A",
            "UniStore/0.1 (+linux)",
            url,
        ])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(if err.trim().is_empty() {
            "сеть недоступна".into()
        } else {
            err.trim().to_string()
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("ответ API: {e}"))
}

fn with_hosts<F>(mut make_url: F) -> Result<Value, String>
where
    F: FnMut(&str) -> String,
{
    static NEXT_HOST: AtomicUsize = AtomicUsize::new(0);
    let start = NEXT_HOST.fetch_add(1, Ordering::Relaxed);
    let mut last_err = "нет доступных хостов".to_string();
    for i in 0..HOSTS.len() {
        let host = HOSTS[(start + i) % HOSTS.len()];
        let url = make_url(host);
        match fetch_json(&url) {
            Ok(v) if v.get("icons").is_some() => return Ok(v),
            Ok(_) => last_err = "неожиданный ответ API".into(),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// Применяет переопределения из алиаса Iconify к базовой иконке.
fn apply_icon_override(icon: &mut Value, alias: &Value) {
    for key in ["hFlip", "vFlip"] {
        if alias.get(key).and_then(|v| v.as_bool()).unwrap_or(false) {
            let cur = icon.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
            icon[key] = Value::Bool(!cur);
        }
    }
    for key in ["rotate", "width", "height", "left", "top"] {
        if let Some(v) = alias.get(key) {
            icon[key] = v.clone();
        }
    }
}

/// Достаёт иконку из ответа Iconify, разыменовывая алиасы (`aliases`).
fn resolve_icon_entry(icons: &serde_json::Map<String, Value>, aliases: &serde_json::Map<String, Value>, name: &str) -> Option<Value> {
    let mut cur = name.to_string();
    let mut overrides: Vec<&Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    loop {
        if !seen.insert(cur.clone()) {
            return None;
        }
        if let Some(icon) = icons.get(&cur) {
            let mut merged = icon.clone();
            for alias in overrides.iter().rev() {
                apply_icon_override(&mut merged, alias);
            }
            return Some(merged);
        }
        let alias = aliases.get(&cur)?;
        overrides.push(alias);
        cur = alias.get("parent")?.as_str()?.to_string();
    }
}

/// Загружает пакет иконок одного префикса Iconify.
fn fetch_batch(prefix: &str, names: &[&str]) -> Result<HashMap<String, String>, String> {
    if names.is_empty() {
        return Ok(HashMap::new());
    }
    let list = names.join(",");
    let v = with_hosts(|host| format!("{host}/{prefix}.json?icons={list}"))?;
    let empty = serde_json::Map::new();
    let icons = v
        .get("icons")
        .and_then(|x| x.as_object())
        .unwrap_or(&empty);
    let aliases = v
        .get("aliases")
        .and_then(|x| x.as_object())
        .unwrap_or(&empty);
    let mut out = HashMap::new();
    for name in names {
        if let Some(icon) = resolve_icon_entry(icons, aliases, name) {
            if let Some(svg) = render_svg(&v, &icon) {
                out.insert((*name).to_string(), svg);
            }
        }
    }
    Ok(out)
}

// ---------- Динамический поиск для остальных пакетов ----------

const ALLOWED_PREFIXES: &[(&str, u8)] = &[
    ("logos", 100),
    ("devicon", 90),
    ("simple-icons", 80),
    ("file-icons", 60),
    ("vscode-icons", 55),
    ("material-icon-theme", 50),
    ("skill-icons", 45),
    ("catppuccin", 40),
    ("thesvg-color", 35),
    ("thesvg", 30),
    ("devicon-plain", 25),
    ("selfhst", 20),
];

fn norm_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Нормализует имя иконки: убирает служебные префиксы/суффиксы и регистр.
fn clean_icon_slug(name: &str) -> String {
    let mut n = name.to_ascii_lowercase();
    for p in ["file-type-", "folder-type-", "file-"] {
        if let Some(rest) = n.strip_prefix(p) {
            n = rest.to_string();
            break;
        }
    }
    for suf in [
        "-original", "-plain", "-wordmark", "-icon", "-logo", "-line", "-light", "-dark",
        "-colored", "-color", "-alt", "-round", "-sharp", "-outline", "-filled", "-file", "-type",
    ] {
        if let Some(rest) = n.strip_suffix(suf) {
            n = rest.to_string();
        }
    }
    norm_alnum(&n)
}

fn suffix_tokens() -> &'static [&'static str] {
    &[
        "dev", "doc", "docs", "common", "data", "tools", "utils", "cli", "server", "client",
        "core", "runtime", "bin", "all", "full", "nox", "dbg", "dbgsym", "locale", "l10n",
        "examples", "example", "tests", "test", "extra", "plugins", "plugin", "modules", "module",
        "config", "headers", "header", "static", "shared", "build", "source", "sources", "git",
        "vcs", "minimal", "tiny", "esr", "stable", "latest",
    ]
}

fn trim_version_token(tok: &str) -> String {
    if tok.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return String::new();
    }
    let trimmed = tok.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if trimmed.len() >= 2 {
        trimmed.to_string()
    } else {
        tok.to_string()
    }
}

fn strip_lib(tok: &str) -> String {
    if let Some(rest) = tok.strip_prefix("lib") {
        if rest.len() >= 2 {
            return rest.to_string();
        }
    }
    tok.to_string()
}

/// Варианты поисковых запросов для имени APT-пакета.
fn search_queries(package: &str) -> Vec<String> {
    let pkg = package.to_ascii_lowercase();
    let mut tokens: Vec<String> = Vec::new();
    for raw in pkg.split(|c| c == '-' || c == '_') {
        if raw.is_empty() {
            continue;
        }
        let t = trim_version_token(raw);
        if !t.is_empty() && !tokens.contains(&t) {
            tokens.push(t);
        }
    }
    let suffixes = suffix_tokens();
    let mut core: Vec<String> = tokens
        .iter()
        .filter(|t| !suffixes.contains(&t.as_str()))
        .cloned()
        .collect();
    if core.is_empty() {
        core = tokens;
    }
    let stripped: Vec<String> = core.iter().map(|t| strip_lib(t)).collect();

    let mut out: Vec<String> = Vec::new();
    let mut push = |q: String| {
        let q = q.trim().to_string();
        if !q.is_empty() && !out.contains(&q) {
            out.push(q);
        }
    };
    push(core.join(" "));
    if core.len() > 1 {
        push(stripped[0].clone());
    }
    if stripped != core {
        push(stripped.join(" "));
    }
    out.truncate(3);
    out
}

fn prefix_rank(prefix: &str) -> Option<u8> {
    ALLOWED_PREFIXES
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, r)| *r)
}

/// Выбирает наиболее подходящую иконку из результатов поиска Iconify.
fn pick_search_icon(icons: &[String], query: &str) -> Option<String> {
    let q = norm_alnum(query);
    if q.is_empty() {
        return None;
    }
    let mut best: Option<(u8, usize, String)> = None;
    for full in icons {
        let (prefix, name) = full.split_once(':')?;
        let rank = match prefix_rank(prefix) {
            Some(r) => r,
            None => continue,
        };
        if clean_icon_slug(name) != q {
            continue;
        }
        let score = (rank, usize::MAX - name.len());
        if best.as_ref().map(|(r, l, _)| score > (*r, *l)).unwrap_or(true) {
            best = Some((score.0, score.1, full.clone()));
        }
    }
    best.map(|(_, _, full)| full)
}

fn search_iconify(query: &str) -> Result<Vec<String>, String> {
    let prefixes = ALLOWED_PREFIXES
        .iter()
        .map(|(p, _)| *p)
        .collect::<Vec<_>>()
        .join(",");
    let q = percent_encode(query);
    let v = with_hosts(|host| {
        format!(
            "{host}/search?query={q}&limit=32&prefixes={}",
            percent_encode(&prefixes)
        )
    })?;
    Ok(v.get("icons")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default())
}

// ---------- Хранилище и выдача ----------

#[derive(Default)]
struct Store {
    /// Иконки по полному имени `prefix:name` (Some — SVG, None — не найдено).
    icons: HashMap<String, Option<String>>,
    loaded_prefixes: HashSet<String>,
    prefix_failed: HashMap<String, Instant>,
    /// Результаты для конкретных APT-пакетов (динамический поиск и кэш).
    apt: HashMap<String, Option<String>>,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();

fn store() -> &'static Mutex<Store> {
    STORE.get_or_init(|| Mutex::new(Store::default()))
}

fn icon_disk_path(prefix: &str, name: &str) -> Option<PathBuf> {
    Some(
        cache_root()?
            .join("icons")
            .join(format!("{}__{}.svg", safe_component(prefix), safe_component(name))),
    )
}

fn apt_disk_svg(package: &str) -> Option<PathBuf> {
    Some(cache_root()?.join("apt").join(format!("{}.svg", safe_component(package))))
}

fn apt_disk_miss(package: &str) -> Option<PathBuf> {
    Some(cache_root()?.join("apt").join(format!("{}.miss", safe_component(package))))
}

/// Имена иконок, заранее известные для префикса (из подборок APT).
fn curated_names_for_prefix(prefix: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let all = apt::CURATED_LANGS
        .iter()
        .chain(apt::CURATED_DEV.iter())
        .chain(apt::CURATED_LIBS.iter());
    for pkg in all {
        if let Some(full) = curated_icon(pkg) {
            if let Some((pre, name)) = full.split_once(':') {
                if pre == prefix && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

fn ensure_icon_loaded(st: &mut Store, full: &str) -> Option<String> {
    let (prefix, name) = full.split_once(':')?;
    let key = full.to_string();
    if let Some(cached) = st.icons.get(&key) {
        return cached.clone();
    }
    if let Some(path) = icon_disk_path(prefix, name) {
        if let Some(svg) = read_nonempty(&path) {
            st.icons.insert(key, Some(svg.clone()));
            return Some(svg);
        }
    }
    if let Some(at) = st.prefix_failed.get(prefix) {
        if at.elapsed() < FAIL_COOLDOWN {
            return None;
        }
    }

    if !st.loaded_prefixes.contains(prefix) {
        let mut names = curated_names_for_prefix(prefix);
        if !names.contains(&name) {
            names.push(name);
        }
        match fetch_batch(prefix, &names) {
            Ok(map) => {
                for n in &names {
                    let full_name = format!("{}:{}", prefix, n);
                    let svg = map.get(*n).cloned();
                    if let Some(ref s) = svg {
                        if let Some(path) = icon_disk_path(prefix, n) {
                            write_cached(&path, s);
                        }
                    }
                    st.icons.insert(full_name, svg);
                }
                st.loaded_prefixes.insert(prefix.to_string());
                st.prefix_failed.remove(prefix);
                return st.icons.get(&key).cloned().flatten();
            }
            Err(_) => {
                st.prefix_failed.insert(prefix.to_string(), Instant::now());
                return None;
            }
        }
    }

    // Префикс уже загружен — догружаем одну недостающую иконку.
    match fetch_batch(prefix, &[name]) {
        Ok(map) => {
            let svg = map.get(name).cloned();
            if let Some(ref s) = svg {
                if let Some(path) = icon_disk_path(prefix, name) {
                    write_cached(&path, s);
                }
            }
            st.icons.insert(key, svg.clone());
            svg
        }
        Err(_) => {
            st.prefix_failed.insert(prefix.to_string(), Instant::now());
            None
        }
    }
}

enum DynamicResult {
    Found(String),
    NotFound,
    Unavailable,
}

fn resolve_dynamic(st: &mut Store, package: &str) -> DynamicResult {
    let queries = search_queries(package);
    let mut had_network_error = false;
    for query in queries {
        match search_iconify(&query) {
            Ok(icons) => {
                if let Some(icon) = pick_search_icon(&icons, &query) {
                    if let Some(svg) = ensure_icon_loaded(st, &icon) {
                        return DynamicResult::Found(svg);
                    }
                }
            }
            Err(_) => had_network_error = true,
        }
    }
    if had_network_error {
        DynamicResult::Unavailable
    } else {
        DynamicResult::NotFound
    }
}

/// Возвращает SVG-логотип APT-пакета (или None, если логотип не найден).
pub fn get_icon(package: &str) -> Option<String> {
    let mut st = store().lock().ok()?;

    if let Some(icon) = curated_icon(package) {
        return ensure_icon_loaded(&mut st, icon);
    }

    if let Some(cached) = st.apt.get(package) {
        return cached.clone();
    }

    if let Some(path) = apt_disk_svg(package) {
        if let Some(svg) = read_nonempty(&path) {
            st.apt.insert(package.to_string(), Some(svg.clone()));
            return Some(svg);
        }
    }
    if let Some(path) = apt_disk_miss(package) {
        if let Ok(meta) = fs::metadata(&path) {
            let fresh = meta
                .modified()
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .map(|age| age < MISS_TTL)
                .unwrap_or(false);
            if fresh {
                st.apt.insert(package.to_string(), None);
                return None;
            }
        }
    }

    match resolve_dynamic(&mut st, package) {
        DynamicResult::Found(svg) => {
            if let Some(path) = apt_disk_svg(package) {
                write_cached(&path, &svg);
            }
            st.apt.insert(package.to_string(), Some(svg.clone()));
            Some(svg)
        }
        DynamicResult::NotFound => {
            if let Some(path) = apt_disk_miss(package) {
                write_cached(&path, "");
            }
            st.apt.insert(package.to_string(), None);
            None
        }
        DynamicResult::Unavailable => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_curated_packages_have_icons() {
        for pkg in apt::CURATED_LANGS
            .iter()
            .chain(apt::CURATED_DEV.iter())
            .chain(apt::CURATED_LIBS.iter())
        {
            let icon = curated_icon(pkg).unwrap_or_else(|| panic!("нет иконки для {}", pkg));
            let (prefix, name) = icon.split_once(':').expect("формат prefix:name");
            assert!(!prefix.is_empty() && !name.is_empty());
            // Все используемые префиксы должны быть либо в динамическом поиске,
            // либо из проверенных наборов (mdi — только в ручной подборке).
            assert!(
                prefix_rank(prefix).is_some() || matches!(prefix, "mdi"),
                "неизвестный префикс {}",
                prefix
            );
        }
    }

    #[test]
    fn versioned_and_family_packages_resolve() {
        assert_eq!(curated_icon("python3.12"), Some("logos:python"));
        assert_eq!(curated_icon("python3-pip"), Some("logos:pypi"));
        assert_eq!(curated_icon("golang-1.22"), Some("logos:go"));
        assert_eq!(curated_icon("openjdk-17-jdk"), Some("logos:java"));
        assert_eq!(curated_icon("lua5.4"), Some("logos:lua"));
        assert_eq!(curated_icon("gcc-13"), Some("devicon:gcc"));
    }

    #[test]
    fn search_queries_are_sensible() {
        assert_eq!(search_queries("firefox-esr")[0], "firefox");
        assert_eq!(search_queries("libevent-dev")[0], "libevent");
        assert!(search_queries("libevent-dev").contains(&"event".to_string()));
        assert_eq!(search_queries("libreoffice-writer")[0], "libreoffice writer");
        assert_eq!(search_queries("x11-utils")[0], "x11");
    }

    #[test]
    fn picks_icon_by_clean_slug() {
        let icons = vec![
            "mdi:firefox".to_string(),
            "simple-icons:firefoxbrowser".to_string(),
            "logos:firefox".to_string(),
            "devicon:firefox".to_string(),
        ];
        assert_eq!(pick_search_icon(&icons, "firefox").as_deref(), Some("logos:firefox"));
        let icons = vec!["logos:git-icon".to_string(), "simple-icons:git".to_string()];
        assert_eq!(pick_search_icon(&icons, "git").as_deref(), Some("logos:git-icon"));
        assert_eq!(pick_search_icon(&["mdi:ninja".to_string()], "ninja"), None);
    }

    #[test]
    fn renders_svg_and_replaces_current_color() {
        let meta = serde_json::json!({"width": 24, "height": 24, "icons": {}});
        let icon = serde_json::json!({"body": "<path fill=\"currentColor\" d=\"M0 0h24v24z\"/>"});
        let svg = render_svg(&meta, &icon).unwrap();
        assert!(svg.contains("viewBox=\"0 0 24 24\""));
        assert!(svg.contains(MONO_COLOR));
        assert!(!svg.contains("currentColor"));

        let bad = serde_json::json!({"body": "<script>alert(1)</script>"});
        assert!(render_svg(&meta, &bad).is_none());
    }

    #[test]
    fn resolves_iconify_aliases() {
        let icons = serde_json::json!({
            "file-type-gnu": {"body": "<path fill=\"#123456\" d=\"M0 0h24v24z\"/>"}
        });
        let aliases = serde_json::json!({
            "file-type-makefile": {"parent": "file-type-gnu"}
        });
        let entry = resolve_icon_entry(
            icons.as_object().unwrap(),
            aliases.as_object().unwrap(),
            "file-type-makefile",
        )
        .expect("алиас должен разрешиться в базовую иконку");
        assert!(entry["body"].as_str().unwrap().contains("#123456"));
    }

    #[test]
    fn icon_url_is_encoded() {
        assert_eq!(apt_icon_url("g++"), "/api/icon/apt/g%2B%2B");
        assert_eq!(apt_icon_url("python3"), "/api/icon/apt/python3");
    }
}
