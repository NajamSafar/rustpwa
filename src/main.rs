//! spa-wrap: open one web app (Outlook, Teams, ...) in its own GPUI window.
//!
//! Usage: spa-wrap [<app name from config> | <https://url>]

extern crate gpui_kit as gpui;

mod config;
mod macos;
mod state;

use config::{AppConfig, Config, Route, Titlebar};
use gpui_kit::*;
use gpui_webview::WebView;
use state::WindowState;
use std::rc::Rc;
use wry::NewWindowResponse;

actions!(
    spa,
    [Quit, HideWindow, Minimize, ZoomWindow, CenterWindow, Reload, ZoomIn, ZoomOut, ZoomReset, Back, Forward,
     Cut, Copy, Paste, SelectAll, Undo, Redo]
);

/// The single WebView, reachable from menu actions.
struct Current(Option<Entity<WebView>>);
impl Global for Current {}

fn with_webview(cx: &mut App, f: impl FnOnce(&mut WebView)) {
    if let Some(wv) = cx.try_global::<Current>().and_then(|c| c.0.clone()) {
        wv.update(cx, |wv, _| f(wv));
    }
}

fn with_window(cx: &mut App, f: impl FnOnce(&mut Window)) {
    if let Some(w) = cx.windows().into_iter().next() {
        let _ = w.update(cx, |_, window, _| f(window));
    }
}

fn install_menus(app_title: &str, cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Minimize, cx| with_window(cx, |w| w.minimize_window()));
    cx.on_action(|_: &ZoomWindow, cx| with_window(cx, |w| w.zoom_window()));
    cx.on_action(|_: &CenterWindow, cx| macos::center_key_window(cx));
    // ⌘W closes a popup window if one is in front, otherwise hides the app.
    cx.on_action(|_: &HideWindow, cx| {
        if !macos::close_key_popup() {
            cx.hide();
        }
    });
    cx.on_action(|_: &Reload, cx| with_webview(cx, |wv| { let _ = wv.raw().reload(); }));
    cx.on_action(|_: &Back, cx| with_webview(cx, |wv| { let _ = wv.back(); }));
    cx.on_action(|_: &Forward, cx| with_webview(cx, |wv| { let _ = wv.forward(); }));
    cx.on_action(|_: &ZoomIn, cx| with_webview(cx, |wv| { let _ = wv.set_zoom((wv.zoom() + 0.1).min(3.0)); }));
    cx.on_action(|_: &ZoomOut, cx| with_webview(cx, |wv| { let _ = wv.set_zoom((wv.zoom() - 0.1).max(0.3)); }));
    cx.on_action(|_: &ZoomReset, cx| with_webview(cx, |wv| { let _ = wv.set_zoom(1.0); }));

    // Menu key equivalents work even while the web page has keyboard focus.
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", HideWindow, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("ctrl-cmd-f", ZoomWindow, None),
        KeyBinding::new("cmd-r", Reload, None),
        KeyBinding::new("cmd-[", Back, None),
        KeyBinding::new("cmd-]", Forward, None),
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        KeyBinding::new("cmd-0", ZoomReset, None),
        KeyBinding::new("cmd-x", Cut, None),
        KeyBinding::new("cmd-c", Copy, None),
        KeyBinding::new("cmd-v", Paste, None),
        KeyBinding::new("cmd-a", SelectAll, None),
        KeyBinding::new("cmd-z", Undo, None),
        KeyBinding::new("cmd-shift-z", Redo, None),
    ]);

    cx.set_menus([
        Menu {
            name: app_title.to_string().into(),
            items: vec![
                MenuItem::action("Close Window", HideWindow),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {app_title}"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
            ],
            disabled: false,
        },
        Menu {
            name: "Window".into(),
            items: vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", ZoomWindow),
                MenuItem::action("Center", CenterWindow),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Reload", Reload),
                MenuItem::separator(),
                MenuItem::action("Actual Size", ZoomReset),
                MenuItem::action("Zoom In", ZoomIn),
                MenuItem::action("Zoom Out", ZoomOut),
                MenuItem::separator(),
                MenuItem::action("Back", Back),
                MenuItem::action("Forward", Forward),
            ],
            disabled: false,
        },
    ]);
}

fn open_external(url: &str) {
    eprintln!("spa-wrap: opening in browser: {url}");
    let _ = std::process::Command::new("open").arg(url).spawn();
}

/// Stable 16-byte id per app name, so each app keeps its own cookies/login (macOS 14+).
fn store_id(name: &str) -> [u8; 16] {
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in name.bytes() {
        h ^= b as u128;
        h = h.wrapping_mul(0x0000000001000000000000000000013B);
    }
    h.to_le_bytes()
}

struct Shell {
    webview: Entity<WebView>,
    app: Rc<AppConfig>,
    app_name: String,
    last_saved: Option<WindowState>,
}

