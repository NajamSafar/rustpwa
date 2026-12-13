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
url = "https://outlook.cloud.microsoft/mail/"
internal_domains = []         # extra domains; Microsoft 365 domains are built in
builtin_domains = true
external_links = "browser"   # browser | inside | block
width = 1280
height = 840
zoom = 1.0
titlebar = "none"            # none | hidden | native
titlebar_color = "#f3f2f1"   # colour of the slim strip in hidden mode
titlebar_height = 28
dock_badge = true            # unread count from the page title on the Dock icon
notifications = true         # web notifications -> macOS notifications
# user_agent = "..."         # optional override
```

- Each app keeps its own sign-in (separate cookies and storage).
- Window size and position are saved per app in `state/<app>.json`.
- Links to `internal_domains` (and the app's own host) open in the window. Other links follow `external_links`. `mailto:` and similar links go to the system.

CLI: `spa-wrap <app-name>` or `spa-wrap https://any.url`.

## Window and shortcuts
- `titlebar = "none"` (the default): no title bar and no window buttons, so the page fills the whole window. Resize from the edges. To move or arrange the window, use the **Window** menu (Zoom, Center) or macOS tiling (drag-free: Window → Move & Resize, or Fn-Ctrl-arrow keys on macOS 15).
- `titlebar = "hidden"`: a slim strip in `titlebar_color` holds the window buttons. Drag the strip to move the window; double-click it to zoom.
- `titlebar = "native"`: the normal macOS title bar.
- Shortcuts: ⌘Q quit · ⌘W closes a popup window (pop-out mail, sign-in), or hides the app if the main window is in front · Esc closes a popup window · ⌘M minimise · ⌃⌘F zoom · ⌘R reload · ⌘= / ⌘- / ⌘0 zoom · ⌘[ / ⌘] back and forward · the usual Edit shortcuts.

## Notes
- The Dock badge uses the number in the page title, e.g. "(3) Chat | Teams". If a site's title has no count, no badge is shown.
- Notifications are sent through `osascript`, so macOS shows them under "Script Editor". Allow those in System Settings → Notifications the first time.
