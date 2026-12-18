//! The window, the page in it, and the messages between page and app.
//!
//! Messages (README.md): the page posts `{ "id": n, "method": "<part>.<name>", "params": ... }` as JSON text; the
//! app answers by evaluating `window.__cozyclayAppAnswer(id, ok, value)` in the page (src/kernel/app-host.js).
//! `native.*` goes to `native_pictures::handle`, `stage.*` to the stage, `app.*` is answered here.
//!
//! The page is the system's own web view; the window loads it from the launcher the sidecar started, over a
//! loopback socket inside this machine.

mod stage;
use stage::{Command, WindowStage};
use crate::native_pictures;
use crate::native_stage::Stage;
use crate::sidecar::{app_dir, Sidecar};
#[cfg(target_os = "macos")]
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use wry::{PageLoadEvent, WebView, WebViewBuilder};

const TITLE: &str = "CozyClay";
const DEFAULT_SIZE: (f64, f64) = (1440.0, 900.0);
const MIN_SIZE: (f64, f64) = (900.0, 600.0);

/// What reaches the window's thread from elsewhere.
enum AppEvent {
    /// The launcher is ready, or why it is not.
    Started(Result<Sidecar, String>),
    /// A message the page posted.
    Message(String),
    /// An answer worked out off the window's thread.
    Answer(u64, Result<String, String>),
    /// A menu item was chosen.
    Menu(MenuEvent),
    StageFailed(String),
}

/// Runs the app until its window closes. The process exit code.
pub fn run() -> i32 {
    let resources = match studio_folder() {
        Ok(path) => path,
        Err(why) => {
            eprintln!("cozyclay-app: {why}");
            return 2;
        }
    };

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let saved = WindowPlace::load();
    let mut builder = WindowBuilder::new()
        .with_title(format!("{TITLE} (starting)"))
        .with_min_inner_size(LogicalSize::new(MIN_SIZE.0, MIN_SIZE.1))
        .with_inner_size(LogicalSize::new(saved.as_ref().map_or(DEFAULT_SIZE.0, |p| p.w), saved.as_ref().map_or(DEFAULT_SIZE.1, |p| p.h)))
        .with_maximized(saved.as_ref().is_some_and(|p| p.maximized));
    if let Some(place) = saved.as_ref().filter(|p| p.on_a_screen(&event_loop)) {
        builder = builder.with_position(LogicalPosition::new(place.x, place.y));
    }
    let window = match builder.build(&event_loop) {
        Ok(window) => Arc::new(window),
        Err(e) => {
            eprintln!("cozyclay-app: cannot open the window: {e}");
            return 1;
        }
    };

    let menu = app_menu();
    let quit_id = menu.1.id().clone();
    {
        let proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let _ = proxy.send_event(AppEvent::Menu(event));
        })));
    }

    let stage = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| WindowStage::start(window.clone(), proxy.clone())))
        .unwrap_or_else(|_| {
            eprintln!("cozyclay-app: GPU setup failed, starting the web canvas");
            None
        });

    // The launcher starts off the window's thread; the window is there at once.
    {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(AppEvent::Started(Sidecar::start(&resources)));
        });
    }

    let mut state = Shell { window, proxy, webview: None, child_view: false, sidecar: None, webgpu: Value::Null, menu: Some(menu.0), stage };
    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                if let Some(menu) = state.menu.as_ref() {
                    #[cfg(target_os = "macos")]
                    menu.init_for_nsapp();
                    #[cfg(windows)]
                    {
                        use tao::platform::windows::WindowExtWindows;
                        // SAFETY: the menu and its HWND live together on the window thread.
                        if let Err(e) = unsafe { menu.init_for_hwnd(state.window.hwnd()) } {
                            eprintln!("cozyclay-app: cannot attach the window menu: {e}");
                        }
                    }
                }
            }
            Event::UserEvent(AppEvent::Started(result)) => state.started(result),
            Event::UserEvent(AppEvent::Message(text)) => state.message(&text),
            Event::UserEvent(AppEvent::Answer(id, result)) => state.answer(id, result),
            Event::UserEvent(AppEvent::StageFailed(reason)) => state.stage_failed(&reason),
            Event::UserEvent(AppEvent::Menu(event)) => {
                if event.id == quit_id {
                    state.close();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                state.close();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(size), .. } => {
                if let Some(stage) = state.stage.as_mut() {
                    if let Err(reason) = stage.send(Command::Resize(size.width, size.height)) {
                        state.stage_failed(&reason);
                    }
                }
                state.fit_page();
            }
            Event::RedrawRequested(_) => {
                if let Some(stage) = state.stage.as_mut() {
                    let _ = stage.send(Command::Redraw);
                }
            }
            Event::LoopDestroyed => state.close(),
            _ => {}
        }
    })
}

