//! The live stage drawn by the kernel on a surface of the app's window, under the panels.
//!
//! Set `COZYCLAY_APP_STAGE=web` to use the web canvas. The page keeps its viewport session (the cc-viewport module in WASM): it
//! answers every synchronous read of the page as before and stops painting. The page forwards, in order, each
//! state-changing request it makes of that module and every stored file it hands it (`stage.calls`, src/kernel/app-stage.js); a
//! twin of the session here takes them through the same router (`cc_viewport::route`). The kernel is
//! deterministic, so the twin holds the same document, camera, playhead, selection and overlays, and each frame it
//! draws the page's own draw list (`cc_viewport::route::page_list`) with cc-gpu on the window's surface, in the stage
//! rectangle the page reports (`stage.show`). Files and documents cross once; a frame's message is the page's own
//! small request (a playhead, a pointer move). README.md "Native stage" has the messages.
// paths spelled out: examples/stage-window.rs takes this file by its path
#[path = "native_stage/draw.rs"]
mod draw;
#[path = "native_stage/wire.rs"]
mod wire;

use cc_doc::json::Value;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::sync::Arc;
use std::time::Instant;
use wire::Item;

/// The switch: the native stage runs by default unless the user requests `web`.
pub const SWITCH: &str = "COZYCLAY_APP_STAGE";

/// The frame times the stage keeps for `stage.times` (the last ones).
const KEPT_TIMES: usize = 4096;

/// The native stage of one window.
pub struct Stage {
	gpu: draw::Surfaced,
	navigation: cc_viewport::route::Navigation,
	/// the page's session the stage shows, and the stage rectangle in window pixels
	view: Option<String>,
	rect: Option<[f64; 4]>,
	/// frames drawn, their times, the last refusal
	times: Vec<draw::Took>,
	frames: u64,
	failed: Option<String>,
	calls: u64,
	call_bytes: u64,
}

impl Stage {
	/// Makes the stage on `window`. `None`: the native stage is switched off or cannot be made here; the page then
	/// draws the stage itself, as in a browser.
	///
	/// The surface is made on the view `window` names. That view must lie under the page's web view (the shell gives
	/// the stage the window's content view before it adds the web view, or a view of its own below it), and the web
	/// view must not draw an opaque background.
	pub fn attach<W>(window: Arc<W>) -> Option<Stage>
	where
		W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
	{
		if std::env::var(SWITCH).ok().as_deref() == Some("web") {
			return None;
		}
		match Stage::make(window) {
			Ok(stage) => Some(stage),
			Err(e) => {
				eprintln!("cozyclay-app: the native stage cannot be made here ({e}); the page draws the stage");
				None
			}
		}
	}

