mod cache;
mod icons;
mod jobs;
mod model;
mod sources;
mod util;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::thread;
use tiny_http::{Header, Request, Response, Server, StatusCode};

const INDEX_HTML: &str = include_str!("../static/index.html");
const APP_JS: &str = include_str!("../static/app.js");
const STYLE_CSS: &str = include_str!("../static/style.css");
const ICON_SVG: &str = include_str!("../assets/unistore.svg");

fn parse_query(q: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(util::percent_decode(k), util::percent_decode(v));
    }
    map
}

fn respond(req: Request, code: u16, ctype: &str, body: String) {
    let content_type = Header::from_bytes(&b"Content-Type"[..], ctype.as_bytes()).unwrap();
    let no_store = Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap();
    let resp = Response::from_string(body)
        .with_status_code(StatusCode(code))
        .with_header(content_type)
        .with_header(no_store);
    let _ = req.respond(resp);
}

fn respond_json(req: Request, (code, value): (u16, Value)) {
    respond(req, code, "application/json; charset=utf-8", value.to_string());
}

/// Отдаёт SVG-логотип с длительным кэшированием в браузере.
fn respond_svg(req: Request, svg: String) {
    let mut resp = Response::from_string(svg).with_status_code(StatusCode(200));
    for (name, value) in [
        ("Content-Type", "image/svg+xml; charset=utf-8"),
        ("Cache-Control", "public, max-age=604800"),
        ("X-Content-Type-Options", "nosniff"),
        ("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'"),
    ] {
        if let Ok(h) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            resp.add_header(h);
        }
    }
    let _ = req.respond(resp);
}

fn api_health() -> Value {
    let snap_v = util::run_local("snap", &["version"])
        .map(|s| s.lines().next().unwrap_or("").trim().to_string());
    let fp_v = util::run_local("flatpak", &["--version"]).map(|s| s.trim().to_string());
    let apt_v = util::run_local("apt-get", &["--version"])
        .map(|s| s.lines().next().unwrap_or("").trim().to_string());
    let remotes = util::run_local("flatpak", &["remotes", "--columns=name"]).unwrap_or_default();
    let has_flathub = remotes.lines().any(|l| l.trim() == "flathub");
    json!({
        "snap": {"available": snap_v.is_some(), "version": snap_v},
        "flatpak": {"available": fp_v.is_some(), "version": fp_v, "flathub": has_flathub},
        "apt": {"available": apt_v.is_some(), "version": apt_v},
    })
}

fn api_install(body: &str, remove: bool) -> (u16, Value) {
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"error": "некорректный JSON"})),
    };
    let source = v.get("source").and_then(|x| x.as_str()).unwrap_or("");
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
    if !sources::valid_package(source, id) {
        return (400, json!({"error": "некорректный источник или имя пакета"}));
    }

    let verb = if remove { "Удаление" } else { "Установка" };
    let label = format!("{} {} ({})", verb, id, source);
    let s = |x: &str| x.to_string();

    let job_id = match (source, remove) {
        ("flatpak", false) => jobs::start(
            label.clone(),
            source,
            "flatpak",
            vec![s("install"), s("-y"), s("--noninteractive"), s("flathub"), s(id)],
        ),
        ("flatpak", true) => jobs::start(
            label.clone(),
            source,
            "flatpak",
            vec![s("uninstall"), s("-y"), s("--noninteractive"), s(id)],
        ),
        ("snap", false) => jobs::start(
            label.clone(),
            source,
            "pkexec",
            vec![s("snap"), s("install"), s(id)],
        ),
        ("snap", true) => jobs::start(
            label.clone(),
            source,
            "pkexec",
            vec![s("snap"), s("remove"), s(id)],
        ),
        ("apt", false) => jobs::start(
            label.clone(),
            source,
            "pkexec",
            vec![
                s("env"),
                s("DEBIAN_FRONTEND=noninteractive"),
                s("apt-get"),
                s("install"),
                s("-y"),
                s(id),
            ],
        ),
        ("apt", true) => jobs::start(
            label.clone(),
            source,
            "pkexec",
            vec![
                s("env"),
                s("DEBIAN_FRONTEND=noninteractive"),
                s("apt-get"),
                s("remove"),
                s("-y"),
                s(id),
            ],
        ),
        _ => return (400, json!({"error": "неизвестный источник"})),
    };

    (200, json!({"job": job_id, "label": label}))
}

