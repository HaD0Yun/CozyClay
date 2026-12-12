//! The Studio's plan: the Top View the Studio agent reads (`src/plan-diagram.js`, verify_result visual "plan",
//! capture_plan_png): a 2D data diagram drawn from the scene's records, not a render. Lane plan (round 024h), a port
//! one to one: `plan_diagram_layout` is `planDiagramLayout` (the world -> pixel transform and the list of
//! primitives: grid, footprints, cast circles with facing, every shot camera's wedge, the current shot's action
//! line, the blocked sight lines), `draw_plan_diagram` is `drawPlanDiagram` (the primitives painted on a canvas,
//! canvas.rs).
//!
//! The page hands it the editor state; the kernel hands it the same records of the document's active scene: the
//! stored objects and cast, the shots, the frame, and the camera the frame is seen through (the shot camera at the
//! frame, picture.rs `export_camera`, as the page's live shot camera under the playhead).
//!
//! The occluder rows (a subject of the current shot hidden from its camera, and by what) are answered with the
//! page's `ports` as plan_occlusion.rs ports them: the subjects' posed bounds and the props' drawn solids.
//!
//! The objects are read as the page holds them after opening the document in the one field the page measures again
//! that the plan reads (`as_loaded`: a text record's footprint).
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_view::camera::cuts::shot_at_frame;
use cc_view::camera::framing::{is_effectively_hidden, shot_subjects};

use super::canvas::{paint, Align, Canvas, P};

/// `PLAN_DIAGRAM`.
pub const MARGIN_M: f64 = 1.5;
pub const MAX_SPAN_M: f64 = 30.0;
pub const MIN_SPAN_M: f64 = 6.0;
pub const CHARACTER_RADIUS_M: f64 = 0.3;
pub const FRUSTUM_M: f64 = 3.0;
pub const DEFAULT_FOV_DEG: f64 = 40.0;
const GROUP_HUES: [&str; 6] = ["#c9a46a", "#a8c47a", "#d39a8c", "#8fb7c9", "#c0a0d0", "#d6c06a"];
/// studio-geometry-facts.js `GEOMETRY_FACTS_LIMITS.subjects`, `ON_AXIS_M`, `EPS`.
const SUBJECTS_LIMIT: usize = 24;
const ON_AXIS_M: f64 = 0.05;
const EPS: f64 = 1e-9;

/// `Math.round(v * 1000) / 1000 + 0`.
fn round(v: f64) -> f64 {
	m::round(v * 1000.0) / 1000.0 + 0.0
}

/// A point on the floor (x, z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
	pub x: f64,
	pub z: f64,
}

fn flat(x: f64, z: f64) -> Flat {
	Flat { x: round(x), z: round(z) }
}

/// JS `Number(v)` for a record's field as arithmetic reads it: undefined is NaN, null 0, a boolean 0 or 1, a text
/// its number.
pub(super) fn js_num(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		Some(_) => f64::NAN,
	}
}
/// `v ?? fallback` read as a number.
pub(super) fn or(v: Option<&Value>, fallback: f64) -> f64 {
	match v {
		None | Some(Value::Null) => fallback,
		some => js_num(some),
	}
}
pub(super) fn field(v: &Value, key: &str) -> f64 {
	js_num(v.get(key))
}
/// JS `String(v)` of a label value.
fn js_string(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Num(n)) => cc_doc::json::fmt_number(*n),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Null) => "null".into(),
		Some(other) => other.to_json(),
	}
}
pub(super) fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
/// `a === b` for the ids the diagram compares.
pub(super) fn strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(Value::Num(x)), Some(Value::Num(y))) => x == y,
		(Some(Value::Str(x)), Some(Value::Str(y))) => x == y,
		(Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
		(Some(Value::Null), Some(Value::Null)) => true,
		_ => false,
	}
}
/// `Math.min(...xs)` / `Math.max(...xs)`: NaN when any is.
fn js_min(xs: &[f64]) -> f64 {
	xs.iter().fold(f64::INFINITY, |a, &b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) })
}
fn js_max(xs: &[f64]) -> f64 {
	xs.iter().fold(f64::NEG_INFINITY, |a, &b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) })
}
/// `Math.max(a, b)` / `Math.min(a, b)`.
fn max2(a: f64, b: f64) -> f64 {
	js_max(&[a, b])
}
fn min2(a: f64, b: f64) -> f64 {
	js_min(&[a, b])
}

/// What the diagram is drawn from (capturePlanPng's state).
pub struct State<'a> {
	pub frame: f64,
	pub objects: &'a [Value],
	pub characters: &'a [Value],
	pub shots: &'a [Value],
	/// The camera the frame is seen through: position and a point it looks at.
	pub camera: Option<([f64; 3], [f64; 3])>,
	/// The page's `ports` (the occluder rows); none draws no occluder row, as the JS without `ports`.
	pub ports: Option<super::plan_occlusion::Ports<'a>>,
}

/// The options capturePlanPng passes (its `ports` ride on the state).
pub struct Options {
	pub width: u32,
	pub height: u32,
	pub current_shot_id: Option<Value>,
	pub aspect: f64,
	/// characterName's label of the look rig (`FIGURE_LABEL`).
	pub figure_label: String,
	/// Keep the canvas's call log (the measure's records drawn).
	pub log: bool,
}

