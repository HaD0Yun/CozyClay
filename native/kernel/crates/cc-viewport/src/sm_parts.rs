//! Sculpt mode's part pick and part gizmo in the viewport (lane sm-parts): what sculpt-stage.jsx's `SculptTurntable`
//! did with a left click (pick the part under it, sculpt-pick.js `pickSculptPart`) and what sculpt-part-gizmo.jsx did
//! with the selected part (three.js TransformControls on a proxy in the part's parent frame; the drag moves the drawn
//! meshes by a preview and its release writes one `object.sculpt` edit). The JS at 148f70a2 is the specification;
//! the arithmetic is cc-view `sm_parts` (edit.rs, controls.rs).
//!
//! The page (src/use-sculpt-parts.js) opens the parts on its session (`sculptParts.open`), hands them the props the
//! components took (`sculptParts.sync`: target, recipe, selection, tool), and sends each canvas pointer event before the
//! turntable's orbit sees it (`sculptParts.event`); the answer says whether the orbit takes the event, and carries the
//! part a still click picked (`select`) or the edit a drag finished (`edit`), which the page commits through the
//! panel's `parts.commit` (one `object.sculpt` run, one undo) and reports back (`sculptParts.committed`). While a drag
//! runs (and until its recipe lands) the paint draws the target's parts where the preview has them; the gizmo's
//! handles are drawn over the picture (`decorate`).
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::frame::*;
use cc_view::handles::raycast::{intersect, Geometry, Mesh as RayMesh, Side as RaySide};
use cc_view::handles::sculpt_pick::{pick_sculpt_part, SculptPart};
use cc_view::handles::three::Eye;
use cc_view::page::session::Studio;
use cc_view::scene::three_object::{self as t, M4};
use cc_view::sm_parts::controls::{Event, Mode, Pointer, Proxy, TransformControls};
use cc_view::sm_parts::edit::{self, PartFrame, Preview};
use cc_view::camera::viewport_visible_rect::{Chrome, DomRect};
use cc_view::types::CamState;
use std::cell::RefCell;
use std::rc::Rc;

/// The word the parts' answers carry: only this module writes it.
pub const SIGN: &str = "SM-PARTS-KERNEL";

/// The `sculptParts.*` methods of the page's viewport module.
pub const METHODS: [&str; 6] = ["sculptParts.open", "sculptParts.sync", "sculptParts.event", "sculptParts.committed", "sculptParts.state", "sculptParts.close"];

/// sculpt-stage.jsx `CLICK_SLOP_PX`: a press that travels further than this is an orbit, not a click.
const CLICK_SLOP_PX: f64 = 4.0;
const DEG: f64 = math::PI / 180.0;

/// sculpt-part-gizmo.jsx `dragRef`: a drag running (the meshes follow the preview), or a write held until its recipe
/// lands.
#[derive(Debug, Clone, PartialEq)]
enum Drag {
	None,
	Meshes,
	Held,
}

/// One drawn part of the target (a layer-0 mesh of the target's node carrying a part id): its id, its pick id in the
/// draw, the world of its parent (the sculpt group, `mesh.parent.matrixWorld`), its own local matrix, its instances
/// (a scatter part), its triangles and material side for the pick.
#[derive(Clone)]
struct PartMesh {
	id: String,
	pick: u32,
	world: M4,
	parent_world: M4,
	local: M4,
	instances: Option<Vec<M4>>,
	geometry: Option<Rc<Geometry>>,
	back: bool,
	double: bool,
}

/// The target's drawn parts, cached by what they are made from (the target's record and the playhead).
struct Target {
	key: String,
	parts: Vec<PartMesh>,
}

struct Stage {
	target: Option<String>,
	recipe: Value,
	selected: Option<SculptPart>,
	tool: String,
	controls: TransformControls,
	frame: Option<PartFrame>,
	orbit_enabled: bool,
	/// sculpt-stage.jsx's `down`: where a left press on the canvas was, and whether the gizmo had an axis then.
	down: Option<(f64, f64, bool)>,
	drag: Drag,
	/// The drawn meshes' preview while a drag runs and until its recipe lands (`restore` clears it), with the recipe
	/// text it was made against.
	preview: Option<(Vec<Preview>, String)>,
	shift: bool,
	drawn: Option<Rc<Target>>,
	/// The page's chrome DualRender reads (`sculptParts.event`'s `chrome`).
	chrome: Chrome,
	/// Answers given (for the page's QA hook): events, picks, edits.
	counts: [u64; 3],
}