fn handle(mut req: Request) {
    let method = format!("{}", req.method());
    let raw_url = req.url().to_string();
    let (path, query) = match raw_url.split_once('?') {
        Some((p, q)) => (p.to_string(), parse_query(q)),
        None => (raw_url.clone(), HashMap::new()),
    };

    if method == "POST" {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        match path.as_str() {
            "/api/install" => respond_json(req, api_install(&body, false)),
            "/api/remove" => respond_json(req, api_install(&body, true)),
            _ => respond_json(req, (404, json!({"error": "не найдено"}))),
        }
        return;
    }

    if method != "GET" && method != "HEAD" {
        respond_json(req, (405, json!({"error": "метод не поддерживается"})));
        return;
    }

    match path.as_str() {
        "/" | "/index.html" => respond(req, 200, "text/html; charset=utf-8", INDEX_HTML.to_string()),
        "/static/app.js" => respond(
            req,
            200,
            "application/javascript; charset=utf-8",
            APP_JS.to_string(),
        ),
        "/static/style.css" => respond(req, 200, "text/css; charset=utf-8", STYLE_CSS.to_string()),
        "/static/icon.svg" => respond(
            req,
            200,
            "image/svg+xml; charset=utf-8",
            ICON_SVG.to_string(),
        ),
        "/favicon.ico" => respond(req, 204, "image/x-icon", String::new()),
        p if p.starts_with("/api/icon/apt/") => {
            let pkg = util::percent_decode(&p["/api/icon/apt/".len()..]);
            if !sources::valid_package("apt", &pkg) {
                respond_json(req, (400, json!({"error": "некорректное имя пакета"})));
                return;
            }
            match icons::get_icon(&pkg) {
                Some(svg) => respond_svg(req, svg),
                None => respond(req, 404, "text/plain; charset=utf-8", "логотип не найден".into()),
            }
        }
        "/api/health" => respond_json(req, (200, api_health())),
        "/api/home" => respond_json(req, (200, sources::home())),
        "/api/search" => {
            let q = query.get("q").cloned().unwrap_or_default();
            let src = query.get("source").cloned().unwrap_or_else(|| "all".into());
            let src = match src.as_str() {
                "flatpak" | "snap" | "apt" => src.as_str(),
                _ => "all",
            };
            let (apps, errors) = sources::search(&q, src);
            respond_json(
                req,
                (
                    200,
                    json!({"query": q, "results": apps, "errors": errors}),
                ),
            );
        }
        "/api/browse" => {
            let tab = query.get("tab").cloned().unwrap_or_else(|| "apps".into());
            respond_json(req, (200, sources::browse(&tab)));
        }
        "/api/details" => {
            let source = query.get("source").cloned().unwrap_or_default();
            let id = query.get("id").cloned().unwrap_or_default();
            if !sources::valid_package(&source, &id) {
                respond_json(req, (400, json!({"error": "некорректный источник или имя"})));
                return;
            }
            match sources::details(&source, &id) {
                Ok(app) => respond_json(req, (200, serde_json::to_value(app).unwrap_or_default())),
                Err(e) => respond_json(req, (502, json!({"error": e}))),
            }
        }
        "/api/installed" => respond_json(req, (200, sources::installed())),
        p if p.starts_with("/api/job/") => {
            let id = &p["/api/job/".len()..];
            match jobs::get(id) {
                Some(v) => respond_json(req, (200, v)),
                None => respond_json(req, (404, json!({"error": "задача не найдена"}))),
            }
        }
        _ => respond(req, 404, "text/plain; charset=utf-8", "404 Not Found".into()),
    }
}

fn main() {
    let port: u16 = std::env::var("UNISTORE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8765);
    let addr = format!("127.0.0.1:{}", port);
    let server = Server::http(&addr).expect("не удалось запустить HTTP-сервер");
    let url = format!("http://{}", addr);
    println!("UniStore запущен: {}", url);
    println!("Источники: Flathub (flatpak), Snap Store (snap), APT (apt)");
    println!("Откройте адрес в браузере. Остановить сервер — Ctrl+C.");

    // В графической сессии сразу открываем магазин в браузере.
    // Отключить: UNISTORE_NO_OPEN=1.
    if std::env::var("UNISTORE_NO_OPEN").is_err()
        && (std::env::var("DISPLAY").is_ok() || std::env::var("WAYLAND_DISPLAY").is_ok())
    {
        let _ = Command::new("xdg-open")
            .arg(&url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    for request in server.incoming_requests() {
        thread::spawn(move || handle(request));
    }
}
