//! The native stage in a window of its own, for development: a saved project shown by the stage the way the app shows
//! it under the page, fed the messages the page sends (src/kernel/app-stage.js): `view.launch` and `view.open` as the
//! page opens its session, then an orbit or a right-button camera turn (--right-drag) and play (the
//! playhead's frame events), each as `stage.calls`, and `stage.show` with the stage rectangle.
//!
//!   COZYCLAY_APP_STAGE=native cargo run --release --example stage-window -- <project file> [--frames N] [--orbit N] [--right-drag] [--ruler]
//!
//! `--ruler` picks two surface points before turning the camera to exercise the full-resolution overlay.
//! `--orbit N`: the first N frames orbit, the rest play (default 300 of 600). At the end it prints `stage.times` (the
//! renderer's own frame times) as one JSON line and closes.
use cc_doc::json::{self, Value};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

#[path = "../src/native_stage.rs"]
mod native_stage;

const VIEW: &str = "main-1";

struct App {
	doc: Value,
	frames: u32,
	orbit: u32,
	right_drag: bool,
	ruler: bool,
	window: Option<Arc<Window>>,
	stage: Option<native_stage::Stage>,
	step: u32,
	at: (f64, f64),
	playhead: u32,
	seq: u64,
	shown: Option<String>,
}

impl App {
	/// One request text of the module's envelope, as the page's view-wasm.js makes it.
	fn request(&mut self, method: &str, params: Value) -> String {
		self.seq += 1;
		Value::obj(vec![("id", Value::num(self.seq as f64)), ("method", Value::str(method)), ("params", params)]).to_json()
	}

	/// The page's forwarding: the request texts as one `stage.calls`.
	fn forward(&mut self, texts: Vec<String>) {
		let items = Value::Arr(texts.into_iter().map(|t| Value::obj(vec![("call", Value::Str(t))])).collect());
		let msg = Value::obj(vec![("id", Value::num(0.0)), ("method", Value::str("stage.calls")), ("params", Value::obj(vec![("items", items)]))]).to_json();
		let answer = self.stage.as_mut().unwrap().handle(&msg).unwrap_or_default();
		if answer.contains("\"error\"") || !answer.contains("\"refused\":0") {
			eprintln!("stage.calls: {answer}");
		}
	}

	/// The page's layout as view-page.js reads it: the window in CSS pixels, the main pane all of it.
	fn setup(&self) -> (Value, [f64; 4]) {
		let w = self.window.as_ref().unwrap();
		let dpr = w.scale_factor();
		let size = w.inner_size().to_logical::<f64>(dpr);
		let (cw, ch) = (size.width, size.height);
		let r = |x: f64, y: f64, w: f64, h: f64| Value::Arr(vec![Value::num(x), Value::num(y), Value::num(w), Value::num(h)]);
		let setup = Value::obj(vec![
			("window", Value::Arr(vec![Value::num(cw), Value::num(ch)])),
			("dpr", Value::num(dpr)),
			("canvas", r(0.0, 0.0, cw, ch)),
			("buffer", Value::Arr(vec![Value::num((cw * dpr).round()), Value::num((ch * dpr).round())])),
			("mainPane", r(0.0, 0.0, cw, ch)),
			("insetPane", Value::Null),
			("lookThroughShot", Value::Bool(false)),
			("frameCount", Value::num(240.0)),
		]);
		(setup, [0.0, 0.0, (cw * dpr).round(), (ch * dpr).round()])
	}

	fn chrome() -> Value {
		Value::obj(vec![("leftColumn", Value::Null), ("rightColumn", Value::Null), ("topbar", Value::Null), ("dock", Value::Null)])
	}