thread_local! {
	static STAGES: RefCell<Vec<(String, Stage)>> = const { RefCell::new(Vec::new()) };
}

fn num(v: Option<&Value>, d: f64) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(d)
}
fn part_of(v: &Value) -> Option<SculptPart> {
	let id = v.get("partId")?;
	let part_id = match id {
		Value::Str(s) => s.clone(),
		Value::Num(n) => cc_doc::json::Value::Num(*n).to_json(),
		_ => return None,
	};
	Some(SculptPart { part_id, mirrored: v.get("mirrored").and_then(Value::as_bool).unwrap_or(false) })
}
fn part_value(p: &Option<SculptPart>) -> Value {
	match p {
		Some(p) => Value::obj(vec![("partId", Value::str(p.part_id.clone())), ("mirrored", Value::Bool(p.mirrored))]),
		None => Value::Null,
	}
}
/// sculpt-part-gizmo.jsx `MODES[parts?.tool] ?? "translate"`.
fn mode_of(tool: &str) -> Mode {
	match tool {
		"rotate" => Mode::Rotate,
		"scale" => Mode::Scale,
		_ => Mode::Translate,
	}
}
fn f32m(m: &M4) -> Mat4 {
	let mut o = [0f32; 16];
	for (a, b) in o.iter_mut().zip(m) {
		*a = *b as f32;
	}
	o
}

// ------------------------------------------------------------------------------------------------ the target's meshes

fn side_of(m: &Material) -> cc_gpu::frame::Side {
	match m {
		Material::Standard { base, .. }
		| Material::Physical { base, .. }
		| Material::Basic { base, .. }
		| Material::Normal { base, .. }
		| Material::Matcap { base, .. }
		| Material::Line { base, .. }
		| Material::Sprite { base, .. }
		| Material::Program { base, .. } => base.side,
	}
}

type Built = Rc<Result<Vec<cc_shape::group::GroupMesh>, String>>;

thread_local! {
	/// The last group built, by recipe text (one target at a time is open).
	static GROUP: RefCell<Option<(String, Built)>> = const { RefCell::new(None) };
}

/// `buildSculptGroup` of the record's recipe (as list.rs builds it for the paint): the part meshes' own transforms and
/// instances.
fn group(record: Option<&Value>) -> Built {
	let Some(recipe) = record.and_then(|r| r.get("recipe")) else { return Rc::new(Err("no recipe".into())) };
	let key = recipe.to_json();
	if let Some(b) = GROUP.with(|g| g.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, b)| b.clone())) {
		return b;
	}
	let parts = cc_shape::recipe::expand_sculpt_parts(recipe);
	let steps = cc_shape::run::crate_steps();
	let mut warn = vec![];
	let b: Built = Rc::new(match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cc_shape::group::try_build_sculpt_group_with(&parts, &steps, &mut warn))) {
		Ok(Ok(meshes)) => Ok(meshes),
		Ok(Err(e)) => Err(format!("refused: {e}")),
		Err(_) => Err("panicked".to_string()),
	});
	GROUP.with(|g| *g.borrow_mut() = Some((key, b.clone())));
	b
}

