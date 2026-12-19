use serde::{Deserialize, Serialize};

/// Единая модель приложения/пакета из любого источника.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct App {
    /// Уникальный ключ: "<source>:<package>"
    pub id: String,
    /// Источник: flatpak | snap | apt
    pub source: String,
    /// Идентификатор для установки (app-id / имя snap / имя apt-пакета)
    pub package: String,
    pub name: String,
    pub summary: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub developer: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    /// Раздел магазина: apps | dev | games | utils | libs
    pub section: String,
    #[serde(default)]
    pub installed: bool,
}

fn section_matches(section: &str, keys: &[&str]) -> bool {
    keys.iter()
        .any(|k| section == *k || section.starts_with(&format!("{}-", k)))
}

/// Категории, которые явно говорят, что приложение не игровое.
const NON_GAME_CATS: &[&str] = &[
    "development", "network", "utility", "utilities", "system", "settings", "security",
    "productivity", "graphics", "office", "education", "science", "audio-video", "audio",
    "video", "music", "chat", "instantmessaging", "instant-messaging", "email", "browser",
    "web-browser", "editor", "photography", "finance", "personalisation", "personalization",
    "social", "file-transfer", "file-manager", "terminal", "ide", "texteditor",
    "text-editor", "player", "news", "weather", "reference", "books", "health", "shopping",
    "travel", "rss", "compression", "archiving", "backup", "database", "monitoring",
    "remote-access", "virtualization", "messaging", "mail", "calendar", "contacts",
];

/// Раскладывает приложение по разделам магазина на основе категорий и текста.
pub fn classify(source: &str, categories: &[String], hint: &str) -> String {
    let cats: Vec<String> = categories
        .iter()
        .map(|c| {
            let normalized = c.trim().to_lowercase().replace([' ', '_'], "-");
            if source == "apt" {
                // В APT секции бывают с префиксом компонента: "universe/devel" -> "devel".
                normalized.rsplit('/').next().unwrap_or("").to_string()
            } else {
                normalized
            }
        })
        .filter(|c| !c.is_empty())
        .collect();
    let hint_l = hint.to_lowercase();

    let cat_is_game = cats.iter().any(|c| {
        c == "game" || c == "games" || c.starts_with("game-") || c.starts_with("games-")
    });
    if cat_is_game {
        return "games".into();
    }

    // Явные неигровые категории запрещают «игровую» эвристику по описанию:
    // иначе Delta Chat с «chat-shared tools and games» попал бы в игры.
    let non_game_cat = if source == "apt" {
        // В APT игры лежат в секции games, всё остальное — не игры.
        true
    } else {
        cats.iter()
            .any(|c| NON_GAME_CATS.iter().any(|k| c == k || c.starts_with(&format!("{}-", k))))
    };

    if !non_game_cat {
        let padded = format!(" {} ", hint_l);
        let hint_is_game = padded.contains(" game ")
            || padded.contains(" games ")
            || padded.contains("game,")
            || padded.contains("game.")
            || padded.contains("игр")
            || padded.contains("arcade")
            || padded.contains("roguelike")
            || padded.contains("shooter")
            || padded.contains("platformer")
            || padded.contains(" emulator")
            || padded.contains(" rpg");
        if hint_is_game {
            return "games".into();
        }
    }

    if source == "apt" {
        // Секции APT бывают с префиксом компонента: "universe/devel" -> "devel".
        let raw_sec = cats.first().map(|s| s.as_str()).unwrap_or("");
        let sec = raw_sec.rsplit('/').next().unwrap_or(raw_sec);
        if section_matches(sec, &["libs", "libdevel"]) {
            return "libs".into();
        }
        if section_matches(
            sec,
            &[
                "devel", "python", "ruby", "rust", "golang", "java", "javascript", "php",
                "perl", "ocaml", "haskell", "erlang", "lua", "gnu-r", "vcs", "editors",
                "compilers", "interpreters", "debug", "d", "electronics", "embedded",
                "metapackages", "node", "typescript", "kotlin", "swift", "clojure", "lisp",
                "math",
            ],
        ) {
            return "dev".into();
        }
        if section_matches(
            sec,
            &["x11", "gnome", "kde", "graphics", "sound", "video", "web", "database"],
        ) {
            return "apps".into();
        }
        return "utils".into();
    }

    // snap / flatpak
    let has = |keys: &[&str]| {
        cats.iter()
            .any(|c| keys.iter().any(|k| c == k || c.starts_with(&format!("{}-", k))))
    };
    if has(&[
        "development", "ide", "programming", "compiler", "sdk", "debugger", "code-editor",
        "texteditor", "text-editor", "coding",
    ]) {
        return "dev".into();
    }
    if has(&["library", "libraries"]) {
        return "libs".into();
    }
    if has(&[
        "utility", "utilities", "system", "settings", "security", "personalisation",
        "personalization",
    ]) {
        return "utils".into();
    }
    "apps".into()
}

impl App {
    pub fn new(source: &str, package: &str) -> Self {
        App {
            id: format!("{}:{}", source, package),
            source: source.to_string(),
            package: package.to_string(),
            section: "apps".into(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cats(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn delta_chat_is_not_a_game() {
        // «chat-shared tools and games» в описании не должно делать мессенджер игрой.
        let section = classify(
            "flatpak",
            &cats(&["Network", "Chat", "InstantMessaging"]),
            "Delta Chat — Decentralized private messenger with chat-shared tools and games",
        );
        assert_eq!(section, "apps");
    }

    #[test]
    fn game_category_wins() {
        let section = classify("flatpak", &cats(&["Game"]), "Some launcher");
        assert_eq!(section, "games");
        let section = classify("snap", &cats(&["games"]), "0 A.D.");
        assert_eq!(section, "games");
    }

    #[test]
    fn keyboard_is_not_a_game() {
        let section = classify("apt", &cats(&["utils"]), "keyboard layout switcher");
        assert_eq!(section, "utils");
    }

    #[test]
    fn apt_section_prefix_is_stripped() {
        assert_eq!(classify("apt", &cats(&["universe/devel"]), "compiler"), "dev");
        assert_eq!(classify("apt", &cats(&["universe/libs"]), "libfoo"), "libs");
        assert_eq!(classify("apt", &cats(&["universe/games"]), "game"), "games");
    }

    #[test]
    fn snap_development_is_dev() {
        assert_eq!(
            classify("snap", &cats(&["development"]), "Code editing. Redefined."),
            "dev"
        );
    }
}