/// One primitive of the diagram.
#[derive(Clone, Debug)]
pub enum Prim {
	Grid { min_x: f64, max_x: f64, min_z: f64, max_z: f64 },
	Object { id: Value, label: Value, center: Flat, corners: [Flat; 4], group_id: Option<Value>, fill: &'static str },
	Character { id: Value, label: String, x: f64, z: f64, radius: f64, facing: Flat },
	Camera { shot_id: Value, label: String, current: bool, position: Flat, look_at: Flat, half_fov_rad: f64, frustum: [Flat; 2], camera_side: Option<&'static str> },
	ActionLine { shot_id: Value, subject_ids: [Value; 2], a: Flat, b: Flat, distance_m: f64, camera_side: Option<&'static str> },
	Occluder { shot_id: Value, subject_id: Value, by_object_id: Value, corners: Vec<Flat>, from: Flat, to: Flat },
}

/// `view`: the floor rectangle the picture shows.
#[derive(Clone, Copy, Debug)]
pub struct ViewBox {
	pub min_x: f64,
	pub max_x: f64,
	pub min_z: f64,
	pub max_z: f64,
}

pub struct Layout {
	pub width: u32,
	pub height: u32,
	/// rounded, as the layout returns it
	pub scale: f64,
	/// the one toPixel uses
	pub raw_scale: f64,
	pub view: ViewBox,
	pub current_shot_id: Option<Value>,
	pub primitives: Vec<Prim>,
}

impl Layout {
	/// `toPixel`: +X to the right, +Z down the image.
	pub fn to_pixel(&self, x: f64, z: f64) -> P {
		[(x - self.view.min_x) * self.raw_scale, (z - self.view.min_z) * self.raw_scale]
	}
}

fn group_root<'a>(object: &'a Value, objects: &'a [Value]) -> &'a Value {
	let mut node = object;
	let mut guard = 0;
	while truthy(node.get("parent")) && guard < 64 {
		let Some(parent) = objects.iter().find(|o| strict_eq(o.get("id"), node.get("parent"))) else { break };
		node = parent;
		guard += 1;
	}
	node
}

/// Footprint corners in world x/z: width*scaleX by depth*scaleZ, turned by rot (yaw deg, 0 = +Z, positive toward +X).
fn footprint_corners(o: &Value) -> [Flat; 4] {
	let fp = o.get("footprint");
	let w = or(fp.and_then(|f| f.get("width")), 0.0) * or(o.get("scaleX"), 1.0) / 2.0;
	let d = or(fp.and_then(|f| f.get("depth")), 0.0) * or(o.get("scaleZ"), 1.0) / 2.0;
	let yaw = or(o.get("rot"), 0.0) * m::PI / 180.0;
	let (c, s) = (m::cos(yaw), m::sin(yaw));
	let (ox, oz) = (field(o, "x"), field(o, "z"));
	[[-w, -d], [w, -d], [w, d], [-w, d]].map(|[lx, lz]| flat(ox + lx * c + lz * s, oz - lx * s + lz * c))
}

/// character-name.js `characterName`.
pub fn character_name(c: &Value, figure_label: &str) -> String {
	let subject = c.get("subject").and_then(Value::as_str).map(str::trim).unwrap_or("");
	if !subject.is_empty() {
		return subject.to_string();
	}
	let id = c.get("id").and_then(Value::as_str).unwrap_or("");
	let label = match c.get("model").and_then(Value::as_str) {
		Some("y-bot-tpose") => "Y Bot (old)".to_string(),
		Some("x-bot-tpose") => figure_label.to_string(),
		Some("proxy-figure") => "Capsule figure".to_string(),
		_ => match c.path(&["rigImport", "name"]) {
			None | Some(Value::Null) => "Character".to_string(),
			v => js_string(v),
		},
	};
	let short = id.strip_prefix("char-").or_else(|| id.strip_prefix("character-")).unwrap_or(id);
	format!("{label} {short}").trim().to_string()
}

/// character-name.js `FIGURE_LABEL` for the look the page draws rig figures in (figure.js `FIGURE`).
pub fn figure_label(figure: Option<&str>) -> String {
	match figure {
		Some("cube") => "Cube figure".into(),
		None | Some("") | Some("block") => "Block figure".into(),
		_ => "Rig figure".into(),
	}
}

/// studio-geometry-facts.js `sideOfAxis`.
fn side_of_axis(a: &Value, b: &Value, p: [f64; 3]) -> Option<&'static str> {
	let (ax, az) = (field(b, "x") - field(a, "x"), field(b, "z") - field(a, "z"));
	let length = m::hypot(ax, az);
	if length < EPS {
		return None;
	}
	let offset = (az * (p[0] - field(a, "x")) - ax * (p[2] - field(a, "z"))) / length;
	// SIDE_LABEL
	Some(if offset.abs() < ON_AXIS_M { "on-axis" } else if offset > 0.0 { "L" } else { "R" })
}

fn by_id(p: &&Value, q: &&Value) -> std::cmp::Ordering {
	let (a, b) = (js_string(p.get("id")), js_string(q.get("id")));
	a.encode_utf16().cmp(b.encode_utf16())
}

fn visible_characters<'a>(state: &State<'a>) -> Vec<&'a Value> {
	state.characters.iter().filter(|c| !is_effectively_hidden(c, state.objects, state.characters)).collect()
}

/// `primarySubjects(ids, cameraPosition, state)`.
fn primary_subjects<'a>(ids: &[Value], state: &State<'a>) -> Vec<&'a Value> {
	let mut subjects = if !ids.is_empty() {
		let shot = Value::obj(vec![("subjectIds", Value::Arr(ids.to_vec()))]);
		shot_subjects(Some(&shot), state.characters, None, state.objects)
	} else {
		visible_characters(state)
	};
	subjects.truncate(SUBJECTS_LIMIT);
	subjects.sort_by(by_id);
	subjects
}

/// `axisSubjects(ids, cameraPosition, state)`.
fn axis_subjects<'a>(ids: &[Value], camera: [f64; 3], state: &State<'a>) -> Vec<&'a Value> {
	let mut subjects = primary_subjects(ids, state);
	let mut rest: Vec<&Value> = visible_characters(state).into_iter().filter(|e| !subjects.iter().any(|s| std::ptr::eq(*s, *e))).collect();
	let near = |e: &Value| m::hypot(field(e, "x") - camera[0], field(e, "z") - camera[2]);
	let cmp = |p: &&Value, q: &&Value| {
		let d = near(p) - near(q);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	};
	if ids.is_empty() {
		subjects.sort_by(cmp);
	}
	rest.sort_by(cmp);
	subjects.extend(rest);
	subjects.truncate(2);
	subjects.sort_by(by_id);
	subjects
}