/// The target's drawn parts in the session's draw now (`findObjectNodes` + `partMeshes`): the layer-0 meshes the
/// target's record drew, named by their part. Cached by the record's text and the playhead.
fn target_of(s: &Studio, id: Option<&str>, cached: Option<&Rc<Target>>) -> Rc<Target> {
	let Some(id) = id else { return Rc::new(Target { key: String::new(), parts: Vec::new() }) };
	let scene = s.doc.get("scene").unwrap_or(&Value::Null);
	let record = scene.get("objects").and_then(Value::as_arr).and_then(|o| o.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)));
	let key = format!("{} {} {}", s.frame, s.doc.get("activeSceneId").map(Value::to_json).unwrap_or_default(), record.map(Value::to_json).unwrap_or_default());
	if let Some(c) = cached.filter(|c| c.key == key) {
		return c.clone();
	}
	let draw = crate::paint::session_draw(s);
	// the built group's meshes (the same cache the paint binds from): each part mesh's own local transform and instances
	let built = group(record);
	let meshes: Option<&Vec<cc_shape::group::GroupMesh>> = built.as_ref().as_ref().ok();
	let mut parts = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		if info.owner.get("sceneObjectId").and_then(Value::as_str) != Some(id) || info.layers & 1 == 0 || !info.geometry.is_null() || !matches!(info.kind.as_str(), "Mesh" | "InstancedMesh") {
			continue;
		}
		let Some(m) = meshes.and_then(|ms| ms.iter().find(|m| m.name == info.name)) else { continue };
		let local = t::compose(m.position, m.quaternion, m.scale);
		let parent_world = t::mul(&info.world, &t::invert(&local));
		let instances = m.instances.as_ref().map(|ins| {
			(0..ins.count)
				.filter_map(|k| ins.matrix.get(k * 16..k * 16 + 16))
				.map(|e| {
					let mut out = [0.0; 16];
					for (o, v) in out.iter_mut().zip(e) {
						*o = *v as f64;
					}
					out
				})
				.collect()
		});
		let item = &draw.list.items[i];
		let geometry = draw.list.meshes.get(item.mesh.0 as usize).filter(|mesh| matches!(mesh.topology, None | Some(Topology::Triangles)) && !mesh.positions.is_empty()).map(|mesh| {
			let positions: Vec<[f64; 3]> = mesh.positions.iter().map(|q| [q[0] as f64, q[1] as f64, q[2] as f64]).collect();
			let index: Vec<usize> = if mesh.indices.is_empty() { (0..positions.len()).collect() } else { mesh.indices.iter().map(|i| *i as usize).collect() };
			Rc::new(Geometry::new_exact(positions, index))
		});
		let side = item.materials.first().and_then(|m| draw.list.materials.get(m.0 as usize)).map_or(cc_gpu::frame::Side::Front, side_of);
		parts.push(PartMesh {
			id: info.name.clone(),
			pick: item.pick.0,
			world: info.world,
			parent_world,
			local,
			instances,
			geometry,
			back: side == cc_gpu::frame::Side::Back,
			double: side == cc_gpu::frame::Side::Double,
		});
	}
	Rc::new(Target { key, parts })
}

impl Stage {
	fn new() -> Stage {
		Stage {
			target: None,
			recipe: Value::Null,
			selected: None,
			tool: "move".into(),
			controls: TransformControls::new(),
			frame: None,
			orbit_enabled: true,
			down: None,
			drag: Drag::None,
			preview: None,
			shift: false,
			drawn: None,
			chrome: Chrome::default(),
			counts: [0; 3],
		}
	}

	/// The camera the main pane is drawn and picked through in the JS (cc-view sm_parts/view.rs).
	fn camera(&self, s: &Studio) -> CamState {
		cc_view::sm_parts::view::dual_render_camera(&s.eye.cam, &s.setup, &self.chrome)
	}

	fn target(&mut self, s: &Studio) -> Rc<Target> {
		let t = target_of(s, self.target.as_deref(), self.drawn.as_ref());
		self.drawn = Some(t.clone());
		t
	}

	/// The mesh's local matrix now: the drag's preview (`decompose`, then the scale set to the size ratio) or its own.
	fn local_of(&self, p: &PartMesh) -> M4 {
		if let Some(entry) = self.preview.as_ref().and_then(|(v, _)| v.iter().find(|e| e.id == p.id)) {
			let (pos, q, _s) = t::decompose(&entry.matrix);
			return t::compose(pos, q, entry.ratio);
		}
		p.local
	}
	fn world_of(&self, p: &PartMesh) -> M4 {
		if self.preview.is_none() {
			return p.world;
		}
		t::mul(&p.parent_world, &self.local_of(p))
	}

	/// `restore()`: the meshes back where the recipe has them, the drag forgotten.
	fn restore(&mut self) {
		self.preview = None;
		self.drag = Drag::None;
	}