/// The folder that holds what the npm package ships. Inside the bundle: `Contents/Resources/studio`. Outside
/// (a build run from the repository): `COZYCLAY_APP_STUDIO`, else the repository this binary was built from.
fn studio_folder() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("this program's own path: {e}"))?;
    #[cfg(target_os = "macos")]
    let bundle = exe.parent().and_then(Path::parent).filter(|c| c.ends_with("Contents"));
    #[cfg(windows)]
    let bundle = exe.parent();
    if let Some(contents) = bundle {
        let studio = contents.join("Resources").join("studio");
        if studio.is_dir() {
            return Ok(studio);
        }
    }
    if let Some(path) = std::env::var_os("COZYCLAY_APP_STUDIO") {
        return Ok(PathBuf::from(path));
    }
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    if repository.join("bin").join("cozyclay.mjs").is_file() {
        return Ok(repository);
    }
    Err("no Studio to start: run the bundle, or set COZYCLAY_APP_STUDIO to a built package folder".to_string())
}

/// The menu bar: the app menu with Quit, the edit items text fields need (undo, cut, copy, paste, select all), full
/// screen, and the window items. Returns the menu and the Quit item.
fn app_menu() -> (Menu, MenuItem) {
    #[cfg(target_os = "macos")]
    let quit = MenuItem::new(format!("Quit {TITLE}"), true, Some(Accelerator::new(Modifiers::META, Code::KeyQ)));
    #[cfg(windows)]
    let quit = MenuItem::new("Exit", true, None);
    let about = AboutMetadata { name: Some(TITLE.to_string()), version: Some(env!("CARGO_PKG_VERSION").to_string()), ..Default::default() };
    #[cfg(windows)]
    let app = Submenu::with_items(TITLE, true, &[
        &PredefinedMenuItem::about(None, Some(about)), &PredefinedMenuItem::separator(), &quit,
    ]).expect("app menu");
    #[cfg(target_os = "macos")]
    let app = Submenu::with_items(
        TITLE,
        true,
        &[
            &PredefinedMenuItem::about(None, Some(about)),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &quit,
        ],
    )
    .expect("app menu");
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    )
    .expect("edit menu");
    #[cfg(target_os = "macos")]
    let view = Submenu::with_items("View", true, &[&PredefinedMenuItem::fullscreen(None)]).expect("view menu");
    #[cfg(target_os = "macos")]
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::maximize(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::close_window(None),
            &PredefinedMenuItem::bring_all_to_front(None),
        ],
    )
    .expect("window menu");
    #[cfg(windows)]
    let menu = Menu::with_items(&[&app, &edit]).expect("menu bar");
    #[cfg(target_os = "macos")]
    let menu = Menu::with_items(&[&app, &edit, &view, &window]).expect("menu bar");
    (menu, quit)
}

/// The probe the page runs once loaded: the web view's own answer whether WebGPU is there. Posted back as
/// `app.webgpu` with id 0 (no answer is waited for).
const WEBGPU_PROBE: &str = r#"(async () => {
  const report = { navigatorGpu: typeof navigator.gpu, adapter: false };
  try {
    if (navigator.gpu) {
      const adapter = await navigator.gpu.requestAdapter();
      report.adapter = !!adapter;
      if (adapter && adapter.info) report.info = { vendor: adapter.info.vendor, architecture: adapter.info.architecture, description: adapter.info.description };
    }
  } catch (error) { report.error = String(error); }
  window.ipc.postMessage(JSON.stringify({ id: 0, method: "app.webgpu", params: report }));
})();"#;

struct Shell {
    window: Arc<Window>,
    proxy: EventLoopProxy<AppEvent>,
    webview: Option<WebView>,
    // A child still needs explicit bounds after the surface fails and the page resumes drawing.
    child_view: bool,
    sidecar: Option<Sidecar>,
    /// The web view's own answer about WebGPU, once the page reported it.
    webgpu: Value,
    menu: Option<Menu>,
    stage: Option<WindowStage>,
}