	fn open(&mut self) {
		let (setup, _) = self.setup();
		let scenes = self.doc.get("scenes").cloned().unwrap_or(Value::Null);
		let active = scenes.get("activeSceneId").cloned().unwrap_or(Value::Null);
		let scene = scenes.get("scenes").and_then(Value::as_arr).and_then(|all| all.iter().find(|s| s.get("id") == Some(&active)).or(all.first())).cloned().unwrap_or(Value::Null);
		let cams = Value::obj(vec![("editor", Value::Null), ("active", Value::Null), ("shot", Value::Null), ("plan", Value::Null)]);
		let state = Value::obj(vec![
			("cameras", cams),
			("activeIs", Value::str("editor")),
			("lookThroughShot", Value::Bool(false)),
			("frame", Value::num(0.0)),
			("playing", Value::Bool(false)),
			("selection", Value::Arr(vec![])),
			("handles", Value::Arr(vec![])),
			("charHandles", Value::Arr(vec![])),
			("pathPointIndex", Value::Null),
			("objectPathOwnerId", Value::Null),
			("history", Value::Null),
			("pointerLocked", Value::Bool(false)),
			("cursor", Value::str("")),
			("doc", Value::obj(vec![("activeSceneId", active), ("scene", scene)])),
		]);
		let launch = self.request("view.launch", Value::obj(vec![("figure", Value::str("")), ("page", Value::Null)]));
		let open = self.request("view.open", Value::obj(vec![("view", Value::str(VIEW)), ("setup", setup), ("state", state), ("chrome", App::chrome()), ("planZoom", Value::num(1.0)), ("activeCharacter", Value::Null)]));
		self.forward(vec![launch, open]);
		if self.ruler {
			self.measure();
		}
		self.show();
	}

	fn measure(&mut self) {
		let window = self.window.as_ref().unwrap();
		let size = window.inner_size().to_logical::<f64>(window.scale_factor());
		let mut events = vec![Value::obj(vec![("type", Value::str("tool")), ("name", Value::str("measure")), ("on", Value::Bool(true)), ("pageLabel", Value::Bool(true))])];
		for x in [0.45, 0.55] {
			for (kind, buttons) in [("mousePressed", 1.0), ("mouseReleased", 0.0)] {
				events.push(Value::obj(vec![
					("type", Value::str(kind)), ("button", Value::str("left")), ("buttons", Value::num(buttons)),
					("x", Value::num(size.width * x)), ("y", Value::num(size.height * 0.65)), ("clickCount", Value::num(1.0)),
				]));
			}
		}
		let call = self.request("view.event", Value::obj(vec![("view", Value::str(VIEW)), ("events", Value::Arr(events))]));
		self.forward(vec![call]);
	}

	/// `stage.show` when the stage rectangle changed (the page sends it on a layout change).
	fn show(&mut self) {
		let (_, rect) = self.setup();
		let msg = Value::obj(vec![("method", Value::str("stage.show")), ("params", Value::obj(vec![("view", Value::str(VIEW)), ("rect", Value::Arr(rect.iter().map(|x| Value::num(*x)).collect()))]))]).to_json();
		if self.shown.as_deref() == Some(msg.as_str()) {
			return;
		}
		self.stage.as_mut().unwrap().handle(&msg);
		self.shown = Some(msg);
	}

	/// What the page sends for frame `step`: an orbit's pointer events, then the playhead.
	fn events(&mut self) -> Vec<Value> {
		let (button, held, modifiers) = if self.right_drag { ("right", 2, 0.0) } else { ("left", 1, 1.0) };
		let mouse = |kind: &str, x: f64, y: f64, buttons: u32| {
			let mut e = vec![("type", Value::str(kind)), ("x", Value::num(x)), ("y", Value::num(y)), ("button", Value::str(if kind == "mouseMoved" && buttons == 0 { "none" } else { button })), ("buttons", Value::num(buttons as f64)), ("modifiers", Value::num(modifiers))];
			if kind != "mouseMoved" {
				e.push(("clickCount", Value::num(1.0)));
			}
			Value::obj(e)
		};
		let s = self.step;
		if s < self.orbit {
			let mut out = vec![];
			if s == 0 {
				let (setup, _) = self.setup();
				let w = setup.get("window").and_then(Value::as_arr).map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap())).unwrap();
				self.at = (w.0 / 2.0, w.1 / 2.0);
				out.push(mouse("mousePressed", self.at.0, self.at.1, held));
			}
			self.at.0 += 3.0;
			out.push(mouse("mouseMoved", self.at.0, self.at.1, held));
			if s + 1 == self.orbit {
				out.push(mouse("mouseReleased", self.at.0, self.at.1, 0));
			}
			out
		} else {
			self.playhead = (self.playhead + 1) % 240;
			vec![Value::obj(vec![("type", Value::str("frame")), ("frame", Value::num(self.playhead as f64))])]
		}
	}
}