impl Shell {
    fn new(app: Rc<AppConfig>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let nav_app = app.clone();
        let popup_app = app.clone();
        let builder = wry::WebViewBuilder::new()
            .with_user_agent(app.user_agent())
            .with_devtools(cfg!(debug_assertions))
            .with_navigation_handler(move |url| match nav_app.route(&url) {
                Route::Inside => true,
                Route::Browser => {
                    open_external(&url);
                    false
                }
                Route::Block => false,
            })
            .with_document_title_changed_handler({
                let badge = app.dock_badge;
                move |title| {
                    if badge {
                        macos::set_dock_badge(config::unread_from_title(&title));
                    }
                }
            })
            .with_new_window_req_handler(move |url, _features| match popup_app.route(&url) {
                // Login popups (window.open to login.microsoftonline.com) need a real window.
                Route::Inside => NewWindowResponse::Allow,
                Route::Browser => {
                    open_external(&url);
                    NewWindowResponse::Deny
                }
                Route::Block => NewWindowResponse::Deny,
            });

        let builder = if app.notifications {
            builder.with_initialization_script(macos::NOTIFICATION_SHIM)
        } else {
            builder
        };
        let notifications = app.notifications;
        let builder = builder
            .with_initialization_script(macos::ESCAPE_SHIM)
            .with_ipc_handler(move |req| {
                #[derive(serde::Deserialize)]
                struct Msg {
                    kind: String,
                    #[serde(default)]
                    title: String,
                    #[serde(default)]
                    body: String,
                }
                let Ok(m) = serde_json::from_str::<Msg>(req.body()) else { return };
                match m.kind.as_str() {
                    "notify" if notifications => macos::notify(&m.title, &m.body),
                    // Esc in a popup window (pop-out mail, sign-in, ...) closes it.
                    "escape" => {
                        macos::close_key_popup();
                    }
                    _ => {}
                }
            });

        #[cfg(target_os = "macos")]
        let builder = {
            use wry::WebViewBuilderExtDarwin as _;
            builder.with_data_store_identifier(store_id(&app.name))
        };

        let webview = cx.new(|cx| {
            let mut wv = WebView::build(builder, window, cx).expect("failed to create WebView");
            if (app.zoom - 1.0).abs() > f64::EPSILON {
                let _ = wv.set_zoom(app.zoom);
            }
            wv.load_url(&app.url);
            wv
        });
        cx.set_global(Current(Some(webview.clone())));

        cx.new(|cx| {
            // Remember size and position whenever the window moves or resizes.
            cx.observe_window_bounds(window, |this: &mut Self, window, _| this.save_bounds(window))
                .detach();
            Self {
                webview,
                app: app.clone(),
                app_name: app.name.clone(),
                last_saved: None,
            }
        })
    }

    fn save_bounds(&mut self, window: &Window) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) => (b, true),
            // Keep the last windowed state; don't reopen in fullscreen.
            WindowBounds::Fullscreen(_) => return,
        };
        let s = WindowState {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            maximized,
        };
        if self.last_saved != Some(s) {
            s.save(&self.app_name);
            self.last_saved = Some(s);
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let page = div().flex_1().w_full().child(self.webview.clone());
        if self.app.titlebar != Titlebar::Hidden {
            return div().size_full().flex().flex_col().child(page);
        }
        // Slim strip in place of the title bar: holds the window buttons, drags the window,
        // double-click zooms (like a normal title bar).
        let strip = div()
            .id("drag-strip")
            .h(px(self.app.titlebar_height))
            .w_full()
            .flex_none()
            .bg(rgb(config::parse_hex(&self.app.titlebar_color)))
            .on_mouse_down(MouseButton::Left, |ev, window, _| {
                if ev.click_count >= 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            });
        div().size_full().flex().flex_col().child(strip).child(page)
    }
}

fn initial_bounds(app: &AppConfig, cx: &App) -> WindowBounds {
    match WindowState::load(&app.name) {
        Some(s) => {
            let b = Bounds::new(point(px(s.x), px(s.y)), size(px(s.width), px(s.height)));
            if s.maximized {
                WindowBounds::Maximized(b)
            } else {
                WindowBounds::Windowed(b)
            }
        }
        None => WindowBounds::centered(None, size(px(app.width), px(app.height)), cx),
    }
}

fn main() {
    let config = Config::load_or_create().unwrap_or_else(|e| {
        eprintln!("spa-wrap: config error: {e}");
        std::process::exit(2);
    });
    let arg = std::env::args().nth(1);
    let app = Rc::new(config.resolve(arg.as_deref()).unwrap_or_else(|e| {
        eprintln!("spa-wrap: {e}");
        std::process::exit(2);
    }));

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            install_menus(&app.name, cx);
            let hidden = app.titlebar != Titlebar::Native;
            let h = app.titlebar_height.max(20.);
            let options = WindowOptions {
                window_bounds: Some(initial_bounds(&app, cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some(app.name.clone().into()),
                    appears_transparent: hidden,
                    // Centre the 12pt traffic lights vertically in the strip.
                    traffic_light_position: (app.titlebar == Titlebar::Hidden).then(|| point(px(12.), px((h - 12.) / 2.))),
                }),
                app_id: Some(format!("spa-wrap.{}", app.name)),
                ..Default::default()
            };
            let app = app.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                macos::remember_main_window(window);
                if app.titlebar == Titlebar::None {
                    macos::hide_window_buttons(window);
                }
                Shell::new(app, window, cx)
            })
                .detach_and_log_err(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.activate(true);
        });
}