	/// A render: the gizmo's useFrame (between drags the proxy follows the part where it is drawn now), then the
	/// controls' layout from the camera of the main pane.
	fn render(&mut self, s: &Studio, target: &Target) {
		if let Some(frame) = &self.frame {
			if self.controls.object.is_some() && !self.controls.dragging && self.drag == Drag::None {
				if let Some(mesh) = target.parts.iter().find(|p| p.id == frame.mesh_id) {
					let base = edit::part_parent_world(&mesh.parent_world, frame);
					let r = frame.rotation;
					let q = t::q_from_euler([r[0] * DEG, r[1] * DEG, r[2] * DEG], t::Order::Xyz);
					self.controls.object = Some(Proxy { parent_world: base, position: frame.position, quaternion: q, scale: [1.0, 1.0, 1.0] });
				}
			}
		}
		self.controls.update(&self.camera(s));
	}

	/// `editNow()`: the edit the proxy's place makes now (Shift makes a scale uniform first, on the proxy itself).
	fn edit_now(&mut self) -> Option<Value> {
		let mut proxy = self.controls.object?;
		if self.controls.mode == Mode::Scale && self.shift {
			proxy.scale = edit::uniform_scale(proxy.scale);
			self.controls.object = Some(proxy);
		}
		let local = edit::part_local_of(proxy.position, proxy.quaternion, proxy.scale);
		edit::sculpt_part_edit(&self.recipe, self.selected.as_ref(), &local)
	}

	/// The frame changed (a recipe or selection landed): the held write ends, a drag it interrupted is put back, the
	/// controls attach to the proxy or detach.
	fn reframe(&mut self) {
		self.frame = edit::sculpt_part_frame(&self.recipe, self.selected.as_ref());
		if self.drag == Drag::Held {
			self.drag = Drag::None;
			self.preview = None;
		}
		if self.drag == Drag::Meshes {
			self.restore();
			self.orbit_enabled = true;
		}
		if self.frame.is_none() {
			self.controls.detach();
		} else {
			// `attach(rig.proxy)`: the same proxy, where it was (the next render puts it on the part)
			let proxy = self.controls.object.unwrap_or(Proxy { parent_world: t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]), position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.0, 1.0] });
			self.controls.attach(proxy);
		}
	}

	/// sculpt-pick.js `pickSculptPart(pickRay, nodes)` with the ray through the main pane at (`x`, `y`): the nearest
	/// hit among the target's part meshes (each instance of a scatter part on its own), as the part it names.
	fn pick(&self, s: &Studio, target: &Target, x: f64, y: f64, pane: [f64; 4]) -> Option<SculptPart> {
		let eye = Eye::of(&self.camera(s));
		let ray = eye.ray([((x - pane[0]) / pane[2]) * 2.0 - 1.0, -((y - pane[1]) / pane[3]) * 2.0 + 1.0]);
		let mut meshes = Vec::new();
		let mut tags = Vec::new();
		for p in &target.parts {
			let Some(geometry) = &p.geometry else { continue };
			// BackSide: the triangle wound the other way, culled (Mesh.raycast)
			let geometry = if p.back {
				let mut flipped = (**geometry).clone();
				for tri in flipped.index.chunks_mut(3) {
					tri.swap(0, 2);
				}
				Rc::new(flipped)
			} else {
				geometry.clone()
			};
			let side = if p.double { RaySide::Double } else { RaySide::Front };
			let world = self.world_of(p);
			match &p.instances {
				Some(list) => {
					for m in list {
						meshes.push(RayMesh { geometry: geometry.clone(), world: t::mul(&world, m), layers: 1, side, key: p.id.clone() });
						tags.push(p.id.clone());
					}
				}
				None => {
					meshes.push(RayMesh { geometry, world, layers: 1, side, key: p.id.clone() });
					tags.push(p.id.clone());
				}
			}
		}
		let hits = intersect(&ray, &meshes, 1);
		let hit_tags: Vec<Option<Value>> = hits.iter().map(|h| Some(Value::str(tags[h.mesh].clone()))).collect();
		pick_sculpt_part(&hit_tags)
	}
}

