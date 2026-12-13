//! App config: `~/Library/Application Support/spa-wrap/config.toml`.
//! Created with Outlook and Teams entries on first run.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
     AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

const MS_DOMAINS: &[&str] = &[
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub user_agent: Option<String>,
    /// Domains (and their subdomains) that load inside the window.
    #[serde(default)]
    pub internal_domains: Vec<String>,
    #[serde(default)]
    pub external_links: ExternalLinks,
    #[serde(default = "default_width")]
    pub width: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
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
            internal_domains: MS_DOMAINS.iter().map(|s| s.to_string()).collect(),
            external_links: ExternalLinks::Browser,
            width: default_width(),
            height: default_height(),
            zoom: default_zoom(),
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
                .any(|d| host == *d || host.ends_with(&format!(".{d}")));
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
            default_app: default_app(),
            apps: vec![
                AppConfig::preset("outlook", "https://outlook.office.com/mail/"),
                AppConfig::preset("calendar", "https://outlook.office.com/calendar/"),
                AppConfig::preset("teams", "https://teams.microsoft.com/v2/"),
            ],
        }
    }
}

impl Config {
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
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Resolve the CLI argument: an app name, an https:// URL, or nothing (default app).
    pub fn resolve(&self, arg: Option<&str>) -> Result<AppConfig, String> {
        let arg = arg.unwrap_or(&self.default_app);
        if arg.starts_with("https://") {
            let mut app = AppConfig::preset(host_of(arg), arg);
            app.internal_domains.clear();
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
        assert_eq!(app.route("https://outlook.office.com/mail/"), Route::Inside);
        assert_eq!(app.route("https://login.microsoftonline.com/x"), Route::Inside);
        assert_eq!(app.route("https://github.com/"), Route::Browser);
        assert_eq!(app.route("https://office.com.evil.io/"), Route::Browser);
        assert_eq!(app.route("https://user@evil.io:443/office.com"), Route::Browser);
        assert_eq!(app.route("mailto:a@b.c"), Route::Browser);
        let mut blocked = app.clone();
        blocked.external_links = ExternalLinks::Block;
        assert_eq!(blocked.route("https://github.com/"), Route::Block);
    }

    #[test]
    fn unknown_app_lists_names() {
        let err = Config::default().resolve(Some("nope")).unwrap_err();
        assert!(err.contains("outlook"));
    }
}