impl ApplicationHandler for App {
	fn resumed(&mut self, el: &ActiveEventLoop) {
		if self.window.is_some() {
			return;
		}
		let window = Arc::new(el.create_window(Window::default_attributes().with_title("stage").with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0))).expect("a window"));
		let mut stage = native_stage::Stage::attach(window.clone()).expect("the native stage (COZYCLAY_APP_STAGE=native, a GPU surface)");
		let size = window.inner_size();
		stage.resize(size.width, size.height);
		let hello = stage.handle(r#"{"method":"stage.hello","params":null}"#).unwrap_or_default();
		eprintln!("stage.hello: {hello}");
		self.window = Some(window.clone());
		self.stage = Some(stage);
		self.open();
		window.request_redraw();
	}

	fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
		match event {
			WindowEvent::CloseRequested => el.exit(),
			WindowEvent::Resized(size) => {
				if let Some(stage) = self.stage.as_mut() {
					stage.resize(size.width, size.height);
				}
				if self.stage.is_some() {
					let (setup, _) = self.setup();
					let resize = self.request("view.event", Value::obj(vec![("view", Value::str(VIEW)), ("events", Value::Arr(vec![Value::obj(vec![("type", Value::str("resize")), ("setup", setup), ("chrome", App::chrome())])]))]));
					self.forward(vec![resize]);
					self.show();
				}
			}
			WindowEvent::RedrawRequested => {
				if self.step == 20 {
					// the first frames make the pipelines and uploads: the times start after them
					self.stage.as_mut().unwrap().handle(r#"{"method":"stage.times","params":{"reset":true}}"#);
				}
				let events = self.events();
				let call = self.request("view.event", Value::obj(vec![("view", Value::str(VIEW)), ("events", Value::Arr(events)), ("cameraOnly", Value::Bool(true))]));
				self.forward(vec![call]);
				let stage = self.stage.as_mut().unwrap();
				stage.redraw();
				if let Some(reason) = stage.failure() {
					panic!("native stage stopped: {reason}");
				}
				self.step += 1;
				if self.step >= self.frames {
					let times = self.stage.as_mut().unwrap().handle(r#"{"method":"stage.times","params":null}"#).unwrap_or_default();
					println!("{times}");
					el.exit();
					return;
				}
				self.window.as_ref().unwrap().request_redraw();
			}
			_ => {}
		}
	}
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let path = args.first().expect("usage: stage-window <project file> [--frames N] [--orbit N] [--right-drag] [--ruler]");
	let num = |flag: &str, d: u32| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d);
	let doc = json::parse(&std::fs::read_to_string(path).expect("the project file")).expect("the project is JSON");
	let frames = num("--frames", 600);
	let mut app = App { doc, frames, right_drag: args.iter().any(|a| a == "--right-drag"), ruler: args.iter().any(|a| a == "--ruler"), orbit: num("--orbit", frames / 2), window: None, stage: None, step: 0, at: (0.0, 0.0), playhead: 0, seq: 0, shown: None };
	EventLoop::new().expect("an event loop").run_app(&mut app).expect("the window ran");
}