fn with_stage<T>(name: &str, f: impl FnOnce(&mut Stage) -> T) -> Result<T, String> {
	STAGES.with(|p| p.borrow_mut().iter_mut().find(|(k, _)| k == name).map(|(_, v)| f(v))).ok_or_else(|| format!("Sculpt mode's parts are not open on \"{name}\" (sculptParts.open)"))
}

fn state(st: &Stage) -> Value {
	Value::obj(vec![
		("open", Value::Bool(true)),
		("sign", Value::str(SIGN)),
		("target", st.target.clone().map(Value::Str).unwrap_or(Value::Null)),
		("selected", part_value(&st.selected)),
		("tool", Value::str(st.tool.clone())),
		("mode", Value::str(st.controls.mode.name())),
		("attached", Value::Bool(st.controls.object.is_some() && st.frame.is_some())),
		("axis", st.controls.axis.map(Value::str).unwrap_or(Value::Null)),
		("dragging", Value::Bool(st.controls.dragging)),
		("orbitEnabled", Value::Bool(st.orbit_enabled)),
		("held", Value::Bool(st.drag == Drag::Held)),
		("previewing", Value::Bool(st.preview.is_some())),
		("events", Value::Num(st.counts[0] as f64)),
		("picks", Value::Num(st.counts[1] as f64)),
		("edits", Value::Num(st.counts[2] as f64)),
		// where the gizmo stands and its size factor's inputs, as the last render laid them out
		("gizmo", Value::obj(vec![("worldPosition", Value::Arr(st.controls.world_position.iter().map(|v| Value::Num(*v)).collect())), ("cameraPosition", Value::Arr(st.controls.camera_position.iter().map(|v| Value::Num(*v)).collect())), ("fov", Value::Num(st.controls.camera_fov)), ("projection", st.controls.camera.as_ref().map_or(Value::Null, |e| Value::Arr(e.projection.iter().map(|v| Value::Num(*v)).collect())))])),
	])
}

/// The props of `sculptParts.open` / `sculptParts.sync`: { target, recipe, selected, tool }; a key left out keeps its
/// value. A recipe or a selection is a new gizmo frame (sculpt-part-gizmo.jsx's `frame` effect).
fn take_props(st: &mut Stage, params: &Value) {
	let mut reframe = false;
	if let Some(v) = params.get("target") {
		st.target = v.as_str().map(str::to_string);
	}
	if let Some(v) = params.get("recipe") {
		st.recipe = v.clone();
		reframe = true;
	}
	if let Some(v) = params.get("selected") {
		st.selected = part_of(v);
		reframe = true;
	}
	if let Some(c) = params.get("chrome").filter(|c| !c.is_null()) {
		let rect = |k: &str| c.get(k).and_then(Value::as_arr).filter(|a| a.len() == 4).map(|a| DomRect::from_rect([0, 1, 2, 3].map(|i| a[i].as_f64().unwrap_or(0.0))));
		st.chrome = Chrome { left_column: rect("leftColumn"), right_column: rect("rightColumn"), topbar: rect("topbar"), dock: rect("dock") };
	}
	if let Some(v) = params.get("tool") {
		st.tool = v.as_str().unwrap_or("move").to_string();
		st.controls.set_mode(mode_of(&st.tool));
	}
	if reframe {
		st.reframe();
	}
}

