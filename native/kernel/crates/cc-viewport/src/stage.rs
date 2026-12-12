//! The stage's answers the page's panels and agent tools ask the viewport module (lane tr-stage): what the JS stage
//! modules answered in the page before, now in Rust. The page's glue is `src/kernel/stage-kernel.js`.
//!
//! - `stage.coplanarConflicts` {objects}: `src/coplanar-depth.js` `coplanarConflicts` (cc-view scene/coplanar_depth.rs).
//! - `stage.effectState` {view?, objects, id, frame}: `src/effects/state.js` `effectStateAt`: one emitter's particles
//!   at a frame (cc-gpu effects.rs `effect_state_in`), in the take of the viewport session's document (its object
//!   tracks, its shot length, 24 fps) with attached emitters riding the session's posed cast (cc-view
//!   scene/attach_history.rs); with no open session, the records alone (the JS answer before the renderer
//!   published its scene: no take, no live rig).
//! - `stage.passFileName` {kind}: `src/render-passes.js` `passFileName` (cc-gpu passes.rs).
//! - `stage.recovery` {view, event, now}: `src/gl-recovery-machine.js` (the lost -> paused -> stuck -> restored
//!   machine), for the viewport's WebGPU device ([`Recovery`]).
//!
//! The byte answers (the depth plate of `src/depth-plate.js`, the environment pictures of `src/stage-hdr-image.js`) are
//! the module's own entry points (`wasm` below): their pictures do not go through JSON.

use cc_doc::json::Value;
use std::cell::RefCell;

pub const METHODS: [&str; 4] = ["stage.coplanarConflicts", "stage.effectState", "stage.passFileName", "stage.recovery"];

/// `GL_RESTORE_WAIT_MS`: how long the page waits for the device to come back before it offers a reload.
pub const GL_RESTORE_WAIT_MS: f64 = 4000.0;

/// `createGlRecovery(...)`: the lost -> paused -> (stuck) -> restored machine of one viewport. Each step answers what
/// the page shows (`status`: "paused", "stuck" or none) and what it reports (`report`: the closed outcome and the
/// wait in ms); the page keeps the timer and sends "stuck" when it runs out.
#[derive(Debug, Default, Clone)]
pub struct Recovery {
	lost_at: Option<f64>,
	timer: bool,
}

/// What one step of [`Recovery`] answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
	/// The notice's new status: Some(None) clears it, None leaves it as it is.
	pub status: Option<Option<&'static str>>,
	/// Start the timer of this many ms (the page's setTimer).
	pub wait_ms: Option<f64>,
	/// The closed outcome and the wait (the page's report).
	pub report: Option<(&'static str, f64)>,
	/// Rebuild the drawing (the page's onRestored).
	pub restored: bool,
}

impl Step {
	fn none() -> Step {
		Step { status: None, wait_ms: None, report: None, restored: false }
	}
}

impl Recovery {
	fn settle(&mut self, outcome: &'static str, now: f64) -> Option<(&'static str, f64)> {
		let at = self.lost_at?;
		self.timer = false;
		self.lost_at = None;
		Some((outcome, now - at))
	}

	/// `lost()`: once per loss, the notice says paused and the timer starts.
	pub fn lost(&mut self, now: f64) -> Step {
		if self.lost_at.is_some() {
			return Step::none();
		}
		self.lost_at = Some(now);
		self.timer = true;
		Step { status: Some(Some("paused")), wait_ms: Some(GL_RESTORE_WAIT_MS), ..Step::none() }
	}

	/// The timer ran out: the notice offers a reload (a timer cleared by a settle never fires).
	pub fn stuck(&mut self) -> Step {
		if !self.timer {
			return Step::none();
		}
		self.timer = false;
		Step { status: Some(Some("stuck")), ..Step::none() }
	}

	/// `restored()`.
	pub fn restored(&mut self, now: f64) -> Step {
		match self.settle("restored", now) {
			Some(report) => Step { status: Some(None), report: Some(report), restored: true, ..Step::none() },
			None => Step::none(),
		}
	}

	/// `reload()`: report first; the page reloads after it whatever this answers.
	pub fn reload(&mut self, now: f64) -> Step {
		Step { report: self.settle("reloaded", now), ..Step::none() }
	}

	/// `left()`: the page went away while the stage was still lost.
	pub fn left(&mut self, now: f64) -> Step {
		Step { report: self.settle("left", now), ..Step::none() }
	}

