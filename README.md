# spa-wrap

Runs web apps (Outlook, Teams, …) in their own native macOS window, using GPUI with a system WebView (WKWebView via `wry`).

## Get it
Open **Actions → macOS build**, pick the latest run and download `spa-wrap-macos`. For a tagged version (`v*`), download it from **Releases** instead.
Unzip, then drag `Outlook.app` / `Teams.app` into Applications. The apps are self-signed (ad-hoc), so the first time you open one, right-click it and choose **Open**.

Needs macOS 14 or later.

## Config
On first run the app creates `~/Library/Application Support/spa-wrap/config.toml`:

```toml
default_app = "outlook"

[[app]]
name = "outlook"
url = "https://outlook.office.com/mail/"
internal_domains = ["office.com", "microsoftonline.com", "live.com", "..."]
external_links = "browser"   # browser | inside | block
width = 1280
height = 840
zoom = 1.0
# user_agent = "..."         # optional override
```

- Each app keeps its own sign-in (separate cookies and storage).
- Window size and position are saved per app in `state/<app>.json`.
- Links to `internal_domains` (and the app's own host) open in the window. Other links follow `external_links`. `mailto:` and similar links go to the system.

CLI: `spa-wrap <app-name>` or `spa-wrap https://any.url`.
