//! spa-wrap: open one web app (Outlook, Teams, ...) in its own GPUI window.
//!
//! Usage: spa-wrap [<app name from config> | <https://url>]

extern crate gpui_kit as gpui;

mod config;
mod state;

use config::{AppConfig, Config, Route};
use gpui_kit::*;
use gpui_webview::WebView;
use state::WindowState;
use std::rc::Rc;
use wry::NewWindowResponse;

fn open_external(url: &str) {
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
            .with_new_window_req_handler(move |url, _features| match popup_app.route(&url) {
                // Login popups (window.open to login.microsoftonline.com) need a real window.
                Route::Inside => NewWindowResponse::Allow,
                Route::Browser => {
                    open_external(&url);
                    NewWindowResponse::Deny
                }
                Route::Block => NewWindowResponse::Deny,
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

        cx.new(|cx| {
            // Remember size and position whenever the window moves or resizes.
            cx.observe_window_bounds(window, |this: &mut Self, window, _| this.save_bounds(window))
                .detach();
            Self {
                webview,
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
        div().size_full().child(self.webview.clone())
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
            let options = WindowOptions {
                window_bounds: Some(initial_bounds(&app, cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some(app.name.clone().into()),
                    ..Default::default()
                }),
                app_id: Some(format!("spa-wrap.{}", app.name)),
                ..Default::default()
            };
            let app = app.clone();
            gpui_kit::open_window(options, cx, move |window, cx| Shell::new(app, window, cx))
                .detach_and_log_err(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
        });
}