fn xyz(v: Option<&Value>) -> [f64; 3] {
	match v {
		Some(p) => [field(p, "x"), field(p, "y"), field(p, "z")],
		None => [f64::NAN; 3],
	}
}

/// `shotCamera(shot, state)`: the live camera for the shot under the playhead, else the shot's first camera key.
fn shot_camera(shot: &Value, state: &State) -> Option<([f64; 3], [f64; 3])> {
	if let Some(cam) = state.camera {
		if shot_at_frame(state.shots, state.frame).is_some_and(|s| strict_eq(s.get("id"), shot.get("id"))) {
			return Some(cam);
		}
	}
	let framing = shot.path(&["cameraKeys"]).and_then(Value::as_arr).and_then(|k| k.first()).and_then(|k| k.get("framing")).filter(|f| !f.is_null())?;
	let pos = xyz(framing.get("pos"));
	let (yaw, pitch) = (field(framing, "yaw"), field(framing, "pitch"));
	Some((pos, [pos[0] - m::sin(yaw) * m::cos(pitch), pos[1] + m::sin(pitch), pos[2] - m::cos(yaw) * m::cos(pitch)]))
}

/// `planDiagramLayout(state, options)`.
pub fn plan_diagram_layout(state: &State, options: &Options) -> Layout {
	let (width, height) = (options.width, options.height);
	let visible = |e: &Value| !is_effectively_hidden(e, state.objects, state.characters);
	let characters: Vec<&Value> = state.characters.iter().filter(|c| visible(c)).collect();
	// A carried prop's numbers are local to the bone it rides, so it has no floor spot of its own.
	let objects: Vec<&Value> = state.objects.iter().filter(|o| visible(o) && !truthy(o.get("attach"))).collect();
	let mut shots: Vec<&Value> = state.shots.iter().collect();
	shots.sort_by(|a, b| {
		let d = field(a, "startFrame") - field(b, "startFrame");
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let sorted: Vec<Value> = shots.iter().map(|s| (*s).clone()).collect();
	let current_id: Option<Value> = match &options.current_shot_id {
		Some(id) if !id.is_null() => Some(id.clone()),
		_ => shot_at_frame(&sorted, if state.frame.is_nan() { 0.0 } else { state.frame }).and_then(|s| s.get("id").cloned()).filter(|v| !v.is_null()),
	};
	let mut primitives: Vec<Prim> = Vec::new();

	// Largest footprints first, so a ground plane never covers the props standing on it.
	let area = |o: &Value| {
		let fp = o.get("footprint");
		or(fp.and_then(|f| f.get("width")), 0.0) * or(o.get("scaleX"), 1.0) * or(fp.and_then(|f| f.get("depth")), 0.0) * or(o.get("scaleZ"), 1.0)
	};
	let mut by_area = objects.clone();
	by_area.sort_by(|p, q| {
		let d = area(q) - area(p);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	for o in by_area {
		let root = group_root(o, state.objects);
		let grouped = !std::ptr::eq(root, o) || state.objects.iter().any(|child| strict_eq(child.get("parent"), o.get("id")));
		let fill = if grouped {
			let sum: u32 = root.get("id").and_then(Value::as_str).unwrap_or("").chars().map(|ch| {
				let mut buf = [0u16; 2];
				ch.encode_utf16(&mut buf)[0] as u32
			}).sum();
			GROUP_HUES[(sum % GROUP_HUES.len() as u32) as usize]
		} else {
			"#d8c39a"
		};
		let label = if truthy(o.get("name")) { o.get("name").cloned().unwrap_or(Value::Null) } else { o.get("id").cloned().unwrap_or(Value::Null) };
		primitives.push(Prim::Object {
			id: o.get("id").cloned().unwrap_or(Value::Null),
			label,
			center: flat(field(o, "x"), field(o, "z")),
			corners: footprint_corners(o),
			group_id: grouped.then(|| root.get("id").cloned().unwrap_or(Value::Null)),
			fill,
		});
	}
	for c in &characters {
		let yaw = or(c.get("rot"), 0.0) * m::PI / 180.0;
		primitives.push(Prim::Character {
			id: c.get("id").cloned().unwrap_or(Value::Null),
			label: character_name(c, &options.figure_label),
			x: round(field(c, "x")),
			z: round(field(c, "z")),
			radius: CHARACTER_RADIUS_M,
			facing: flat(m::sin(yaw), m::cos(yaw)),
		});
	}
	for (index, shot) in shots.iter().enumerate() {
		let Some((position, look_at)) = shot_camera(shot, state) else { continue };
		let fov_deg = match shot.path(&["cameraKeys"]).and_then(Value::as_arr).and_then(|k| k.first()).and_then(|k| k.path(&["framing", "fovDeg"])) {
			None | Some(Value::Null) => DEFAULT_FOV_DEG,
			v => js_num(v),
		};
		let half_fov = m::atan(m::tan(fov_deg * m::PI / 360.0) * options.aspect);
		let heading = m::atan2(look_at[0] - position[0], look_at[2] - position[2]);
		let edge = |angle: f64| flat(position[0] + m::sin(angle) * FRUSTUM_M, position[2] + m::cos(angle) * FRUSTUM_M);
		let current = match (&current_id, shot.get("id")) {
			(Some(c), id) => strict_eq(Some(c), id),
			(None, None) => false,
			(None, Some(id)) => id.is_null(),
		};
		let mut camera_side = None;
		let mut line = None;
		if current {
			let ids: Vec<Value> = shot.get("subjectIds").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
			let pair = axis_subjects(&ids, position, state);
			if pair.len() == 2 {
				camera_side = side_of_axis(pair[0], pair[1], position);
				line = Some(Prim::ActionLine {
					shot_id: shot.get("id").cloned().unwrap_or(Value::Null),
					subject_ids: [pair[0].get("id").cloned().unwrap_or(Value::Null), pair[1].get("id").cloned().unwrap_or(Value::Null)],
					a: flat(field(pair[0], "x"), field(pair[0], "z")),
					b: flat(field(pair[1], "x"), field(pair[1], "z")),
					distance_m: round(m::hypot(field(pair[1], "x") - field(pair[0], "x"), field(pair[1], "z") - field(pair[0], "z"))),
					camera_side,
				});
			}
		}
		primitives.push(Prim::Camera {
			shot_id: shot.get("id").cloned().unwrap_or(Value::Null),
			label: format!("S{}", index + 1),
			current,
			position: flat(position[0], position[2]),
			look_at: flat(look_at[0], look_at[2]),
			half_fov_rad: round(half_fov),
			frustum: [edge(heading - half_fov), edge(heading + half_fov)],
			camera_side,
		});
		primitives.extend(line);
		if !current {
			continue;
		}
		let Some(ports) = state.ports.as_ref() else { continue };
		let ids: Vec<Value> = shot.get("subjectIds").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		for subject in primary_subjects(&ids, state) {
			let Some(b) = ports.entity_world_bounds(subject, state) else { continue };
			for hit in ports.occluders(subject, position, state, &b) {
				let blocker = state.objects.iter().find(|o| strict_eq(o.get("id"), Some(&hit.by_object_id)));
				let corners = match blocker {
					Some(o) if !truthy(o.get("attach")) => footprint_corners(o).to_vec(),
					_ => Vec::new(),
				};
				primitives.push(Prim::Occluder {
					shot_id: shot.get("id").cloned().unwrap_or(Value::Null),
					subject_id: hit.subject_id,
					by_object_id: hit.by_object_id,
					corners,
					from: flat(position[0], position[2]),
					to: flat((b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0),
				});
			}
		}
	}

	// Fit everything visible plus a margin, keep the output aspect, cap the span.
	// A capped view centres on the cast and cameras, so the action stays in frame.
	let bbox = |points: &[Flat]| -> Option<(Flat, Flat)> {
		if points.is_empty() {
			return None;
		}
		let xs: Vec<f64> = points.iter().map(|p| p.x).collect();
		let zs: Vec<f64> = points.iter().map(|p| p.z).collect();
		Some((Flat { x: js_min(&xs), z: js_min(&zs) }, Flat { x: js_max(&xs), z: js_max(&zs) }))
	};
	let action_points: Vec<Flat> = primitives.iter().flat_map(|p| match p {
		Prim::Character { x, z, .. } => vec![Flat { x: *x, z: *z }],
		Prim::Camera { position, .. } => vec![*position],
		_ => vec![],
	}).collect();
	let all_points: Vec<Flat> = primitives.iter().flat_map(|p| match p {
		Prim::Object { center, corners, .. } => std::iter::once(*center).chain(corners.iter().copied()).collect::<Vec<_>>(),
		Prim::Character { x, z, .. } => vec![Flat { x: *x, z: *z }],
		Prim::Camera { position, .. } => vec![*position],
		_ => vec![],
	}).collect();
	let action = bbox(&action_points);
	let (min, max) = bbox(&all_points).unwrap_or((Flat { x: 0.0, z: 0.0 }, Flat { x: 0.0, z: 0.0 }));
	let pixel_aspect = width as f64 / height as f64;
	let mut span_x = max.x - min.x + 2.0 * MARGIN_M;
	let mut span_z = max.z - min.z + 2.0 * MARGIN_M;
	span_z = max2(span_z, MIN_SPAN_M);
	if span_x / span_z < pixel_aspect {
		span_x = span_z * pixel_aspect;
	} else {
		span_z = span_x / pixel_aspect;
	}
	let cap = min2(1.0, MAX_SPAN_M / max2(span_x, span_z));
	span_x *= cap;
	span_z *= cap;
	let (fmin, fmax) = match action {
		Some(a) if cap < 1.0 => a,
		_ => (min, max),
	};
	let centre = Flat { x: (fmin.x + fmax.x) / 2.0, z: (fmin.z + fmax.z) / 2.0 };
	let scale = width as f64 / span_x;
	let view = ViewBox { min_x: centre.x - span_x / 2.0, max_x: centre.x + span_x / 2.0, min_z: centre.z - span_z / 2.0, max_z: centre.z + span_z / 2.0 };
	primitives.insert(0, Prim::Grid { min_x: round(view.min_x), max_x: round(view.max_x), min_z: round(view.min_z), max_z: round(view.max_z) });
	Layout { width, height, scale: round(scale), raw_scale: scale, view, current_shot_id: current_id, primitives }
}

fn flat_value(p: &Flat) -> Value {
	Value::obj(vec![("x", Value::Num(p.x)), ("z", Value::Num(p.z))])
}
fn side_value(s: Option<&'static str>) -> Value {
	s.map(Value::str).unwrap_or(Value::Null)
}

impl Prim {
	/// The primitive as the JS layout holds it.
	pub fn to_value(&self) -> Value {
		match self {
			Prim::Grid { min_x, max_x, min_z, max_z } => Value::obj(vec![("kind", Value::str("grid")), ("stepM", Value::Num(1.0)), ("labelStepM", Value::Num(2.0)), ("minX", Value::Num(*min_x)), ("maxX", Value::Num(*max_x)), ("minZ", Value::Num(*min_z)), ("maxZ", Value::Num(*max_z))]),
			Prim::Object { id, label, center, corners, group_id, fill } => Value::obj(vec![
				("kind", Value::str("object")),
				("id", id.clone()),
				("label", label.clone()),
				("center", flat_value(center)),
				("corners", Value::Arr(corners.iter().map(flat_value).collect())),
				("groupId", group_id.clone().unwrap_or(Value::Null)),
				("fill", Value::str(*fill)),
			]),
			Prim::Character { id, label, x, z, radius, facing } => Value::obj(vec![("kind", Value::str("character")), ("id", id.clone()), ("label", Value::str(label.clone())), ("x", Value::Num(*x)), ("z", Value::Num(*z)), ("radius", Value::Num(*radius)), ("facing", flat_value(facing))]),
			Prim::Camera { shot_id, label, current, position, look_at, half_fov_rad, frustum, camera_side } => Value::obj(vec![
				("kind", Value::str("camera")),
				("shotId", shot_id.clone()),
				("label", Value::str(label.clone())),
				("current", Value::Bool(*current)),
				("position", flat_value(position)),
				("lookAt", flat_value(look_at)),
				("halfFovRad", Value::Num(*half_fov_rad)),
				("frustum", Value::Arr(frustum.iter().map(flat_value).collect())),
				("cameraSide", side_value(*camera_side)),
			]),
			Prim::ActionLine { shot_id, subject_ids, a, b, distance_m, camera_side } => Value::obj(vec![
				("kind", Value::str("actionLine")),
				("shotId", shot_id.clone()),
				("subjectIds", Value::Arr(subject_ids.to_vec())),
				("a", flat_value(a)),
				("b", flat_value(b)),
				("distanceM", Value::Num(*distance_m)),
				("cameraSide", side_value(*camera_side)),
			]),
			Prim::Occluder { shot_id, subject_id, by_object_id, corners, from, to } => Value::obj(vec![
				("kind", Value::str("occluder")),
				("shotId", shot_id.clone()),
				("subjectId", subject_id.clone()),
				("byObjectId", by_object_id.clone()),
				("corners", Value::Arr(corners.iter().map(flat_value).collect())),
				("segment", Value::obj(vec![("from", flat_value(from)), ("to", flat_value(to))])),
			]),
		}
	}
}

impl Layout {
	/// `{ scale, view, currentShotId, primitives }` as the JS layout returns them.
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("scale", Value::Num(self.scale)),
			("view", Value::obj(vec![("minX", Value::Num(self.view.min_x)), ("maxX", Value::Num(self.view.max_x)), ("minZ", Value::Num(self.view.min_z)), ("maxZ", Value::Num(self.view.max_z))])),
			("currentShotId", self.current_shot_id.clone().unwrap_or(Value::Null)),
			("primitives", Value::Arr(self.primitives.iter().map(Prim::to_value).collect())),
		])
	}
}

/// A label cut to 24 UTF-16 units: 23 and an ellipsis.
fn cut_label(label: &str) -> String {
	let units: Vec<u16> = label.encode_utf16().collect();
	if units.len() > 24 {
		format!("{}\u{2026}", String::from_utf16_lossy(&units[..23]))
	} else {
		label.to_string()
	}
}

/// JS `n.toFixed(digits)`: the nearest of the steps of `10^-digits` to the number's exact value, an exact tie to the
/// larger magnitude (Rust's own rounding takes the even one); a negative number keeps its sign.
pub fn to_fixed(n: f64, digits: usize) -> String {
	if !n.is_finite() || n.abs() >= 1e21 {
		return cc_doc::json::fmt_number(n);
	}
	let x = n.abs();
	let exact = format!("{x:.1100}");
	let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
	let rest = &frac[digits..];
	let tie = rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0');
	let text = if tie {
		// the truncated steps plus one, in decimal digits
		let mut all: Vec<u8> = format!("{int}{}", &frac[..digits]).into_bytes();
		let mut k = all.len();
		loop {
			if k == 0 {
				all.insert(0, b'1');
				break;
			}
			k -= 1;
			if all[k] == b'9' {
				all[k] = b'0';
			} else {
				all[k] += 1;
				break;
			}
		}
		let d = String::from_utf8(all).unwrap_or_default();
		if digits == 0 {
			d
		} else {
			format!("{}.{}", &d[..d.len() - digits], &d[d.len() - digits..])
		}
	} else {
		format!("{x:.digits$}")
	};
	if n < 0.0 {
		format!("-{text}")
	} else {
		text
	}
}

fn to_fixed2(n: f64) -> String {
	to_fixed(n, 2)
}

/// One text of the diagram where `drawPlanDiagram` wrote it (`ctx.font = '500 13px system-ui, sans-serif'`,
/// `textBaseline = 'middle'`): the pen point, the alignment about it, the fill colour, and whether a halo
/// (`strokeText` with line width 3 in `rgba(250, 248, 242, 0.9)`) goes under it. `character` is the id of the cast
/// row a character's name belongs to (the page writes its own `characterName` there, in the page's language);
/// `legend` marks the legend's rows (drawn over everything else).
#[derive(Clone, Debug)]
pub struct Label {
	pub text: String,
	pub x: f64,
	pub y: f64,
	pub align: Align,
	pub colour: &'static str,
	pub halo: bool,
	pub character: Option<Value>,
	pub legend: bool,
}

impl Label {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("text", Value::str(self.text.clone())),
			("x", Value::Num(self.x)),
			("y", Value::Num(self.y)),
			("align", Value::str(self.align.word())),
			("colour", Value::str(self.colour)),
			("halo", Value::Bool(self.halo)),
			("characterId", self.character.clone().unwrap_or(Value::Null)),
			("legend", Value::Bool(self.legend)),
		])
	}
}

