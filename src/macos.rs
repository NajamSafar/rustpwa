//! Small macOS helpers: Dock badge and system notifications.

/// Set (or clear with `None`) the number on the Dock icon. Must run on the main thread.
#[cfg(target_os = "macos")]
pub fn set_dock_badge(count: Option<u32>) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let Some(mtm) = MainThreadMarker::new() else { return };
    let tile = NSApplication::sharedApplication(mtm).dockTile();
    match count.filter(|n| *n > 0) {
        Some(n) => tile.setBadgeLabel(Some(&NSString::from_str(&n.to_string()))),
        None => tile.setBadgeLabel(None),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set_dock_badge(_count: Option<u32>) {}

/// Show a macOS notification (posted through `osascript`, so no extra permission prompt for this app).
pub fn notify(title: &str, body: &str) {
    fn esc(s: &str) -> String {
        s.chars().take(300).collect::<String>().replace('\\', "\\\\").replace('"', "\\\"")
    }
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        esc(body),
        esc(title)
    );
    let _ = std::process::Command::new("osascript").arg("-e").arg(script).spawn();
}

/// Injected into every page: WKWebView has no Web Notification API, so provide one that
/// forwards to the app over IPC.
pub const NOTIFICATION_SHIM: &str = r#"
(function () {
  if (!window.ipc) return;
  class SpaNotification {
    constructor(title, opts) {
      opts = opts || {};
      window.ipc.postMessage(JSON.stringify({ kind: "notify", title: String(title || ""), body: String(opts.body || "") }));
      this.onclick = null; this.onclose = null; this.onerror = null; this.onshow = null;
    }
    close() {}
    addEventListener() {}
    removeEventListener() {}
    static get permission() { return "granted"; }
    static requestPermission(cb) { if (cb) cb("granted"); return Promise.resolve("granted"); }
  }
  try { Object.defineProperty(window, "Notification", { value: SpaNotification, configurable: true, writable: true }); }
  catch (e) { window.Notification = SpaNotification; }
})();
"#;