impl Shell {
    fn started(&mut self, result: Result<Sidecar, String>) {
        match result {
            Ok(sidecar) => match self.page(&sidecar).or_else(|error| {
                if self.stage.is_none() {
                    return Err(error);
                }
                self.stage_failed(&error);
                self.page(&sidecar)
            }) {
                Ok(webview) => {
                    self.window.set_title(TITLE);
                    self.child_view = self.stage.is_some();
                    self.webview = Some(webview);
                    self.sidecar = Some(sidecar);
                }
                Err(why) => self.show_failure(&why),
            },
            Err(why) => self.show_failure(&why),
        }
    }

    /// The web view with the Studio's page, carrying the host secret on every request.
    fn page(&self, sidecar: &Sidecar) -> Result<WebView, String> {
        let proxy = self.proxy.clone();
        let loaded = self.proxy.clone();
        let url = sidecar.url();
        let origin = url.strip_suffix("app/").ok_or("unexpected Studio address")?.to_owned();
        let studio = origin.clone();
        let downloads = origin.clone();
        #[cfg(windows)]
        let mut context = wry::WebContext::new(Some(app_dir().join("WebView2")));
        #[cfg(windows)]
        let builder = WebViewBuilder::new_with_web_context(&mut context);
        #[cfg(target_os = "macos")]
        let builder = WebViewBuilder::new();
        let builder = builder
            .with_navigation_handler(move |target| target.starts_with(&origin) || target == "about:blank")
            // WKWebView cancels <a download> without this handler. Preserve the system's
            // Downloads folder, suggested filename and collision handling on both platforms.
            .with_download_started_handler(move |url, _path| {
                let source = url.strip_prefix("blob:").unwrap_or(&url);
                source.starts_with(&downloads) || source.starts_with("data:")
            })
            .with_download_completed_handler(|_, _, ok| {
                if !ok {
                    eprintln!("cozyclay-app: the system could not save the download");
                }
            })
            .with_initialization_script(sidecar.init_script())
            .with_ipc_handler(move |request| {
                if request.uri().to_string().starts_with(&studio) {
                    let _ = proxy.send_event(AppEvent::Message(request.into_body()));
                }
            })
            .with_on_page_load_handler(move |event, _url| {
                if matches!(event, PageLoadEvent::Finished) {
                    let _ = loaded.send_event(AppEvent::Message(r#"{"id":0,"method":"app.probe"}"#.to_string()));
                }
            })
            .with_transparent(self.stage.is_some())
            .with_clipboard(true)
            .with_back_forward_navigation_gestures(false);
        // With the native stage the web view is a child of the window's own view, which holds the stage's surface
        // (Stage::attach), so the stage lies under the page; built as the window's content it would replace that view.
        let built = if self.stage.is_some() { builder.with_bounds(self.page_bounds()).build_as_child(&*self.window) } else { builder.build(&*self.window) };
        let webview = built.map_err(|e| format!("the web view could not be made: {e}"))?;
        let host = url.trim_start_matches("http://").split('/').next().unwrap_or("127.0.0.1").split(':').next().unwrap_or("127.0.0.1").to_string();
        let cookie = wry::cookie::Cookie::build(("cozyclay_host", sidecar.secret().to_string())).domain(host).path("/").http_only(true).build();
        webview.set_cookie(&cookie).map_err(|e| format!("the web view took no cookie: {e}"))?;
        webview.load_url(&url).map_err(|e| format!("the web view cannot load {url}: {e}"))?;
        Ok(webview)
    }

    /// The whole window's inside, where the page lies (a child web view does not follow the window's size itself).
    fn page_bounds(&self) -> wry::Rect {
        let size = self.window.inner_size();
        wry::Rect { position: wry::dpi::PhysicalPosition::new(0, 0).into(), size: wry::dpi::PhysicalSize::new(size.width, size.height).into() }
    }

    /// Keeps a child web view over the whole window after a size change.
    fn fit_page(&self) {
        if self.child_view {
            if let Some(webview) = self.webview.as_ref() {
                let _ = webview.set_bounds(self.page_bounds());
            }
        }
    }

    fn show_failure(&mut self, why: &str) {
        eprintln!("cozyclay-app: {why}");
        self.window.set_title(&format!("{TITLE} (not started)"));
        let html = format!(
            "<!doctype html><meta charset=utf-8><body style=\"font:14px -apple-system,sans-serif;padding:32px;background:#1d1d1f;color:#f5f5f7\"><h2>The Studio did not start</h2><pre style=\"white-space:pre-wrap\">{}</pre></body>",
            why.replace('&', "&amp;").replace('<', "&lt;")
        );
        if let Ok(webview) = WebViewBuilder::new().with_html(html).build(&*self.window) {
            self.webview = Some(webview);
        }
    }

    /// One message of the page.
    fn message(&mut self, text: &str) {
        let parsed: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(_) => return,
        };
        let id = parsed.get("id").and_then(Value::as_u64).unwrap_or(0);
        let method = parsed.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        match method.as_str() {
            "app.probe" => {
                if let Some(webview) = self.webview.as_ref() {
                    let _ = webview.evaluate_script(WEBGPU_PROBE);
                }
            }
            "app.webgpu" => {
                self.webgpu = parsed.get("params").cloned().unwrap_or(Value::Null);
                eprintln!("cozyclay-app: the web view's WebGPU: {}", self.webgpu);
            }
            "app.info" => {
                let info = json!({
                    "appVersion": env!("CARGO_PKG_VERSION"),
                    "studioVersion": self.sidecar.as_ref().map(|s| s.studio_version.clone()),
                    "capabilities": self.sidecar.as_ref().map(|s| s.capabilities.clone()),
                    "webgpu": self.webgpu,
                    "nativeStage": self.stage.is_some(),
                });
                self.answer(id, Ok(info.to_string()));
            }
            m if m.starts_with("native.") => {
                let proxy = self.proxy.clone();
                let request = text.to_string();
                let assets = self.stage.as_ref().filter(|_| matches!(m, "native.still" | "native.video"))
                    .map(WindowStage::snapshot).transpose();
                std::thread::spawn(move || {
                    let answer = std::panic::catch_unwind(move || {
                        let snapshot = match assets? {
                            Some(rx) => rx.recv_timeout(std::time::Duration::from_secs(15))
                                .map_err(|e| format!("could not read the stage assets: {e}"))?,
                            None => Default::default(),
                        };
                        let response = native_pictures::handle(&request, snapshot)
                            .ok_or_else(|| format!("the app has no method {method}"))?;
                        native_answer(&response)
                    }).unwrap_or_else(|_| Err("the app failed to draw the picture".into()));
                    let _ = proxy.send_event(AppEvent::Answer(id, answer));
                });
            }
            "stage.hello" if self.stage.is_none() => self.answer(id, Ok(json!({"on": false}).to_string())),
            m if m.starts_with("stage.") => {
                let repaint = matches!(m, "stage.calls" | "stage.show");
                let answer = self.stage.as_ref().ok_or_else(|| "the native stage is not attached".to_string())
                    .and_then(|stage| stage.send(Command::Message { id, text: text.to_string(), repaint }));
                if let Err(reason) = answer {
                    if self.stage.is_some() {
                        self.stage_failed(&reason);
                    }
                    self.answer(id, Err(reason));
                }
            }
            m => self.answer(id, Err(format!("the app has no method {m}"))),
        }
    }

    fn stage_failed(&mut self, reason: &str) {
        self.stage.take();
        eprintln!("cozyclay-app: the page will draw the stage ({reason})");
        if let Some(webview) = self.webview.as_ref() {
            let _ = webview.evaluate_script(&format!("window.__cozyclayStageFailed?.({})", json!(reason)));
        }
    }

    /// Hands an answer to the page.
    fn answer(&self, id: u64, answer: Result<String, String>) {
        if id == 0 {
            return;
        }
        let Some(webview) = self.webview.as_ref() else { return };
        let _ = webview.evaluate_script(&answer_script(id, answer));
    }

    /// Remembers the window's place and stops the launcher. Safe to call more than once.
    fn close(&mut self) {
        if let Some(mut sidecar) = self.sidecar.take() {
            WindowPlace::of(&self.window).save();
            self.webview.take();
            sidecar.stop();
        }
    }
}

/// The native pictures answer `{ "ok": bool, "value": ... }` (native_pictures.rs); the page is handed the value, or
/// refused with it.
fn native_answer(text: &str) -> Result<String, String> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(mut map)) if map.get("ok").is_some_and(Value::is_boolean) => {
            let value = map.remove("value").unwrap_or(Value::Null);
            if map["ok"] == Value::Bool(true) {
                Ok(value.to_string())
            } else {
                Err(value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string()))
            }
        }
        _ => Err("the native pictures' answer was not { ok, value }".to_string()),
    }
}

