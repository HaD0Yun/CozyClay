//! Sculpt mode's turntable picture in the page (lane sm-picture): while the page's Sculpt mode is open on a session,
//! the main pane draws the stage of cc-view's scene/sculpt_stage_picture.rs in place of the session's picture: the
//! target's items of the session's draw alone, bound as the session's picture binds them (list.rs), the turntable's
//! lights, floor, ring and lump, the flash and the selected part's outline, through the session's camera (the
//! turntable's, lane page-modes) framed as the session's picture.
//!
//! The page (src/use-sculpt-picture.js, the stage component's picture hook) opens it with the props
//! `SculptTurntable` took and keeps them in step (`sculptPicture.sync`); the paint (web.rs) asks [`stage_list`].
use crate::list::{gpu_list, Report};
use crate::paint::{framed, Frame};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, PickId};
use cc_view::handles::sculpt_pick::SculptPart;
use cc_view::camera::viewport_visible_rect::Chrome;
use cc_view::page::session::Studio;
use cc_view::types::ViewCams;
use cc_view::scene::sculpt_stage_picture::{self as sp, Flash, FlashIds, Framing, Stage};
use std::cell::RefCell;

/// The word the stage's answers and paints carry: only this module writes it.
pub const SIGN: &str = "SM-PICTURE-KERNEL";

/// The page module's methods of this stage.
pub const METHODS: [&str; 4] = ["sculptPicture.open", "sculptPicture.sync", "sculptPicture.state", "sculptPicture.close"];

struct Open {
	stage: Stage,
	/// The chrome over the canvas (`readChrome()`), for DualRender's visible view offset.
	chrome: Chrome,
	/// The viewport canvas's rect `[x, y, width, height]` (the chrome's `canvas`), when the page gives it.
	canvas: Option<[f64; 4]>,
	/// What the last paint drew (for the state's readers).
	last: Value,
	/// The last `changedParts.nonce` taken (a flash starts on a new one).
	nonce: Option<String>,
	/// Paints drawn as the stage.
	paints: u32,
}

thread_local! {
	static STAGES: RefCell<Vec<(String, Open)>> = const { RefCell::new(Vec::new()) };
}