	/// `isLost()`.
	pub fn is_lost(&self) -> bool {
		self.lost_at.is_some()
	}
}

thread_local! {
	static RECOVERIES: RefCell<Vec<(String, Recovery)>> = const { RefCell::new(Vec::new()) };
}

fn step_value(step: &Step, lost: bool) -> Value {
	let mut fields = vec![("lost", Value::Bool(lost)), ("restored", Value::Bool(step.restored))];
	if let Some(status) = step.status {
		fields.push(("status", status.map_or(Value::Null, Value::str)));
	}
	if let Some(ms) = step.wait_ms {
		fields.push(("waitMs", Value::Num(ms)));
	}
	if let Some((outcome, wait)) = step.report {
		fields.push(("report", Value::obj(vec![("outcome", Value::str(outcome)), ("waitMs", Value::Num(wait))])));
	}
	Value::obj(fields)
}

fn recovery(params: &Value) -> Result<Value, String> {
	let view = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	let event = params.get("event").and_then(Value::as_str).unwrap_or("");
	let now = params.get("now").and_then(Value::as_f64).unwrap_or(0.0);
	RECOVERIES.with(|all| {
		let mut all = all.borrow_mut();
		let i = match all.iter().position(|(k, _)| *k == view) {
			Some(i) => i,
			None => {
				all.push((view.clone(), Recovery::default()));
				all.len() - 1
			}
		};
		let machine = &mut all[i].1;
		let step = match event {
			"lost" => machine.lost(now),
			"stuck" => machine.stuck(),
			"restored" => machine.restored(now),
			"reload" => machine.reload(now),
			"left" => machine.left(now),
			"state" => Step::none(),
			other => return Err(format!("stage.recovery: \"{other}\" is no recovery event")),
		};
		Ok(step_value(&step, machine.is_lost()))
	})
}

/// The take of a document as the picture's effects play it (picture.rs): its shot length, 24 fps, the cast's object
/// tracks.
fn take_of(doc: &Value) -> cc_gpu::effects::Take {
	let scene = cc_gpu::trace::active_scene(doc);
	let frame_count = scene.and_then(|s| s.path(&["shotDocument", "frameCount"])).and_then(Value::as_f64).unwrap_or(360.0);
	cc_gpu::effects::Take { frame_count, fps: 24.0, tracks: Some(cc_gpu::effect_meshes::object_tracks_of(doc)) }
}

/// `effectStateAt(id, frame, objects)` over `objects` (the authored records), in `doc`'s take with its cast posed at
/// `now` (None: no session, no take and no live rig).
pub fn effect_state(objects: &[Value], id: &str, frame: f64, session: Option<(&Value, f64)>) -> Value {
	let Some((doc, now)) = session else {
		let (records, scene) = cc_gpu::effect_meshes::page_scene(objects, cc_gpu::effects::Take::default());
		return cc_gpu::effects::effect_state_in(&records, &scene, id, frame).unwrap_or(Value::Null);
	};
	let stage = cc_gpu::trace::active_scene(doc).and_then(|s| s.get("stage")).cloned().unwrap_or(Value::Null);
	let history = cc_view::scene::attach_history::AttachHistory::new(&stage);
	let live = |at_id: &str, at: f64| cc_view::scene::attach_history::live_world(&history, objects, now, at_id, at);
	let (records, mut scene) = cc_gpu::effect_meshes::page_scene(objects, take_of(doc));
	scene.live = Some(&live);
	cc_gpu::effects::effect_state_in(&records, &scene, id, frame).unwrap_or(Value::Null)
}

/// One `stage.*` request.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"stage.coplanarConflicts" => Ok(cc_view::scene::coplanar_depth::coplanar_conflicts(&[params.get("objects").cloned().unwrap_or(Value::Arr(Vec::new()))])),
		"stage.effectState" => {
			let objects = params.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
			let id = params.get("id").and_then(Value::as_str).unwrap_or("").to_string();
			let frame = params.get("frame").and_then(Value::as_f64).unwrap_or(f64::NAN);
			let view = params.get("view").and_then(Value::as_str).map(str::to_string);
			let opened = view.and_then(|name| cc_view::page::surface::with_view(&name, |s| (s.doc.clone(), s.frame as f64)).ok());
			Ok(effect_state(&objects, &id, frame, opened.as_ref().map(|(d, f)| (d, *f))))
		}
		"stage.passFileName" => cc_gpu::passes::pass_file_name(params.get("kind").and_then(Value::as_str).unwrap_or("")).map(Value::Str),
		"stage.recovery" => recovery(params),
		other => Err(format!("\"{other}\" is not a stage method")),
	}
}