/// The script that hands one answer to the page. An answer that is an object with only an `error` text is a
/// refusal; an answer that is not JSON is refused with that reason.
fn answer_script(id: u64, answer: Result<String, String>) -> String {
    let (ok, value) = match answer {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) if map.len() == 1 && map.get("error").is_some_and(Value::is_string) => (false, map["error"].clone()),
            Ok(value) => (true, value),
            Err(_) => (false, Value::String("the app's answer was not JSON".to_string())),
        },
        Err(words) => (false, Value::String(words)),
    };
    // serde_json escapes what would end the script; U+2028 and U+2029 are valid in JS strings since ES2019.
    format!("window.__cozyclayAppAnswer && window.__cozyclayAppAnswer({id}, {ok}, {value});")
}

/// The window's place and size, in logical points, remembered between starts.
#[derive(Debug, PartialEq)]
struct WindowPlace {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    maximized: bool,
}

impl WindowPlace {
    fn file() -> PathBuf {
        app_dir().join("window.json")
    }

    fn load() -> Option<WindowPlace> {
        WindowPlace::parse(&std::fs::read_to_string(WindowPlace::file()).ok()?)
    }

    fn parse(text: &str) -> Option<WindowPlace> {
        let v: Value = serde_json::from_str(text).ok()?;
        let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
        let place = WindowPlace { x: n("x")?, y: n("y")?, w: n("w")?.max(MIN_SIZE.0), h: n("h")?.max(MIN_SIZE.1), maximized: v.get("maximized").and_then(Value::as_bool).unwrap_or(false) };
        Some(place)
    }

