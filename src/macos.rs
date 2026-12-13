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

/// The NSWindow behind a GPUI window.
#[cfg(target_os = "macos")]
fn ns_window(window: &gpui_kit::Window) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return None };
    // SAFETY: GPUI gives a live NSView pointer for this window; we only use it on the main thread.
    let view: &objc2_app_kit::NSView = unsafe { h.ns_view.cast().as_ref() };
    view.window()
}

/// Hide the close / minimise / zoom buttons and the title, so the page fills the whole window.
#[cfg(target_os = "macos")]
pub fn hide_window_buttons(window: &gpui_kit::Window) {
    use objc2_app_kit::{NSWindowButton, NSWindowTitleVisibility};
    let Some(w) = ns_window(window) else { return };
    w.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    w.setTitlebarAppearsTransparent(true);
    for b in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = w.standardWindowButton(b) {
            button.setHidden(true);
        }
    }
}

/// Window → Center.
#[cfg(target_os = "macos")]
pub fn center_key_window(cx: &mut gpui_kit::App) {
    if let Some(handle) = cx.windows().into_iter().next() {
        let _ = handle.update(cx, |_, window, _| {
            if let Some(w) = ns_window(window) {
                w.center();
            }
        });
    }
}

#[cfg(not(target_os = "macos"))]
pub fn hide_window_buttons(_window: &gpui_kit::Window) {}
#[cfg(not(target_os = "macos"))]
pub fn center_key_window(_cx: &mut gpui_kit::App) {}

/// Injected into every page: Esc that the page itself does not handle asks the app to close
/// the window if it is a popup. The main window ignores it (see `close_key_popup`).
pub const ESCAPE_SHIM: &str = r#"
(function () {
  if (!window.ipc) return;
  window.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && !e.defaultPrevented && !e.repeat) {
      window.ipc.postMessage(JSON.stringify({ kind: "escape" }));
    }
  });
})();
"#;

#[cfg(target_os = "macos")]
thread_local! {
    static MAIN_WINDOW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Remember which NSWindow is the app's main window, so popups can be told apart.
#[cfg(target_os = "macos")]
pub fn remember_main_window(window: &gpui_kit::Window) {
    if let Some(w) = ns_window(window) {
        MAIN_WINDOW.with(|m| m.set(objc2::rc::Retained::as_ptr(&w) as usize));
    }
}

/// Close the front window if it is a popup (any window other than the main one).
/// Returns true if a popup was closed.
#[cfg(target_os = "macos")]
pub fn close_key_popup() -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let Some(key) = NSApplication::sharedApplication(mtm).keyWindow() else { return false };
    let main = MAIN_WINDOW.with(|m| m.get());
    if main == 0 || objc2::rc::Retained::as_ptr(&key) as usize == main {
        return false;
    }
    key.close();
    true
}

#[cfg(not(target_os = "macos"))]
pub fn remember_main_window(_window: &gpui_kit::Window) {}
#[cfg(not(target_os = "macos"))]
pub fn close_key_popup() -> bool {
    false
}