/// One `sculptParts.*` request on the session `view`, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	match method {
		"sculptParts.open" => {
			cc_view::page::surface::with_view(&name, |_| ())?;
			let mut st = Stage::new();
			take_props(&mut st, params);
			let out = state(&st);
			STAGES.with(|p| {
				let mut p = p.borrow_mut();
				p.retain(|(k, _)| *k != name);
				p.push((name.clone(), st));
			});
			Ok(out)
		}
		"sculptParts.sync" => with_stage(&name, |st| {
			take_props(st, params);
			state(st)
		}),
		// one canvas event: { event: { type, button, clientX, clientY, pointerType, onCanvas }, pane, shift }
		"sculptParts.event" => {
			let e = params.get("event").cloned().unwrap_or(Value::Null);
			let pane = params.get("pane").and_then(Value::as_arr).map(|a| [0, 1, 2, 3].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0))).unwrap_or([0.0; 4]);
			let shift = params.get("shift").and_then(Value::as_bool);
			cc_view::page::surface::with_view(&name, |s| {
				with_stage(&name, |st| {
					if let Some(sh) = shift {
						st.shift = sh;
					}
					take_props(st, &Value::obj(params.get("chrome").map(|c| vec![("chrome", c.clone())]).unwrap_or_default()));
					let target = st.target(s);
					// the render between this event and the last
					st.render(s, &target);
					event(st, s, &target, &e, pane)
				})
			})?
		}
		// the page's commit of the edit a drag finished: { ok }
		"sculptParts.committed" => with_stage(&name, |st| {
			if params.get("ok").and_then(Value::as_bool) == Some(true) {
				st.drag = Drag::Held;
			} else {
				st.restore();
			}
			state(st)
		}),
		"sculptParts.state" => with_stage(&name, |st| state(st)).or_else(|_| Ok(Value::obj(vec![("open", Value::Bool(false))]))),
		"sculptParts.close" => {
			let closed = STAGES.with(|p| {
				let mut p = p.borrow_mut();
				let had = p.iter().position(|(k, _)| *k == name);
				had.map(|i| p.remove(i)).is_some()
			});
			Ok(Value::obj(vec![("closed", Value::Bool(closed))]))
		}
		_ => Err(format!("\"{method}\" is not a Sculpt parts method")),
	}
}

/// The listeners in the page's order. A press: the gizmo's capture press (a hovered handle turns the orbit off),
/// the orbit's own press (it takes the press when it is on), TransformControls' press (hover, then the drag's start;
/// `dragging-changed` turns the orbit off), the pick's press. A move: the orbit (when on), TransformControls' hover
/// (mouse and pen) and move. A release: TransformControls' release (the drag's end writes the edit), the gizmo's
/// window release (the orbit back on), the pick's window release (a still click picks; a miss clears unless the
/// press was on a handle). The wheel reaches the orbit when it is on.
fn event(st: &mut Stage, s: &Studio, target: &Target, e: &Value, pane: [f64; 4]) -> Value {
	st.counts[0] += 1;
	let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
	let button = num(e.get("button"), -1.0) as i32;
	let (x, y) = (num(e.get("clientX"), 0.0), num(e.get("clientY"), 0.0));
	let on_canvas = e.get("onCanvas").and_then(Value::as_bool).unwrap_or(true);
	let hovering = matches!(e.get("pointerType").and_then(Value::as_str), Some("mouse") | Some("pen"));
	// `_getPointer`: the main pane's rect, as the sculpt camera spans it
	let pointer = Pointer { x: ((x - pane[0]) / pane[2]) * 2.0 - 1.0, y: -((y - pane[1]) / pane[3]) * 2.0 + 1.0, button };
	let mut out: Vec<(&str, Value)> = Vec::new();
	let mut events = Vec::new();
	let mut orbit = true;
	let mut capture = false;
	match ty {
		"pointerdown" if on_canvas => {
			if st.controls.axis.is_some() {
				st.orbit_enabled = false;
			}
			orbit = st.orbit_enabled;
			// onPointerDown: the pointer captured, the hover, the press
			capture = true;
			st.controls.pointer_hover(&pointer);
			st.controls.pointer_down(&pointer, &mut events);
			st.down = if button == 0 { Some((x, y, st.controls.axis.is_some())) } else { None };
		}
		"pointermove" if on_canvas => {
			orbit = st.orbit_enabled;
			if hovering {
				st.controls.pointer_hover(&pointer);
			}
			st.controls.pointer_move(&pointer, &mut events);
		}
		"pointerup" => {
			if on_canvas {
				st.controls.pointer_up(&pointer, &mut events);
			}
		}
		"wheel" => orbit = st.orbit_enabled,
		_ => {}
	}
	for ev in &events {
		match ev {
			Event::DraggingChanged(on) => st.orbit_enabled = !on,
			Event::MouseDown => st.drag = Drag::Meshes,
			Event::ObjectChange => {
				if st.drag == Drag::Meshes {
					let now = st.edit_now();
					let text = st.recipe.to_json();
					st.preview = Some((edit::preview_sculpt_parts(&st.recipe, now.as_ref()), text));
				}
			}
			Event::MouseUp => {
				if st.drag == Drag::Meshes {
					match st.edit_now() {
						// the page commits it (`sculptParts.committed` says whether it held)
						Some(edit) => {
							st.counts[2] += 1;
							out.push(("edit", edit));
						}
						None => st.restore(),
					}
				}
			}
		}
	}
	if ty == "pointerup" {
		// the gizmo's window release
		if !st.controls.dragging {
			st.orbit_enabled = true;
		}
		// the pick's window release
		if let Some((sx, sy, on_handle)) = st.down.take() {
			if (x - sx).hypot(y - sy) <= CLICK_SLOP_PX && pane[2] >= 2.0 && pane[3] >= 2.0 {
				let hit = st.pick(s, target, x, y, pane);
				if hit.is_some() || !on_handle {
					st.counts[1] += 1;
					out.push(("select", part_value(&hit)));
				}
			}
		}
	}
	out.push(("orbit", Value::Bool(orbit)));
	out.push(("capture", Value::Bool(capture)));
	out.push(("stage", state(st)));
	Value::obj(out)
}