fn v3(v: Option<&Value>) -> Option<[f64; 3]> {
	let a = v?.as_arr()?;
	Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

/// The props of `open` / `sync`: { target, light, busy, framing: { target, floorY, radius }, selected: { partId,
/// mirrored } | null, selectColor, changedParts: { nonce, ids } | null, chrome: { leftColumn, rightColumn, topbar,
/// dock, canvas }, now }; a key left out keeps its value.
fn take(o: &mut Open, p: &Value) {
	if let Some(c) = p.get("chrome").filter(|c| !c.is_null()) {
		o.chrome = cc_view::page::slots::input::chrome_of(Some(c));
		o.canvas = c.get("canvas").and_then(Value::as_arr).filter(|a| a.len() == 4).map(|a| [0, 1, 2, 3].map(|i| a[i].as_f64().unwrap_or(0.0)));
	}
	let st = &mut o.stage;
	if let Some(v) = p.get("now").and_then(Value::as_f64) {
		st.now = v;
	}
	if let Some(v) = p.get("target") {
		st.target = v.as_str().map(str::to_string);
	}
	if let Some(v) = p.get("light").and_then(Value::as_bool) {
		st.light = v;
	}
	if let Some(v) = p.get("busy").and_then(Value::as_bool) {
		st.busy = v;
	}
	if let Some(f) = p.get("framing").filter(|f| !f.is_null()) {
		st.framing = Framing { target: v3(f.get("target")).unwrap_or(st.framing.target), floor_y: f.get("floorY").and_then(Value::as_f64).unwrap_or(st.framing.floor_y), radius: f.get("radius").and_then(Value::as_f64).unwrap_or(st.framing.radius) };
	}
	if let Some(v) = p.get("selected") {
		st.selected = v.get("partId").and_then(Value::as_str).map(|id| SculptPart { part_id: id.to_string(), mirrored: v.get("mirrored").and_then(Value::as_bool).unwrap_or(false) });
	}
	// the framing of the render that mounted the stage (the first frame's), once per open
	if let (None, Some(v)) = (st.first_radius, p.get("mountRadius").and_then(Value::as_f64)) {
		st.first_radius = Some(v);
	}
	if let Some(v) = p.get("selectColor").and_then(Value::as_str) {
		st.select_css = v.to_string();
	}
	if let Some(c) = p.get("changedParts").filter(|c| !c.is_null()) {
		// `if (!changedParts?.nonce || changedParts.nonce === flashRef.current.nonce) return`
		let nonce = c.get("nonce").filter(|n| !matches!(n, Value::Null | Value::Bool(false)) && n.as_str() != Some("") && n.as_f64() != Some(0.0)).map(Value::to_json);
		if nonce.is_some() && nonce != o.nonce {
			let ids = match c.get("ids") {
				Some(Value::Str(s)) if s == "all" => FlashIds::All,
				Some(Value::Arr(a)) => FlashIds::Some(a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()),
				_ => FlashIds::Some(Vec::new()),
			};
			o.nonce = nonce;
			st.flash = Some(Flash { started: st.now, ids });
		}
	}
}

fn state(o: &Open) -> Value {
	let st = &o.stage;
	Value::obj(vec![
		("open", Value::Bool(true)),
		("sign", Value::str(SIGN)),
		("target", st.target.clone().map(Value::Str).unwrap_or(Value::Null)),
		("selected", st.selected.as_ref().map(|s| Value::obj(vec![("partId", Value::str(s.part_id.clone())), ("mirrored", Value::Bool(s.mirrored))])).unwrap_or(Value::Null)),
		("light", Value::Bool(st.light)),
		("framing", Value::obj(vec![("target", Value::Arr(st.framing.target.iter().map(|v| Value::Num(*v)).collect())), ("floorY", Value::Num(st.framing.floor_y)), ("radius", Value::Num(st.framing.radius))])),
		("shadowHalf", Value::Num(sp::shadow_half(st))),
		("selectColor", Value::str(st.select_css.clone())),
		("busy", Value::Bool(st.busy)),
		("flashing", Value::Bool(st.flash.is_some())),
		("animating", Value::Bool(sp::animating(st))),
		("paints", Value::Num(o.paints as f64)),
		("last", o.last.clone()),
		("chrome", Value::Arr([&o.chrome.left_column, &o.chrome.right_column, &o.chrome.topbar, &o.chrome.dock].iter().map(|r| r.as_ref().map_or(Value::Null, |r| Value::Arr(vec![Value::Num(r.left), Value::Num(r.top), Value::Num(r.width), Value::Num(r.height)]))).collect())),
	])
}

fn with_open<T>(name: &str, f: impl FnOnce(&mut Open) -> T) -> Result<T, String> {
	STAGES.with(|p| p.borrow_mut().iter_mut().find(|(k, _)| k == name).map(|(_, v)| f(v))).ok_or_else(|| format!("Sculpt mode's picture is not open on \"{name}\" (sculptPicture.open)"))
}

/// One `sculptPicture.*` request on the session `view`, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	match method {
		"sculptPicture.open" => {
			cc_view::page::surface::with_view(&name, |_| ())?;
			let mut o = Open { stage: Stage { target: None, light: false, busy: false, framing: Framing::default(), selected: None, select_css: String::new(), flash: None, now: 0.0, first_radius: None }, chrome: Chrome::default(), canvas: None, last: Value::Null, nonce: None, paints: 0 };
			take(&mut o, params);
			let out = state(&o);
			STAGES.with(|p| {
				let mut p = p.borrow_mut();
				p.retain(|(k, _)| *k != name);
				p.push((name.clone(), o));
			});
			Ok(out)
		}
		"sculptPicture.sync" => with_open(&name, |o| {
			take(o, params);
			state(o)
		}),
		"sculptPicture.state" => with_open(&name, |o| state(o)).or_else(|_| Ok(Value::obj(vec![("open", Value::Bool(false))]))),
		"sculptPicture.close" => {
			let closed = STAGES.with(|p| {
				let mut p = p.borrow_mut();
				let at = p.iter().position(|(k, _)| *k == name);
				at.map(|i| p.remove(i)).is_some()
			});
			Ok(Value::obj(vec![("closed", Value::Bool(closed))]))
		}
		_ => Err(format!("\"{method}\" is not a Sculpt picture method")),
	}
}