/// The legend box, top-right: x, y, width, height.
pub fn legend_box(width: f64) -> [f64; 4] {
	[width - 236.0, 12.0, 224.0, LEGEND_ROWS.len() as f64 * 20.0 + 12.0]
}
const LEGEND_ROWS: [(&str, &str); 5] = [("character", "#6ea8e0"), ("object", "#d8c39a"), ("camera (filled: current shot)", "#d64034"), ("action line", "#3c7d3a"), ("blocked sight line", "#e0241b")];

/// `drawPlanDiagram(ctx, state, options)` on a new canvas of the output size: the picture (RGBA rows top first) and
/// the layout, the texts written with the bundled typeface (the kernel arm has no browser font).
pub fn draw_plan_diagram(state: &State, options: &Options) -> (Canvas, Layout) {
	let (canvas, layout, _) = draw(state, options, false);
	(canvas, layout)
}

/// The diagram without its texts, and the texts where `drawPlanDiagram` wrote them: the page writes them with the
/// browser's font, so every script it has letters for is drawn.
pub fn plan_diagram_labels(state: &State, options: &Options) -> (Canvas, Layout, Vec<Label>) {
	draw(state, options, true)
}

fn draw(state: &State, options: &Options, hand: bool) -> (Canvas, Layout, Vec<Label>) {
	let layout = plan_diagram_layout(state, options);
	let mut labels: Vec<Label> = Vec::new();
	let (width, height) = (layout.width as f64, layout.height as f64);
	let mut ctx = Canvas::new(layout.width, layout.height, "#f7f5ef");
	if options.log {
		ctx.log = Some(Vec::new());
	}
	ctx.fill_rect(0.0, 0.0, width, height, paint("#f7f5ef"));
	let px = |x: f64, z: f64| layout.to_pixel(x, z);
	let halo = paint("rgba(250, 248, 242, 0.9)");
	let mut text = |ctx: &mut Canvas, value: &str, x: f64, y: f64, colour: &'static str, align: Align, character: Option<&Value>| {
		if hand {
			labels.push(Label { text: value.to_string(), x, y, align, colour, halo: true, character: character.cloned(), legend: false });
		} else {
			ctx.stroke_text(value, x, y, align, 3.0, halo);
			ctx.fill_text(value, x, y, align, paint(colour));
		}
	};
	let view = layout.view;
	for p in &layout.primitives {
		match p {
			Prim::Grid { .. } => {
				let mut x = m::ceil(view.min_x);
				while x <= view.max_x {
					let [lx, _] = px(x, 0.0);
					let odd = x % 2.0 != 0.0;
					let (colour, lw) = if x == 0.0 { ("#9a968c", 1.5) } else if odd { ("#e8e5dc", 1.0) } else { ("#d9d5ca", 1.0) };
					ctx.line([lx, 0.0], [lx, height], lw, paint(colour), &[]);
					if !odd {
						text(&mut ctx, &format!("x {}", cc_doc::json::fmt_number(x + 0.0)), lx + 3.0, height - 10.0, "#6d695f", Align::Left, None);
					}
					x += 1.0;
				}
				let mut z = m::ceil(view.min_z);
				while z <= view.max_z {
					let [_, ly] = px(0.0, z);
					let odd = z % 2.0 != 0.0;
					let (colour, lw) = if z == 0.0 { ("#9a968c", 1.5) } else if odd { ("#e8e5dc", 1.0) } else { ("#d9d5ca", 1.0) };
					ctx.line([0.0, ly], [width, ly], lw, paint(colour), &[]);
					if !odd {
						text(&mut ctx, &format!("z {}", cc_doc::json::fmt_number(z + 0.0)), 4.0, ly - 8.0, "#6d695f", Align::Left, None);
					}
					z += 1.0;
				}
				let [ox, oy] = px(0.0, 0.0);
				ctx.stroke_circle([ox, oy], 5.0, 2.0, paint("#5c584f"));
				text(&mut ctx, "0", ox + 8.0, oy + 10.0, "#5c584f", Align::Left, None);
			}
			Prim::Object { label, center, corners, fill, .. } => {
				let degenerate = (0..4).all(|i| corners[i].x == corners[(i + 2) % 4].x && corners[i].z == corners[(i + 2) % 4].z);
				if !degenerate {
					let poly: Vec<P> = corners.iter().map(|c| px(c.x, c.z)).collect();
					ctx.fill(&[poly.clone()], paint(fill));
					ctx.stroke_closed(&poly, 1.5, paint("#8a7350"));
				}
				let [x, y] = px(center.x, center.z);
				text(&mut ctx, &cut_label(&js_string(Some(label))), x, y, "#4a3b22", Align::Center, None);
			}
			Prim::Character { id, label, x, z, radius, facing } => {
				let [cx, cy] = px(*x, *z);
				let r = radius * layout.scale;
				let [fx, fy] = px(x + facing.x * (radius + 0.35), z + facing.z * (radius + 0.35));
				let (fill, stroke) = (paint("#6ea8e0"), paint("#2f6aa8"));
				ctx.fill_circle([cx, cy], r, fill);
				ctx.stroke_circle([cx, cy], r, 2.0, stroke);
				ctx.line([cx, cy], [fx, fy], 2.0, stroke, &[]);
				let head = m::atan2(fy - cy, fx - cx);
				ctx.fill(&[vec![[fx, fy], [fx - 8.0 * m::cos(head - 0.5), fy - 8.0 * m::sin(head - 0.5)], [fx - 8.0 * m::cos(head + 0.5), fy - 8.0 * m::sin(head + 0.5)]]], stroke);
				// The name goes behind the character, so two people facing each other keep their labels apart.
				let behind = if facing.x >= 0.0 { -1.0 } else { 1.0 };
				text(&mut ctx, &cut_label(label), cx + behind * (r + 4.0), cy - r - 6.0, "#1f4f80", if behind < 0.0 { Align::Right } else { Align::Left }, Some(id));
			}
			Prim::Camera { label, current, position, look_at, frustum, camera_side, .. } => {
				let [cx, cy] = px(position.x, position.z);
				let [lx, ly] = px(look_at.x, look_at.z);
				let fill = if *current { paint("rgba(214, 64, 52, 0.22)") } else { paint("rgba(120, 120, 120, 0.14)") };
				let stroke = if *current { paint("#d64034") } else { paint("#7d7a73") };
				let poly = vec![[cx, cy], px(frustum[0].x, frustum[0].z), px(frustum[1].x, frustum[1].z)];
				ctx.fill(&[poly.clone()], fill);
				ctx.stroke_closed(&poly, if *current { 2.0 } else { 1.25 }, stroke);
				ctx.line([cx, cy], [lx, ly], 1.0, stroke, &[]);
				if *current {
					ctx.fill_circle([cx, cy], 6.0, paint("#d64034"));
				} else {
					ctx.fill_circle([cx, cy], 6.0, paint("#ffffff"));
					ctx.stroke_circle([cx, cy], 6.0, 1.0, stroke);
				}
				let name = match camera_side {
					Some(side) => format!("{label} ({side})"),
					None => label.clone(),
				};
				text(&mut ctx, &name, cx + 9.0, cy + 12.0, if *current { "#b02d22" } else { "#55524b" }, Align::Left, None);
			}
			Prim::ActionLine { a, b, distance_m, .. } => {
				let ([ax, ay], [bx, by]) = (px(a.x, a.z), px(b.x, b.z));
				ctx.line([ax, ay], [bx, by], 2.0, paint("#3c7d3a"), &[8.0, 6.0]);
				text(&mut ctx, &format!("{} m", to_fixed2(*distance_m)), (ax + bx) / 2.0, (ay + by) / 2.0 - 12.0, "#2d5f2b", Align::Center, None);
			}
			Prim::Occluder { corners, from, to, .. } => {
				let red = paint("#e0241b");
				if !corners.is_empty() {
					let poly: Vec<P> = corners.iter().map(|c| px(c.x, c.z)).collect();
					ctx.stroke_closed(&poly, 3.0, red);
				}
				ctx.line(px(from.x, from.z), px(to.x, to.z), 2.0, red, &[]);
			}
		}
	}
	// Legend, top-right.
	let [lx, ly, box_w, box_h] = legend_box(width);
	ctx.fill_rect(lx, ly, box_w, box_h, paint("rgba(255, 255, 255, 0.92)"));
	ctx.stroke_rect(lx, ly, box_w, box_h, 1.0, paint("#c9c4b8"));
	for (i, (name, colour)) in LEGEND_ROWS.iter().enumerate() {
		ctx.fill_rect(lx + 10.0, ly + 12.0 + i as f64 * 20.0, 14.0, 10.0, paint(colour));
		let (x, y) = (lx + 32.0, ly + 17.0 + i as f64 * 20.0);
		if hand {
			labels.push(Label { text: name.to_string(), x, y, align: Align::Left, colour: "#333", halo: false, character: None, legend: true });
		} else {
			ctx.fill_text(name, x, y, Align::Left, paint("#333"));
		}
	}
	(ctx, layout, labels)
}