	fn make<W>(window: Arc<W>) -> Result<Stage, String>
	where
		W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
	{
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::METAL | wgpu::Backends::VULKAN | wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() });
		let surface = instance.create_surface(window).map_err(|e| format!("no surface on the window: {e}"))?;
		cc_viewport::list::bind();
		Ok(Stage { navigation: Default::default(), gpu: draw::Surfaced::new(&instance, surface)?, view: None, rect: None, times: Vec::new(), frames: 0, failed: None, calls: 0, call_bytes: 0 })
	}

	/// One request of the page as JSON text (`{ "method": "stage.<name>", "params": ... }`); the answer as JSON
	/// text (a refusal: `{ "error": words }`). `None`: not a method of this part. After an answer the shell asks the
	/// window for a redraw.
	pub fn handle(&mut self, request: &str) -> Option<String> {
		let (method, params) = match wire::request(request) {
			Ok(r) => r,
			Err(_) => return None,
		};
		if !method.starts_with("stage.") {
			return None;
		}
		let answer = match method.as_str() {
			"stage.hello" => Ok(self.hello()),
			"stage.calls" => self.take(&params),
			"stage.show" => Ok(self.show(&params)),
			"stage.times" => Ok(self.report(params.get("reset").and_then(Value::as_bool).unwrap_or(false))),
			other => Err(format!("no stage method \"{other}\"")),
		};
		// a refusal is answered as `{ "error": words }` (the page's side, app-stage.js, rejects with them)
		Some(wire::answer(answer.unwrap_or_else(|e| Value::obj(vec![("error", Value::str(e))]))))
	}

	/// The window's size in physical pixels changed.
	pub fn resize(&mut self, width: u32, height: u32) {
		self.navigation.clear();
		self.gpu.resize(width, height);
	}

	pub fn failure(&self) -> Option<&str> {
		self.failed.as_deref()
	}

	/// Draws one frame. Called by the shell when the window asks for a redraw.
	pub fn redraw(&mut self) {
		let rect = self.rect.unwrap_or([0.0; 4]);
		let t = Instant::now();
		let listed = match (&self.view, self.rect) {
			(Some(view), Some(_)) => match self.navigation.list(view) {
				Ok((list, _report, frame)) => Some((list, frame)),
				Err(e) => {
					self.failed = Some(e);
					None
				}
			},
			_ => None,
		};
		// Only the 3D colour pass can use a smaller target during camera navigation.
		// A release, blur or edit immediately returns to the document's full pixel size.
		let navigation_dpr = self.view.as_ref().and_then(|view| cc_view::page::surface::with_view(view, |s| {
			let h = &s.handles;
			let camera = s.pressed && s.eye.gesture.is_some() && !s.look_through_shot
				&& h.gizmo_drag.is_none() && h.puck_drag.is_none() && h.stage_drag.is_none();
			if camera { s.setup.dpr } else { 1.0 }
		}).ok()).unwrap_or(1.0);
		let list_ms = t.elapsed().as_secs_f64() * 1000.0;
		match self.gpu.frame(listed.as_ref().map(|(l, f)| (l, *f)), rect, list_ms, navigation_dpr) {
			Ok(None) => (),
			Ok(Some(took)) => {
				if listed.is_some() {
					self.frames += 1;
					if self.times.len() == KEPT_TIMES {
						self.times.remove(0);
					}
					self.times.push(took);
				}
			}
			Err(e) => self.failed = Some(e),
		}
	}

	/// The stage is on: what draws it.
	fn hello(&self) -> Value {
		let info = self.gpu.renderer.gpu.info();
		Value::obj(vec![("on", Value::Bool(true)), ("backend", Value::str(info.backend)), ("name", Value::str(info.name)), ("driver", Value::str(info.driver))])
	}

	/// `stage.calls`: the page's requests and files, in its order, given to the twin session. Answers how many were
	/// taken and the refusals the twin gave (the page's module gave the same ones).
	fn take(&mut self, params: &Value) -> Result<Value, String> {
		let items = wire::items(params)?;
		let mut refused = 0;
		for item in &items {
			if !matches!(item, Item::Call(_)) {
				self.navigation.clear();
			}
			match item {
				Item::Call(text) => {
					self.call_bytes += text.len() as u64;
					if self.navigation.apply(text).is_err() {
						refused += 1;
					}
				}
				Item::Model { id, kind, bytes } => {
					self.call_bytes += bytes.len() as u64;
					if cc_view::scene::sh_assets::put_model(id, kind, bytes).is_err() {
						refused += 1;
					}
				}
				Item::Texels { id, image, width, height, rgba } => {
					self.call_bytes += rgba.len() as u64;
					let held = if *image < 0 { cc_view::scene::sh_assets::put_picture(id, *width, *height, rgba) } else { cc_view::scene::sh_assets::put_model_texels(id, *image as usize, *width, *height, rgba) };
					if !held {
						refused += 1;
					}
				}
				Item::Forget { id } => cc_view::scene::sh_assets::forget(id),
			}
		}
		self.calls += items.len() as u64;
		Ok(Value::obj(vec![("taken", Value::num(items.len() as f64)), ("refused", Value::num(refused as f64))]))
	}

	/// `stage.show { view, rect }`: the session to show and the stage rectangle `[x, y, width, height]` in window
	/// pixels; a null rect hides the stage.
	fn show(&mut self, params: &Value) -> Value {
		if let Some(view) = params.get("view").and_then(Value::as_str) {
			self.view = Some(view.to_string());
		}
		self.rect = wire::rect(params.get("rect"));
		Value::obj(vec![("shown", Value::Bool(self.view.is_some() && self.rect.is_some()))])
	}

	/// `stage.times { reset? }`: the frames drawn and their times (milliseconds: list, submit, the wait for the surface,
	/// and the frame's work in all without that wait).
	fn report(&mut self, reset: bool) -> Value {
		let pick = |f: fn(&draw::Took) -> f64| -> Value {
			let mut v: Vec<f64> = self.times.iter().map(f).collect();
			v.sort_by(f64::total_cmp);
			let n = v.len();
			if n == 0 {
				return Value::Null;
			}
			let mean = v.iter().sum::<f64>() / n as f64;
			Value::obj(vec![("mean", Value::num(mean)), ("median", Value::num(v[n / 2])), ("p95", Value::num(v[(n * 95 / 100).min(n - 1)])), ("max", Value::num(v[n - 1]))])
		};
		let info = self.gpu.renderer.gpu.info();
		let out = Value::obj(vec![
			("frames", Value::num(self.frames as f64)),
			("timed", Value::num(self.times.len() as f64)),
			("list", pick(|t| t.list_ms)),
			("submit", pick(|t| t.submit_ms)),
			("acquire", pick(|t| t.acquire_ms)),
			("total", pick(|t| t.total_ms)),
			("wall", pick(|t| t.total_ms + t.acquire_ms)),
			("scaled", Value::num(self.times.iter().filter(|t| t.scaled).count() as f64)),
			("lastScaled", Value::Bool(self.times.last().is_some_and(|t| t.scaled))),
			("overlayBytes", Value::num(self.times.iter().map(|t| t.overlay_bytes as f64).sum())),
			("calls", Value::num(self.calls as f64)),
			("callBytes", Value::num(self.call_bytes as f64)),
			("size", self.gpu.size().map(|(w, h)| Value::Arr(vec![Value::num(w as f64), Value::num(h as f64)])).unwrap_or(Value::Null)),
			("backend", Value::str(info.backend)),
			("adapter", Value::str(info.name)),
			("failed", self.failed.clone().map(Value::str).unwrap_or(Value::Null)),
		]);
		if reset {
			self.times.clear();
		}
		out
	}
}

