//! App config: `~/Library/Application Support/spa-wrap/config.toml`.
//! Created with Outlook and Teams entries on first run.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
     AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

/// Microsoft 365 hosts that always stay inside the window (unless `builtin_domains = false`).
/// Kept in code, not only in config.toml, so existing configs pick up new Microsoft domains.
const MS_DOMAINS: &[&str] = &[
    "cloud.microsoft",
    "microsoft365.com",
    "static.microsoft",
    "msidentity.com",
    "microsoftonline-p.com",
    "windows.net",
    "skype.com",
    "office.com",
    "office365.com",
    "microsoft.com",
    "microsoftonline.com",
    "live.com",
    "sharepoint.com",
    "office.net",
    "msauth.net",
    "msftauth.net",
];

/// What to do with a link to a domain that is not in `internal_domains`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExternalLinks {
    /// Open in the default browser (default).
    #[default]
    Browser,
    /// Load inside the app window.
    Inside,
    /// Ignore the link.
    Block,
}

/// Window frame style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Titlebar {
    /// Standard macOS title bar with the app name.
    Native,
    /// No title bar: a slim strip in `titlebar_color` holds the window buttons and drags the window.
    Hidden,
    /// No title bar, no window buttons: the page fills the whole window.
    #[default]
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub user_agent: Option<String>,
    /// Domains (and their subdomains) that load inside the window.
    #[serde(default)]
    pub internal_domains: Vec<String>,
    /// Also keep the built-in Microsoft 365 domains inside the window.
    #[serde(default = "yes")]
    pub builtin_domains: bool,
    #[serde(default)]
    pub external_links: ExternalLinks,
    #[serde(default = "default_width")]
    pub width: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
    #[serde(default)]
    pub titlebar: Titlebar,
    /// Hex colour of the slim strip in `hidden` mode, e.g. "#0f6cbd".
    #[serde(default = "default_titlebar_color")]
    pub titlebar_color: String,
    /// Height of the slim strip in `hidden` mode (points).
    #[serde(default = "default_titlebar_height")]
    pub titlebar_height: f32,
    /// Show the unread count from the page title on the Dock icon.
    #[serde(default = "yes")]
    pub dock_badge: bool,
    /// Forward the page's web notifications to macOS notifications.
    #[serde(default = "yes")]
    pub notifications: bool,
}

fn default_titlebar_color() -> String {
    "#f3f2f1".into()
}
fn default_titlebar_height() -> f32 {
    28.
}
fn yes() -> bool {
    true
}

/// "#rrggbb" -> 0xrrggbb; falls back to light grey.
pub fn parse_hex(c: &str) -> u32 {
    u32::from_str_radix(c.trim_start_matches('#'), 16)
        .ok()
        .filter(|_| c.trim_start_matches('#').len() == 6)
        .unwrap_or(0xf3f2f1)
}

/// Unread count from a page title such as "(3) Chat | Teams" or "Inbox (12) - Outlook".
pub fn unread_from_title(title: &str) -> Option<u32> {
    let mut rest = title;
    while let Some(i) = rest.find('(') {
        rest = &rest[i + 1..];
        if let Some(j) = rest.find(')') {
            if let Ok(n) = rest[..j].trim().trim_end_matches('+').parse::<u32>() {
                return Some(n);
            }
        }
    }
    None
}

fn default_width() -> f32 {
    1280.
}
fn default_height() -> f32 {
    840.
}
fn default_zoom() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Bumped when defaults change in a way existing configs should follow.
    #[serde(default)]
    pub config_version: u32,
    #[serde(default = "default_app")]
    pub default_app: String,
    #[serde(rename = "app", default)]
    pub apps: Vec<AppConfig>,
}

fn default_app() -> String {
    "outlook".into()
}

/// Where the link should go.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    Inside,
    Browser,
    Block,
}

impl AppConfig {
    fn preset(name: &str, url: &str) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            user_agent: None,
            internal_domains: Vec::new(),
            builtin_domains: true,
            external_links: ExternalLinks::Browser,
            width: default_width(),
            height: default_height(),
            zoom: default_zoom(),
            titlebar: Titlebar::None,
            titlebar_color: default_titlebar_color(),
            titlebar_height: default_titlebar_height(),
            dock_badge: true,
            notifications: true,
        }
    }

    pub fn user_agent(&self) -> &str {
        self.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT)
    }

    pub fn route(&self, url: &str) -> Route {
        let scheme = url.split(':').next().unwrap_or("");
        match scheme {
            "about" | "blob" | "data" => return Route::Inside,
            // mailto:, tel:, msteams: ... always go to the OS.
            "http" | "https" => {}
            _ => return Route::Browser,
        }
        let host = host_of(url).to_ascii_lowercase();
        let own_host = host_of(&self.url).to_ascii_lowercase();
        let internal = host == own_host
            || self
                .internal_domains
                .iter()
                .map(String::as_str)
                .chain(self.builtin_domains.then_some(MS_DOMAINS).into_iter().flatten().copied())
                .any(|d| host == d || host.ends_with(&format!(".{d}")));
        if internal {
            return Route::Inside;
        }
        match self.external_links {
            ExternalLinks::Browser => Route::Browser,
            ExternalLinks::Inside => Route::Inside,
            ExternalLinks::Block => Route::Block,
        }
    }
}

pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    host_port.split(':').next().unwrap_or("")
}

impl Default for Config {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            default_app: default_app(),
            apps: vec![
                AppConfig::preset("outlook", "https://outlook.cloud.microsoft/mail/"),
                AppConfig::preset("calendar", "https://outlook.cloud.microsoft/calendar/"),
                AppConfig::preset("teams", "https://teams.cloud.microsoft/"),
            ],
        }
    }
}