/// The diagram of `scene` (a project's active scene) at `frame`, seen through `camera` (the frame's shot camera:
/// position, a point it looks at), `width x height`, the rig figures named after `figure` (the page's look).
pub fn scene_plan(scene: &Value, frame: u32, camera: Option<([f64; 3], [f64; 3])>, width: u32, height: u32, figure: Option<&str>, log: bool) -> (Canvas, Layout) {
	fn list(v: Option<&Value>) -> &[Value] {
		v.and_then(Value::as_arr).unwrap_or(&[])
	}
	// the objects as the page holds them once it has opened the document (normalizeSceneObject)
	let objects: Vec<Value> = list(scene.get("objects")).iter().map(as_loaded).collect();
	let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
	// App.jsx capturePlanPng: `ports: { bounds: studioBounds }`, the rigs cut in the page's look (`FIGURE ?? "block"`)
	let ports = super::plan_occlusion::Ports {
		scene,
		stage: &stage,
		frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0),
		look: figure.filter(|f| !f.is_empty()).unwrap_or("block").to_string(),
	};
	let state = State {
		frame: frame as f64,
		objects: &objects,
		characters: list(scene.path(&["stage", "characters"])),
		shots: list(scene.path(&["shotDocument", "shots"])),
		camera,
		ports: Some(ports),
	};
	let aspect = cc_view::camera::shot::shot_aspect_ratio(scene.path(&["stage", "shotAspect"]).and_then(Value::as_str));
	draw_plan_diagram(&state, &Options { width, height, current_shot_id: None, aspect, figure_label: figure_label(figure), log })
}