#[cfg(test)]
mod tests {
	/// The twin's routing is the page module's: a session opened by the same request text answers the same state.
	#[test]
	fn twin_routing_opens_a_session() {
		let open = r#"{"id":1,"method":"view.open","params":{"view":"t","setup":{"window":[800,600],"dpr":1,"canvas":[0,0,800,600],"buffer":[800,600],"mainPane":[0,0,800,600],"insetPane":null,"lookThroughShot":false,"frameCount":48},"state":{"cameras":{"editor":null,"active":null,"shot":null,"plan":null},"activeIs":"editor","lookThroughShot":false,"frame":0,"playing":false,"selection":[],"handles":[],"charHandles":[],"pathPointIndex":null,"objectPathOwnerId":null,"history":null,"pointerLocked":false,"cursor":"","doc":{"activeSceneId":"s","scene":{"id":"s","name":"s","objects":[]}}},"chrome":{"leftColumn":null,"rightColumn":null,"topbar":null,"dock":null},"planZoom":1,"activeCharacter":null}}"#;
		let answer = cc_viewport::route::call(open);
		assert!(answer.contains("\"ok\":true"), "{answer}");
		let frame = cc_viewport::route::call(r#"{"id":2,"method":"view.event","params":{"view":"t","events":[{"type":"frame","frame":7}]}}"#);
		assert!(frame.contains("\"ok\":true"), "{frame}");
		let (list, _, frame) = cc_viewport::route::page_list("t").expect("the twin's list");
		assert_eq!((frame.shown.width, frame.shown.height), (800, 600));
		assert!(list.items.len() + list.overlays.len() > 0);
		assert!(cc_viewport::route::page_list("none").is_err());
	}
}