pub const CONFIG_VERSION: u32 = 2;

impl Config {
    /// Bring an older config up to date. Returns true if anything changed.
    pub fn migrate(&mut self) -> bool {
        if self.config_version >= CONFIG_VERSION {
            return false;
        }
        if self.config_version < 2 {
            // v2: frameless windows by default.
            for app in &mut self.apps {
                if app.titlebar == Titlebar::Hidden {
                    app.titlebar = Titlebar::None;
                }
            }
        }
        self.config_version = CONFIG_VERSION;
        true
    }

    pub fn dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("spa-wrap")
    }

    /// Load the config, writing the default one if it does not exist yet.
    pub fn load_or_create() -> Result<Self, String> {
        let path = Self::dir().join("config.toml");
        if !path.exists() {
            let cfg = Self::default();
            std::fs::create_dir_all(Self::dir()).map_err(|e| e.to_string())?;
            let text = toml::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            return Ok(cfg);
        }
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut cfg: Self =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if cfg.migrate() {
            if let Ok(text) = toml::to_string_pretty(&cfg) {
                let _ = std::fs::write(&path, text);
            }
        }
        Ok(cfg)
    }

    /// Resolve the CLI argument: an app name, an https:// URL, or nothing (default app).
    pub fn resolve(&self, arg: Option<&str>) -> Result<AppConfig, String> {
        let arg = arg.unwrap_or(&self.default_app);
        if arg.starts_with("https://") {
            let mut app = AppConfig::preset(host_of(arg), arg);
            app.builtin_domains = false;
            return Ok(app);
        }
        self.apps
            .iter()
            .find(|a| a.name == arg)
            .cloned()
            .ok_or_else(|| {
                let names: Vec<_> = self.apps.iter().map(|a| a.name.as_str()).collect();
                format!("unknown app '{arg}'. Configured: {}", names.join(", "))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips() {
        let text = toml::to_string_pretty(&Config::default()).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.apps.len(), 3);
    }

    #[test]
    fn minimal_app_entry_gets_defaults() {
        let cfg: Config = toml::from_str("[[app]]\nname = \"x\"\nurl = \"https://x.io\"\n").unwrap();
        let app = cfg.resolve(Some("x")).unwrap();
        assert_eq!(app.width, 1280.);
        assert_eq!(app.external_links, ExternalLinks::Browser);
        assert_eq!(app.route("https://x.io/a"), Route::Inside);
    }

    #[test]
    fn routing() {
        let app = Config::default().resolve(Some("outlook")).unwrap();
        assert_eq!(app.route("https://outlook.cloud.microsoft/mail/"), Route::Inside);
        assert_eq!(app.route("https://login.microsoftonline.com/x"), Route::Inside);
        assert_eq!(app.route("https://outlook.cloud.microsoft/mail/"), Route::Inside);
        assert_eq!(app.route("https://teams.cloud.microsoft/"), Route::Inside);
        assert_eq!(app.route("https://github.com/"), Route::Browser);
        assert_eq!(app.route("https://office.com.evil.io/"), Route::Browser);
        assert_eq!(app.route("https://user@evil.io:443/office.com"), Route::Browser);
        assert_eq!(app.route("mailto:a@b.c"), Route::Browser);
        let mut blocked = app.clone();
        blocked.external_links = ExternalLinks::Block;
        assert_eq!(blocked.route("https://github.com/"), Route::Block);
    }

    #[test]
    fn old_config_with_old_domain_list_still_allows_cloud_microsoft() {
        let cfg: Config = toml::from_str(
            "[[app]]\nname = \"outlook\"\nurl = \"https://outlook.office.com/mail/\"\ninternal_domains = [\"office.com\"]\n",
        )
        .unwrap();
        let app = cfg.resolve(Some("outlook")).unwrap();
        assert_eq!(app.route("https://outlook.cloud.microsoft/mail/"), Route::Inside);
    }

    #[test]
    fn migrates_old_hidden_titlebar_to_none() {
        let mut cfg: Config = toml::from_str(
            "[[app]]\nname = \"outlook\"\nurl = \"https://x.io\"\ntitlebar = \"hidden\"\n[[app]]\nname = \"n\"\nurl = \"https://y.io\"\ntitlebar = \"native\"\n",
        )
        .unwrap();
        assert!(cfg.migrate());
        assert_eq!(cfg.apps[0].titlebar, Titlebar::None);
        assert_eq!(cfg.apps[1].titlebar, Titlebar::Native);
        assert!(!cfg.migrate());
        // A user who picks "hidden" again after migrating keeps it.
        cfg.apps[0].titlebar = Titlebar::Hidden;
        assert!(!cfg.migrate());
    }

    #[test]
    fn unread_parsing() {
        assert_eq!(unread_from_title("(3) Chat | Microsoft Teams"), Some(3));
        assert_eq!(unread_from_title("Inbox (12) - Outlook"), Some(12));
        assert_eq!(unread_from_title("Mail (work) (99+)"), Some(99));
        assert_eq!(unread_from_title("Mail - Outlook"), None);
        assert_eq!(parse_hex("#0f6cbd"), 0x0f6cbd);
        assert_eq!(parse_hex("oops"), 0xf3f2f1);
    }

    #[test]
    fn unknown_app_lists_names() {
        let err = Config::default().resolve(Some("nope")).unwrap_err();
        assert!(err.contains("outlook"));
    }
}