// ------------------------------------------------------------------------------------------------ the picture

/// The parts open on `name` in the picture `list` of the session `s`: while a drag runs (and until its recipe
/// lands) the target's part items stand where the preview has them; the gizmo's handles go over everything (depth
/// test off, render order Infinity, the viewport only).
pub fn decorate(name: &str, s: &Studio, list: &mut DrawList) {
	STAGES.with(|p| {
		let mut p = p.borrow_mut();
		let Some((_, st)) = p.iter_mut().find(|(k, _)| k == name) else { return };
		let target = st.target(s);
		st.render(s, &target);
		// the preview, only over the recipe it was made against (the rebuilt sculpt replaces it)
		let current = st.target.as_deref().and_then(|id| s.doc.get("scene").and_then(|sc| sc.get("objects")).and_then(Value::as_arr).and_then(|o| o.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)))).and_then(|r| r.get("recipe")).map(Value::to_json);
		if st.preview.as_ref().is_some_and(|(_, text)| Some(text) == current.as_ref()) {
			for part in &target.parts {
				let world = st.world_of(part);
				let before: Vec<Mat4> = match &part.instances {
					Some(v) => v.iter().map(|m| f32m(&t::mul(&part.world, m))).collect(),
					None => vec![f32m(&part.world)],
				};
				let after: Vec<Mat4> = match &part.instances {
					Some(v) => v.iter().map(|m| f32m(&t::mul(&world, m))).collect(),
					None => vec![f32m(&world)],
				};
				// the part's items: its pick id, in order, standing where the draw had them
				let mut k = 0;
				for item in list.items.iter_mut() {
					if k >= before.len() {
						break;
					}
					if item.pick.0 == part.pick && item.transform.iter().zip(&before[k]).all(|(a, b)| (a - b).abs() <= 1e-4 * b.abs().max(1.0)) {
						item.transform = after[k];
						k += 1;
					}
				}
			}
		}
		for h in st.controls.drawn() {
			let g = &h.geometry;
			let positions = g.positions.iter().map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]).collect();
			let indices = g.index.iter().map(|i| *i as u32).collect();
			list.meshes.push(cc_gpu::frame::Mesh { positions, indices, topology: Some(if h.line { Topology::LineStrip } else { Topology::Triangles }), ..Default::default() });
			let mesh = MeshId(list.meshes.len() as u32 - 1);
			let base = MaterialBase { opacity: h.shown.opacity as f32, transparent: true, side: cc_gpu::frame::Side::Front, blend: Blend::Normal, depth_test: false, depth_write: false, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: false, fog: false };
			let c = t::color_hex(h.shown.color);
			let color = [c[0] as f32, c[1] as f32, c[2] as f32];
			list.materials.push(if h.line { Material::Line { base, color, width: 1.0 } } else { Material::Basic { base, color, map: None } });
			let material = MaterialId(list.materials.len() as u32 - 1);
			list.items.push(Item { mesh, transform: f32m(&h.world()), materials: vec![material], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: i32::MAX, layer: Layer::ViewOnly });
		}
	});
}