/// The draw list of the stage open on `name` (None when none is open there), framed as the session's picture.
pub fn stage_list(name: &str, s: &Studio) -> Option<(DrawList, Report, Frame)> {
	STAGES.with(|p| {
		let mut p = p.borrow_mut();
		let o = &mut p.iter_mut().find(|(k, _)| k == name)?.1;
		o.paints += 1;
		let (list, report, frame, owners) = picture(&mut o.stage, o.canvas, &o.chrome, s);
		o.last = Value::obj(vec![
			("objects", Value::Arr(owners)),
			("items", Value::Num(list.items.len() as f64)),
			("lights", Value::Num(list.lights.len() as f64)),
			("environment", Value::Bool(list.look.environment.is_some())),
			("exposure", Value::Num(list.look.exposure as f64)),
			("toneMapping", Value::str(format!("{:?}", list.look.tone_mapping))),
			("frame", Value::Arr(vec![Value::Num(frame.drawn.width as f64), Value::Num(frame.drawn.height as f64), Value::Num(frame.x as f64), Value::Num(frame.y as f64)])),
		]);
		Some((list, report, frame))
	})
}

fn picture(st: &mut Stage, canvas: Option<[f64; 4]>, chrome: &Chrome, s: &Studio) -> (DrawList, Report, Frame, Vec<Value>) {
	st.first_radius.get_or_insert(st.framing.radius);
	// the session's draw (paint.rs session_draw) through the editor slot's camera as DualRender leaves it
	let editor = sp::main_pane_camera(&s.eye.cam, &s.setup, canvas, chrome);
	let cams = ViewCams { editor: editor.clone(), shot: s.shot_camera(), look_through_shot: s.look_through_shot };
	// StageAtmosphere follows the UI theme (the sky, fog and environment of a themed stage): the stage's own theme
	let mut show = s.show();
	show.light_theme = st.light;
	let draw = cc_view::scene::draw_at(&s.doc, s.frame, &cams, &s.setup, &show);
	let keep = sp::isolated_items(&draw, st.target.as_deref());
	let mut only = sp::isolate(&draw, &keep);
	let mut owners = Vec::new();
	for info in &only.info {
		if let Some(id) = info.owner.get("sceneObjectId") {
			if !owners.contains(id) { owners.push(id.clone()); }
		}
	}
	// each kept item marked by its place, so the bound items (a scatter part's instances become items of their own)
	// say which draw item they came from; the marks are put back after binding
	let picks: Vec<(PickId, u32)> = only.list.items.iter().map(|i| (i.pick, i.pick_sub)).collect();
	for (n, item) in only.list.items.iter_mut().enumerate() {
		item.pick = PickId(n as u32 + 1);
	}
	let (mut list, report) = gpu_list(&only, s.doc.get("scene").unwrap_or(&Value::Null));
	let mut parts: Vec<(usize, String)> = Vec::new();
	for (i, item) in list.items.iter_mut().enumerate() {
		let Some(n) = (item.pick.0 as usize).checked_sub(1).filter(|n| *n < picks.len()) else { continue };
		let info = &only.info[n];
		// a sculpt part's mesh (cc-view's stand-in for the shape group's mesh) carries its part id as its name
		if info.geometry.is_null() && matches!(info.kind.as_str(), "Mesh" | "InstancedMesh") {
			parts.push((i, info.name.clone()));
		}
		(item.pick, item.pick_sub) = picks[n];
	}
	list.lights.clear();
	list.overlays.clear();
	sp::flash(&mut list, &parts, st);
	if st.flash.as_ref().is_some_and(|f| sp::flash_ended(f, st.now)) {
		st.flash = None;
	}
	sp::outline(&mut list, &parts, st);
	sp::furniture(&mut list, st);
	// stage-finish.js applySurfaceLook on every lit standard material of the set each render (the turntable's floor and
	// lump too): the finish look's surface layer as the finish pass's params, as the picture's list carries it
	// (picture.rs), for the look the session's passes name (finish_look::passes: the view setting's default)
	if let Some(look) = cc_gpu::composite::look_for(None, cc_view::scene::finish_look::TOON_DEFAULT).and_then(cc_gpu::finish::finish_look) {
		for pass in list.look.passes.iter_mut().filter(|p| p.program == "stage-finish.js" && !p.params.iter().any(|(k, _)| k.starts_with("surface."))) {
			pass.params.extend(crate::picture::surface_params(&look.surface));
		}
	}
	let cam = if s.look_through_shot { s.shot_camera() } else { editor };
	let frame = framed(&mut list, &cam, &s.setup);
	(list, report, frame, owners)
}
