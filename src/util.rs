use std::process::Command;

/// URL-кодирование строки запроса.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Декодирование строки запроса (плюс -> пробел).
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = &s[i + 1..i + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Превращает HTML-описание (Flathub / Snap Store) в аккуратный обычный текст.
pub fn strip_html(input: &str) -> String {
    // Переносы строк для блочных тегов, чтобы абзацы не склеивались.
    let mut pre = input.to_string();
    for (from, to) in [
        ("<br>", "\n"),
        ("<br/>", "\n"),
        ("<br />", "\n"),
        ("</p>", "\n"),
        ("</li>", "\n"),
        ("</h1>", "\n"),
        ("</h2>", "\n"),
        ("</h3>", "\n"),
        ("</h4>", "\n"),
        ("</div>", "\n"),
        ("</tr>", "\n"),
    ] {
        pre = pre.replace(from, to);
    }

    let mut out = String::with_capacity(pre.len());
    let mut in_tag = false;
    for c in pre.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                if in_tag {
                    in_tag = false;
                } else {
                    out.push(c);
                }
            }
            _ if in_tag => {}
            _ => out.push(c),
        }
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…")
        .replace("&laquo;", "«")
        .replace("&raquo;", "»")
        .replace("&copy;", "©");

    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let l = line.trim();
        if l.is_empty() {
            if !lines.is_empty() && !lines.last().map(|x| x.is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
        } else {
            lines.push(l.to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

/// Пустые/служебные значения превращает в None.
pub fn clean_text(s: Option<&str>) -> Option<String> {
    let v = s?.trim();
    if v.is_empty() {
        return None;
    }
    if matches!(
        v.to_lowercase().as_str(),
        "unset" | "unknown" | "n/a" | "none" | "null" | "не указана" | "unset license"
    ) {
        return None;
    }
    Some(v.to_string())
}

pub fn clean_license(s: Option<&str>) -> Option<String> {
    let t = clean_text(s)?;
    // У некоторых snap-пакетов в поле лицензии мусор вроде "unset".
    if t.contains("unset") {
        return None;
    }
    Some(t)
}

/// GET-запрос через системный curl.
pub fn curl_get(url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "20",
        "--connect-timeout",
        "8",
        "-A",
        "UniStore/0.1 (+linux)",
    ]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{}: {}", k, v));
    }
    cmd.arg(url);
    run_curl(cmd)
}

/// POST JSON через системный curl.
pub fn curl_post_json(url: &str, body: &str) -> Result<String, String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "20",
        "--connect-timeout",
        "8",
        "-A",
        "UniStore/0.1 (+linux)",
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
        "-H",
        "Accept: application/json",
        "--data-raw",
        body,
        url,
    ]);
    run_curl(cmd)
}

fn run_curl(mut cmd: Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("curl: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.trim();
        return Err(if msg.is_empty() {
            "сеть недоступна".to_string()
        } else {
            msg.to_string()
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Запуск локальной утилиты (snap, flatpak, apt-cache, dpkg-query).
pub fn run_local(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_roundtrip() {
        let s = "c++ & python 3";
        let enc = percent_encode(s);
        assert_eq!(enc, "c%2B%2B%20%26%20python%203");
        assert_eq!(percent_decode(&enc), s);
        assert_eq!(percent_decode("a+b"), "a b");
    }

    #[test]
    fn strips_html_and_decodes_entities() {
        let html = "<p>Hello &amp; <b>world</b></p><p>Second&nbsp;line</p><ul><li>one</li><li>two</li></ul>";
        let text = strip_html(html);
        assert!(text.contains("Hello & world"));
        assert!(text.contains("Second line"));
        assert!(text.contains("one"));
        assert!(!text.contains('<'));
    }

    #[test]
    fn cleans_service_values() {
        assert_eq!(clean_license(Some("unset")), None);
        assert_eq!(clean_license(Some(" GPL-3.0 ")), Some("GPL-3.0".into()));
        assert_eq!(clean_text(Some("unknown")), None);
        assert_eq!(clean_text(Some("  ")), None);
        assert_eq!(clean_license(Some("Proprietary")), Some("Proprietary".into()));
    }
}