/// TEXT_FLAT_DEPTH (src/text/text-record.js): flat lettering's card depth.
const TEXT_FLAT_DEPTH: f64 = 0.005;

/// An object record as the page holds it after opening the document, in the field the plan reads that the page
/// measures again (scene-objects.js `normalizeSceneObject` -> text-record.js `textFields`): a text record's footprint
/// is measured from its words (`textLayout` of the bundled typeface), the saved one can be an older layout's. Per
/// renderer code of the JS, ported as it is (rules 1, 2).
fn as_loaded(o: &Value) -> Value {
	if o.get("renderer").and_then(Value::as_str) != Some("text") {
		return o.clone();
	}
	let text = cc_gpu::text::normalize_text(o.get("text").unwrap_or(&Value::Null));
	let (width, _, _) = cc_gpu::text::layout(&text);
	let round = |n: f64| to_fixed(n, 4).parse::<f64>().unwrap_or(f64::NAN);
	let mut out = o.clone();
	out.set("footprint", Value::obj(vec![("width", Value::Num(round(width))), ("depth", Value::Num(round(text.depth.max(TEXT_FLAT_DEPTH))))]));
	out
}

/// The camera the page's plan is drawn with at `frame` (capturePlanPng's `state.camera`, the live shot camera under
/// the playhead: readStudioCamera's position and a point one metre ahead): the export camera of the shot that owns
/// the frame (picture.rs). None when no shot owns it (shotCamera then reads each shot's first key).
pub fn plan_camera_at(scene: &Value, frame: u32, width: u32, height: u32) -> Option<([f64; 3], [f64; 3])> {
	let cam = crate::picture::export_camera(scene, &crate::picture::View::Shot(None), frame, width, height).ok()?;
	let w = cam.world;
	let len = (w[8] * w[8] + w[9] * w[9] + w[10] * w[10]).sqrt();
	let p = cam.position;
	Some((p, [p[0] - w[8] / len, p[1] - w[9] / len, p[2] - w[10] / len]))
}