// ---------------------------------------------------------------------------------------------------------------
// stage-hdr-image.js: an environment file's map and analysis, as the import stores them

/// `SRGB_TO_LINEAR`: an 8-bit sRGB value as the half float of its linear light.
fn srgb_to_linear_half(byte: u8) -> u16 {
	let c = byte as f64 / 255.0;
	cc_gpu::hdr::to_half(if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
}

/// What the import keeps of a decoded map: its fitted size, horizon colour and brightest direction.
fn analysis_value(map: &cc_gpu::hdr::HdrMap, horizon: [f64; 3], brightest: [f64; 3]) -> Value {
	let arr = |a: [f64; 3]| Value::Arr(a.iter().map(|v| Value::Num(*v)).collect());
	Value::obj(vec![("width", Value::Num(map.width as f64)), ("height", Value::Num(map.height as f64)), ("horizon", arr(horizon)), ("brightest", arr(brightest))])
}

/// `decodeRadiance(bytes)`: a Radiance file's fitted map, analysed.
pub fn hdr_radiance(bytes: &[u8]) -> Result<Value, String> {
	let (map, horizon, brightest) = cc_gpu::hdr::decode_radiance_map(bytes)?;
	Ok(analysis_value(&map, horizon, brightest))
}

/// `decodePicture`'s part after the browser's decoder: the picture's RGBA bytes (rows top first, already scaled to fit
/// by the page) in linear light, fitted and analysed.
pub fn hdr_picture(width: u32, height: u32, rgba: &[u8]) -> Result<Value, String> {
	if rgba.len() < width as usize * height as usize * 4 {
		return Err("the picture's pixels are fewer than its size".into());
	}
	let one = cc_gpu::hdr::to_half(1.0);
	let data = rgba[..width as usize * height as usize * 4].iter().enumerate().map(|(i, &b)| (if i & 3 == 3 { one } else { srgb_to_linear_half(b) }) as f64).collect();
	let map = cc_gpu::hdr::HdrMap { width, height, data, half: true };
	let (map, horizon, brightest) = cc_gpu::hdr::analyzed_map(&cc_gpu::hdr::fit_map(&map, true, 2048));
	Ok(analysis_value(&map, horizon, brightest))
}

// ---------------------------------------------------------------------------------------------------------------
// depth-plate.js: the plate makers the page holds over an export's frames

thread_local! {
	static PLATES: RefCell<Vec<Option<cc_gpu::passes::DepthPlate>>> = const { RefCell::new(Vec::new()) };
	static COUNTS: RefCell<Vec<Option<Box<[u32; 256]>>>> = const { RefCell::new(Vec::new()) };
}

fn hold<T>(slots: &mut Vec<Option<T>>, value: T) -> u32 {
	match slots.iter().position(Option::is_none) {
		Some(i) => {
			slots[i] = Some(value);
			i as u32
		}
		None => {
			slots.push(Some(value));
			(slots.len() - 1) as u32
		}
	}
}

/// `createDepthPlate(width, height)`: a handle.
pub fn plate_open(width: u32, height: u32) -> u32 {
	PLATES.with(|p| hold(&mut p.borrow_mut(), cc_gpu::passes::DepthPlate::new(width, height)))
}

fn with_plate<T>(handle: u32, f: impl FnOnce(&mut cc_gpu::passes::DepthPlate) -> T) -> Result<T, String> {
	PLATES.with(|p| p.borrow_mut().get_mut(handle as usize).and_then(Option::as_mut).map(f).ok_or_else(|| format!("no depth plate {handle}")))
}

/// `plate.survey(half)`.
pub fn plate_survey(handle: u32, half: &[u16]) -> Result<(), String> {
	with_plate(handle, |p| p.survey(half))
}

/// `plate.settle()`.
pub fn plate_settle(handle: u32) -> Result<(), String> {
	with_plate(handle, |p| p.settle())
}

/// `plate.bytes(half)`.
pub fn plate_bytes(handle: u32, half: &[u16]) -> Result<Vec<u8>, String> {
	with_plate(handle, |p| p.bytes(half))
}

/// Lets a plate go.
pub fn plate_close(handle: u32) {
	PLATES.with(|p| {
		if let Some(slot) = p.borrow_mut().get_mut(handle as usize) {
			*slot = None;
		}
	});
}

/// `depthRangeOverFrames`' counts: a handle.
pub fn counts_open() -> u32 {
	COUNTS.with(|c| hold(&mut c.borrow_mut(), Box::new([0u32; 256])))
}

/// `countDepthGreys(depth, counts)`.
pub fn counts_add(handle: u32, depth: &[u8]) -> Result<(), String> {
	COUNTS.with(|c| c.borrow_mut().get_mut(handle as usize).and_then(Option::as_mut).map(|counts| cc_gpu::passes::count_depth_greys(depth, counts)).ok_or_else(|| format!("no depth counts {handle}")))
}

/// `depthRangeFromCounts(counts, near, DEPTH_RANGE_M, curve)`, letting the counts go: [near, far].
pub fn counts_range(handle: u32, near: f64, curve: &str) -> Result<[f64; 2], String> {
	let counts = COUNTS.with(|c| c.borrow_mut().get_mut(handle as usize).and_then(Option::take)).ok_or_else(|| format!("no depth counts {handle}"))?;
	let (n, f) = cc_gpu::passes::depth_range_from_counts(&counts, near, cc_gpu::passes::DEPTH_RANGE_M, curve);
	Ok([n, f])
}

/// `createDepthSoftener(width, height, DEPTH_SOFTEN_PX * height / 1080)(frame, rgba)`.
pub fn soften(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	cc_gpu::passes::DepthSoftener::new(width, height, cc_gpu::passes::DEPTH_SOFTEN_PX * height as f64 / 1080.0).soften(rgba)
}

#[cfg(target_arch = "wasm32")]
pub mod wasm {
	//! The module's byte entry points for `src/kernel/stage-kernel.js`.
	use wasm_bindgen::prelude::*;

	fn err(e: String) -> JsValue {
		JsValue::from_str(&e)
	}

	#[wasm_bindgen]
	pub fn stage_plate_open(width: u32, height: u32) -> u32 {
		super::plate_open(width, height)
	}
	#[wasm_bindgen]
	pub fn stage_plate_survey(handle: u32, half: &[u16]) -> Result<(), JsValue> {
		super::plate_survey(handle, half).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_plate_settle(handle: u32) -> Result<(), JsValue> {
		super::plate_settle(handle).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_plate_bytes(handle: u32, half: &[u16]) -> Result<Vec<u8>, JsValue> {
		super::plate_bytes(handle, half).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_plate_close(handle: u32) {
		super::plate_close(handle)
	}
	#[wasm_bindgen]
	pub fn stage_counts_open() -> u32 {
		super::counts_open()
	}
	#[wasm_bindgen]
	pub fn stage_counts_add(handle: u32, depth: &[u8]) -> Result<(), JsValue> {
		super::counts_add(handle, depth).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_counts_range(handle: u32, near: f64, curve: &str) -> Result<Vec<f64>, JsValue> {
		super::counts_range(handle, near, curve).map(|r| r.to_vec()).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_soften(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
		super::soften(width, height, rgba)
	}
	#[wasm_bindgen]
	pub fn stage_hdr_radiance(bytes: &[u8]) -> Result<String, JsValue> {
		super::hdr_radiance(bytes).map(|v| v.to_json()).map_err(err)
	}
	#[wasm_bindgen]
	pub fn stage_hdr_picture(width: u32, height: u32, rgba: &[u8]) -> Result<String, JsValue> {
		super::hdr_picture(width, height, rgba).map(|v| v.to_json()).map_err(err)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn the_machine_as_the_js() {
		let mut m = Recovery::default();
		assert_eq!(m.lost(100.0), Step { status: Some(Some("paused")), wait_ms: Some(4000.0), report: None, restored: false });
		assert!(m.is_lost());
		// a second loss while lost does nothing
		assert_eq!(m.lost(200.0), Step::none());
		assert_eq!(m.stuck(), Step { status: Some(Some("stuck")), ..Step::none() });
		assert_eq!(m.restored(1600.0), Step { status: Some(None), report: Some(("restored", 1500.0)), restored: true, wait_ms: None });
		assert!(!m.is_lost());
		// nothing to settle: a restore, a reload or a leave reports nothing
		assert_eq!(m.restored(1700.0), Step::none());
		assert_eq!(m.reload(1800.0).report, None);
		assert_eq!(m.left(1900.0).report, None);
		m.lost(2000.0);
		assert_eq!(m.reload(2500.0).report, Some(("reloaded", 500.0)));
		// a settled loss's timer never fires
		assert_eq!(m.stuck(), Step::none());
		m.lost(3000.0);
		assert_eq!(m.left(3010.0).report, Some(("left", 10.0)));
	}

	#[test]
	fn the_methods_answer() {
		let objects = parse(r#"[{"id":"a","renderer":"cube","x":0,"y":0,"z":0,"scaleY":1.05},{"id":"b","renderer":"cube","x":0.2,"y":0.05,"z":0,"scaleX":0.5,"scaleZ":0.5}]"#).unwrap();
		let pairs = call("stage.coplanarConflicts", &Value::obj(vec![("objects", objects)])).unwrap();
		assert_eq!(pairs.to_json(), r#"[{"a":"a","b":"b","planes":[{"face":"tops","axis":"y","at":1.05}]}]"#);
		assert_eq!(call("stage.passFileName", &parse(r#"{"kind":"depth"}"#).unwrap()).unwrap(), Value::str("blocking-frame-depth.png"));
		assert_eq!(call("stage.passFileName", &parse(r#"{"kind":"beauty"}"#).unwrap()).unwrap_err(), "Unknown render pass: beauty");
		let lost = call("stage.recovery", &parse(r#"{"view":"t","event":"lost","now":5}"#).unwrap()).unwrap();
		assert_eq!(lost.to_json(), r#"{"lost":true,"restored":false,"status":"paused","waitMs":4000}"#);
		let back = call("stage.recovery", &parse(r#"{"view":"t","event":"restored","now":45}"#).unwrap()).unwrap();
		assert_eq!(back.to_json(), r#"{"lost":false,"restored":true,"status":null,"report":{"outcome":"restored","waitMs":40}}"#);
	}

	#[test]
	fn an_effect_state_without_a_session() {
		let objects = parse(r#"[{"id":"fx","renderer":"effect","x":1,"y":0,"z":2,"effect":{"preset":"smoke"}},{"id":"box","renderer":"cube"}]"#).unwrap();
		let objects = objects.as_arr().unwrap();
		assert_eq!(effect_state(objects, "box", 10.0, None), Value::Null);
		let state = effect_state(objects, "fx", 10.4, None);
		assert_eq!(state.get("frame"), Some(&Value::Num(10.0)));
		assert_eq!(state.get("emitter").map(Value::to_json).as_deref(), Some("[1,0,2]"));
	}

	#[test]
	fn a_depth_range_and_a_plate() {
		let h = counts_open();
		let mut depth = vec![0u8; 64 * 64 * 4];
		for (i, px) in depth.chunks_mut(4).enumerate() {
			px[0] = if i % 2 == 0 { 200 } else { 100 };
		}
		counts_add(h, &depth).unwrap();
		let [near, far] = counts_range(h, 0.1, "log").unwrap();
		assert!(near >= 0.1 && far > near);
		assert!(counts_range(h, 0.1, "log").is_err());
		let half = vec![cc_gpu::hdr::to_half(0.5); 8 * 8 * 4];
		let p = plate_open(8, 8);
		plate_survey(p, &half).unwrap();
		plate_settle(p).unwrap();
		assert_eq!(plate_bytes(p, &half).unwrap(), cc_gpu::passes::depth_still(8, 8, &half));
		plate_close(p);
		assert!(plate_settle(p).is_err());
		assert_eq!(soften(2, 1, &[10, 0, 0, 0, 10, 0, 0, 0]), vec![10, 10, 10, 255, 10, 10, 10, 255]);
	}

	#[test]
	fn a_picture_map() {
		let rgba = vec![255u8; 4 * 2 * 4];
		let v = hdr_picture(4, 2, &rgba).unwrap();
		assert_eq!(v.get("width"), Some(&Value::Num(4.0)));
		assert_eq!(v.get("horizon").map(Value::to_json).as_deref(), Some("[1,1,1]"));
		assert!(hdr_picture(4, 2, &rgba[..8]).is_err());
		assert!(hdr_radiance(b"not a radiance file").is_err());
	}
}