    fn of(window: &Window) -> WindowPlace {
        let scale = window.scale_factor();
        let position = window.outer_position().map(|p| p.to_logical::<f64>(scale)).unwrap_or(LogicalPosition::new(0.0, 0.0));
        let size = window.inner_size().to_logical::<f64>(scale);
        WindowPlace { x: position.x, y: position.y, w: size.width, h: size.height, maximized: window.is_maximized() }
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(app_dir());
        let text = json!({ "x": self.x, "y": self.y, "w": self.w, "h": self.h, "maximized": self.maximized }).to_string();
        let _ = std::fs::write(WindowPlace::file(), text);
    }

    /// Whether the window's top left corner is on a screen that is there now.
    fn on_a_screen<T>(&self, target: &tao::event_loop::EventLoopWindowTarget<T>) -> bool {
        target.available_monitors().any(|m| {
            let scale = m.scale_factor();
            let at = m.position().to_logical::<f64>(scale);
            let size = m.size().to_logical::<f64>(scale);
            self.x >= at.x && self.y >= at.y && self.x < at.x + size.width - 40.0 && self.y < at.y + size.height - 40.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_json_literals_in_the_script() {
        assert_eq!(answer_script(3, Ok(r#"{"path":"/tmp/a.mp4"}"#.into())), r#"window.__cozyclayAppAnswer && window.__cozyclayAppAnswer(3, true, {"path":"/tmp/a.mp4"});"#);
        assert_eq!(answer_script(4, Err("no </script> here".into())), r#"window.__cozyclayAppAnswer && window.__cozyclayAppAnswer(4, false, "no </script> here");"#);
    }

    #[test]
    fn an_error_object_is_a_refusal_and_non_json_is_refused() {
        assert!(answer_script(5, Ok(r#"{"error":"no GPU"}"#.into())).contains("(5, false, \"no GPU\")"));
        assert!(answer_script(6, Ok(r#"{"error":"x","more":1}"#.into())).contains("(6, true, "));
        assert!(answer_script(7, Ok("not json".into())).contains("(7, false, \"the app's answer was not JSON\")"));
    }

    #[test]
    fn native_answers_hand_over_their_value() {
        assert_eq!(native_answer(r#"{"ok":true,"value":{"png":"AA"}}"#), Ok(r#"{"png":"AA"}"#.to_string()));
        assert_eq!(native_answer(r#"{"ok":false,"value":"no encoder"}"#), Err("no encoder".to_string()));
        assert!(native_answer("[]").is_err());
        assert!(answer_script(8, native_answer(r#"{"ok":true,"value":{"mp4":"AA","error":"x"}}"#)).contains("(8, true, "));
    }

    #[test]
    fn a_remembered_place_reads_back_and_keeps_the_least_size() {
        let place = WindowPlace::parse(r#"{"x":10,"y":20,"w":300,"h":2000,"maximized":true}"#).unwrap();
        assert_eq!(place, WindowPlace { x: 10.0, y: 20.0, w: MIN_SIZE.0, h: 2000.0, maximized: true });
        assert_eq!(WindowPlace::parse("{}"), None);
        assert_eq!(WindowPlace::parse("not json"), None);
    }
}