/// The plan of a project document (its active scene) at `frame`: the Studio's diagram, `width x height`, the rig
/// figures named after the page's look (figure.rs `page_figure`).
pub fn document_plan(doc: &Value, frame: u32, width: u32, height: u32, log: bool) -> Result<(Canvas, Layout), crate::picture::Refused> {
	let vdoc = crate::picture::view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| crate::picture::Refused::Invalid("the document has no scene".into()))?;
	let camera = plan_camera_at(scene, frame, width, height);
	let figure = cc_view::scene::figure::page_figure();
	Ok(scene_plan(scene, frame, camera, width, height, figure.as_deref(), log))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_character_is_named_from_its_body_and_id() {
		let c = cc_doc::json::parse(r#"{"id":"char-3","model":"x-bot-tpose"}"#).unwrap();
		assert_eq!(character_name(&c, "Block figure"), "Block figure 3");
		let c = cc_doc::json::parse(r#"{"id":"character-mf2k-4","subject":"  "}"#).unwrap();
		assert_eq!(character_name(&c, "Block figure"), "Character mf2k-4");
		assert_eq!(to_fixed2(0.125), "0.13");
		assert_eq!(to_fixed2(0.42), "0.42");
		assert_eq!(to_fixed2(2.485), "2.48");
		assert_eq!(to_fixed2(9.995), "9.99");
		assert_eq!(to_fixed2(99.875), "99.88");
		assert_eq!(to_fixed(-0.001, 2), "-0.00");
		assert_eq!(to_fixed(1.23456, 4), "1.2346");
		assert_eq!(to_fixed(2.5, 0), "3");
		assert_eq!(cut_label("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnopqrstuvw\u{2026}");
	}

	#[test]
	fn an_empty_scene_frames_six_metres_around_the_origin() {
		let scene = cc_doc::json::parse(r#"{"objects":[],"stage":{"characters":[]},"shotDocument":{"shots":[]}}"#).unwrap();
		let (canvas, layout) = scene_plan(&scene, 0, None, 1280, 720, None, false);
		assert_eq!(canvas.rgba.len(), 1280 * 720 * 4);
		assert!((layout.view.max_z - layout.view.min_z - 6.0).abs() < 1e-12);
		assert_eq!(layout.primitives.len(), 1);
	}

	#[test]
	fn the_page_gets_every_text_the_kernel_writes_where_it_writes_it() {
		let scene = cc_doc::json::parse(r#"{"objects":[{"id":"table-1","name":"\uD0C1\uC790","x":1,"z":0,"footprint":{"width":1,"depth":0.6}}],
			"stage":{"characters":[{"id":"char-1","model":"x-bot-tpose","subject":"\uBBFC\uC218","x":0,"z":2,"rot":180},{"id":"char-2","model":"x-bot-tpose","x":0,"z":-2}]},
			"shotDocument":{"shots":[{"id":"s1","startFrame":0,"endFrame":100,"subjectIds":["char-1","char-2"],"cameraKeys":[{"framing":{"pos":{"x":4,"y":1.6,"z":0},"yaw":1.5707963,"pitch":0}}]}]}}"#).unwrap();
		let objects: Vec<Value> = scene.get("objects").and_then(Value::as_arr).unwrap().to_vec();
		let state = State { frame: 0.0, objects: &objects, characters: scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap(), shots: scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap(), camera: None, ports: None };
		let options = |log| Options { width: 640, height: 360, current_shot_id: None, aspect: 16.0 / 9.0, figure_label: "Block figure".into(), log };
		let (drawn, _) = draw_plan_diagram(&state, &options(true));
		let (bare, _, labels) = plan_diagram_labels(&state, &options(false));
		// every fillText of the drawn picture is one label, same text, pen and alignment, in the same order
		let written: Vec<(String, f64, f64, String)> = drawn.log.unwrap().iter().filter(|r| r.get("op").and_then(Value::as_str) == Some("text")).map(|r| {
			(r.get("v").and_then(Value::as_str).unwrap().to_string(), r.get("x").and_then(Value::as_f64).unwrap(), r.get("y").and_then(Value::as_f64).unwrap(), r.get("align").and_then(Value::as_str).unwrap().to_string())
		}).collect();
		let handed: Vec<(String, f64, f64, String)> = labels.iter().map(|l| (l.text.clone(), l.x, l.y, l.align.word().to_string())).collect();
		assert_eq!(written, handed);
		assert!(labels.iter().any(|l| l.text == "\u{BBFC}\u{C218}" && l.character == Some(Value::str("char-1"))));
		assert!(labels.iter().any(|l| l.text == "Block figure 2" && l.character == Some(Value::str("char-2"))));
		assert!(labels.iter().any(|l| l.text == "\u{D0C1}\u{C790}" && l.character.is_none()));
		assert_eq!(labels.iter().filter(|l| l.legend).count(), 5);
		assert!(labels.iter().all(|l| l.halo != l.legend));
		// the bare picture is the drawn one less its texts
		assert_eq!(bare.rgba.len(), drawn.rgba.len());
		assert_ne!(bare.rgba, drawn.rgba);
	}
}
