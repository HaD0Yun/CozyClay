//! The viewport's overlays of the active character's motion, lane page-overlays: the view ghosts (view-ghosts.jsx),
//! the agent's draft ghost (draft-ghost.jsx) and the physics overlay (physics-overlay.jsx), as App.jsx mounts them
//! after the cast: `<ViewGhosts rig={rigs[activeChar.id]} take={motion} ...><DraftGhost rigs={rigs} ...>
//! <PhysicsOverlayLayer rig={rigs[activeChar.id]} take={motion} ...>`. Each adds its group to the scene's root when it
//! turns on, so the oracle's traverse meets them after the rest (furniture/mod.rs `mounted` lays them last).
//!
//! What the page holds beside the document, handed over with the event `overlays` (slots/input.rs; the page's bind
//! slot `src/kernel/bind/overlays.js` sends it when one of them changes): the ghost setting (view-ghosts.js), the
//! physics setting (physics-overlay-settings.js), the draft ghost's switch and the latest draft (draft-ghost.js,
//! agent-progress.js `latestDraft`) with the page's clock, and the active character (cast.js `activeChar`).
use super::draft_ghost::{draft_ghost_state, DRAFT_GHOST_COLOR, DRAFT_GHOST_OPACITY};
use super::ghost_set::{hex_color_times, Slot};
use super::physics_overlay::OverlaySettings;
use super::session::Studio;
use super::view_ghosts::{normalize_ghost_settings, GhostEntry, GhostSettings, ghost_defaults};
use super::view_ghosts_draw::{draw_slots, view_ghost_slots, Drawn, ShownSlot, Subject, GIZMO_MASK};
use crate::scene::character_playback::{ObjectTrack, Take};
use crate::scene::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_gpu::frame as f;

/// The word a run prints when the session drew an overlay of the active character's motion (crate cc-viewport's
/// overlays measure).
pub const SIGN: &str = "session-motion-overlays";

/// draft-ghost.jsx: metres above the head joint; the label's height as a share of the view; its canvas.
const LABEL_LIFT: f64 = 0.3;
const LABEL_VIEW_HEIGHT: f64 = 0.042;
const LABEL_PX: (f64, f64) = (512.0, 96.0);

/// The page's overlay state the session holds.
#[derive(Debug, Clone)]
pub struct Overlays {
	pub ghosts: GhostSettings,
	pub physics: OverlaySettings,
	pub draft_shown: bool,
	/// agent-progress.js `latestDraft()`: `{ characterId, take (compiled take v3), at, n, installed, ended?, label }`.
	pub draft: Option<Value>,
	/// The page's clock (`Date.now()`, ms) the draft ghost's frame and fade are read at.
	pub now_ms: f64,
	/// cast.js `activeChar.id`, as the page last told it.
	pub active: Option<String>,
}

impl Default for Overlays {
	fn default() -> Self {
		Overlays { ghosts: ghost_defaults(), physics: OverlaySettings::default(), draft_shown: true, draft: None, now_ms: 0.0, active: None }
	}
}

impl Overlays {
	/// The event `overlays` (slots/input.rs): each field given replaces the page's value.
	pub fn apply(&mut self, e: &Value) {
		if let Some(g) = e.get("ghosts").filter(|g| !g.is_null()) {
			self.ghosts = normalize_ghost_settings(g, &self.ghosts);
		}
		if let Some(p) = e.get("physics").filter(|p| !p.is_null()) {
			let b = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(false);
			self.physics = OverlaySettings { com: b("com"), support: b("support"), arc: b("arc"), trail: b("trail") };
		}
		if let Some(v) = e.get("draftShown").and_then(Value::as_bool) {
			self.draft_shown = v;
		}
		if let Some(d) = e.get("draft") {
			self.draft = (!d.is_null()).then(|| d.clone());
		}
		if let Some(n) = e.get("now").and_then(Value::as_f64) {
			self.now_ms = n;
		}
		if let Some(a) = e.get("active") {
			self.active = a.as_str().map(str::to_string);
		}
	}
}

/// A compiled take v3 as the page holds it (`{ schema, rig, bones, frameCount, fps, rot, hips, objects, scale }`,
/// typed arrays written as number arrays), as the playback reads it.
pub fn take_of(v: &Value) -> Option<Take> {
	if v.get("schema").and_then(Value::as_str) != Some("cozyclay.take.v3") {
		return None;
	}
	let floats = |x: Option<&Value>| -> Option<Vec<f32>> { Some(x?.as_arr()?.iter().map(|n| n.as_f64().unwrap_or(0.0) as f32).collect()) };
	let frame_count = v.get("frameCount").and_then(Value::as_f64).filter(|n| *n > 0.0)? as usize;
	let bones: Vec<String> = v.get("bones")?.as_arr()?.iter().map(|b| b.as_str().unwrap_or("").to_string()).collect();
	let rot = floats(v.get("rot"))?;
	let hips = floats(v.get("hips"))?;
	if rot.len() < frame_count * bones.len() * 4 || hips.len() < frame_count * 3 {
		return None;
	}
	let mut objects = Vec::new();
	for (id, track) in v.get("objects").and_then(Value::as_obj).unwrap_or(&[]) {
		let flags = |key| track.get(key).and_then(Value::as_arr).map(|a| a.iter().map(|n| n.as_f64().unwrap_or(0.0) as u8).collect());
		objects.push((id.clone(), ObjectTrack { pos: floats(track.get("pos")), quat: floats(track.get("quat")), vis: flags("vis"), world: flags("world"), hold: flags("hold"), lvl: floats(track.get("lvl")) }));
	}
	Some(Take { frame_count, rig: v.get("rig").and_then(Value::as_str).unwrap_or("").to_string(), bones, rot, hips, objects, scale: v.get("scale").and_then(Value::as_f64).filter(|s| *s != 1.0) })
}

/// The cast row of `id` as the draw opens it and the character's rig, placed at `frame`; None when the row is hidden
/// or of a model with no rig (`rigs[id]` is not mounted then).
fn subject_of(s: &Studio, id: &str) -> Option<(Subject, crate::scene::stage_characters::View)> {
	subject_at(&s.doc, s.frame as f64, id)
}

/// [`subject_of`] in a view document (`{ activeSceneId, scene }`) at `frame`.
fn subject_at(doc: &Value, frame: f64, id: &str) -> Option<(Subject, crate::scene::stage_characters::View)> {
	let stage = doc.path(&["scene", "stage"])?;
	let rows = crate::scene::figure::opened_cast(stage);
	let views = crate::scene::stage_characters::character_views(&rows, frame);
	let view = views.into_iter().find(|v| v.pick_id == id)?;
	if view.model == "proxy-figure" {
		return None;
	}
	let posed = crate::scene::stage_characters::posed_rig(&view, frame, &t::IDENTITY)?;
	let root = t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * view.scale; 3]);
	let look = crate::scene::figure::drawn_look(&Value::Null);
	Some((Subject { id: id.to_string(), model: view.model.clone(), group_world: posed.group_world, root, look }, view))
}

/// cast.js `activeChar`: the row the page names, else the first row.
pub fn active_id(s: &Studio) -> Option<String> {
	active_in(&s.doc, s.overlays.active.as_deref().or(s.handles.active_character.as_deref()))
}

/// cast.js `activeChar` in a view document: the row `named`, else the first row.
pub fn active_in(doc: &Value, named: Option<&str>) -> Option<String> {
	let rows = doc.path(&["scene", "stage", "characters"]).and_then(Value::as_arr)?;
	named.and_then(|id| rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))).or(rows.first()).and_then(|r| r.get("id")).and_then(Value::as_str).map(str::to_string)
}

/// The active character's installed take as the page plays it: the row's saved take compiled (the draw's clip) and
/// its source value.
fn active_take(s: &Studio) -> Option<(Subject, std::rc::Rc<Take>, Value)> {
	let id = active_id(s)?;
	let (subject, view) = subject_of(s, &id)?;
	let take = view.clip?;
	let source = view.entry.get("motionTake").cloned().unwrap_or(Value::Null);
	Some((subject, take, source))
}

/// What the overlays draw now, each as `(kind name, drawn)`, in App.jsx's mount order.
pub struct Shown {
	pub ghosts: Option<(Vec<GhostEntry>, Drawn)>,
	pub draft: Option<(Value, Drawn, Option<f::Overlay>)>,
	/// The physics overlay: what it drew (`overlay.last`), its items and records.
	pub physics: Option<(Value, cc_gpu::fragment::Fragment, Vec<Value>)>,
}

/// The carried records of `take` as a ghost set reads them from the document's draw (`syncSources`).
fn props_of(s: &Studio, draw: &crate::scene::SceneDraw, take: &Take, tracks: Vec<(String, crate::scene::object_travel::Track)>, frame_count: f64) -> super::view_ghosts_draw::Props {
	let objects: Vec<Value> = s.doc.path(&["scene", "objects"]).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let ids = super::view_ghosts_draw::ride_ids_of(&objects, take);
	let characters = s.doc.path(&["scene", "stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let cast = crate::scene::props::cast_tracks(characters);
	let doc_frames = s.doc.path(&["scene", "shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(0.0);
	// where SetProps draws each record now: its travel at the playhead, else its authored place
	let now = |id: &str| {
		let o = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))?;
		Some(crate::scene::object_travel::scene_object_travel_matrix_at(&objects, id, s.frame as f64, &crate::scene::object_travel::Tracks(&cast), doc_frames).unwrap_or_else(|| crate::scene::object_travel::authored_matrix(o)))
	};
	let sources = if ids.is_empty() { Vec::new() } else { super::view_ghosts_draw::prop_sources(draw, &ids, &now) };
	super::view_ghosts_draw::Props { sources, objects, tracks, frame_count }
}

/// ViewGhosts and DraftGhost at the session's frame, over the document's draw at that frame.
pub fn shown(s: &Studio, draw: &crate::scene::SceneDraw) -> Shown {
	let mut out = Shown { ghosts: None, draft: None, physics: None };
	if s.overlays.ghosts.mode != "off" {
		if let Some((subject, take, source)) = active_take(s) {
			let (entries, shown) = view_ghost_slots(&s.overlays.ghosts, s.frame as f64, &take, &source, &mut Vec::<Slot>::new(), 1);
			// propTake: the timeline's frame count and every installed take's object tracks
			let characters = s.doc.path(&["scene", "stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
			let props = props_of(s, draw, &take, crate::scene::props::cast_tracks(characters), s.setup.frame_count as f64);
			out.ghosts = Some((entries, draw_slots(&subject, &take, &shown, Some(&props))));
		}
	}
	let p = s.overlays.physics;
	if p.com || p.support || p.arc || p.trail {
		out.physics = physics_drawn(s);
	}
	if s.overlays.draft_shown {
		if let Some(draft) = s.overlays.draft.as_ref() {
			out.draft = draft_drawn(s, draft, draw);
		}
	}
	out
}

/// PhysicsOverlayLayer's frame: `physicsView(take, objects)` of the active character's take posed at the playhead,
/// riding the character's placement (`placementOf`).
fn physics_drawn(s: &Studio) -> Option<(Value, cc_gpu::fragment::Fragment, Vec<Value>)> {
	physics_at(&s.doc, active_id(s).as_deref(), s.frame as f64, s.overlays.physics)
}

/// The physics overlay of the character `active` (cast.js `activeChar`) in a view document, posed for `frame`
/// (physics-overlay.js `syncPhysicsOverlays(frame)`: the playhead's frame in the viewport, the recorded frame in an
/// export, a capture or a picture of the page) with the parts `settings` asks for: what it drew (`overlay.last`), its
/// items and their records; None when no part is asked for or the character has no take motion3 can drive.
pub fn physics_at(doc: &Value, active: Option<&str>, frame: f64, settings: OverlaySettings) -> Option<(Value, cc_gpu::fragment::Fragment, Vec<Value>)> {
	if !(settings.com || settings.support || settings.arc || settings.trail) {
		return None;
	}
	let id = active?;
	let (subject, view) = subject_at(doc, frame, id)?;
	let take = view.clip?;
	let source = view.entry.get("motionTake").cloned().unwrap_or(Value::Null);
	let objects: Vec<Value> = doc.path(&["scene", "objects"]).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let fps = source.path(&["spec", "fps"]).and_then(Value::as_f64).unwrap_or(24.0);
	let (at, last) = super::physics_overlay_draw::physics_of(&take, &source, &objects, fps, frame, settings)?;
	let placement = super::physics_overlay_draw::placement_of(&subject.group_world, &source);
	let d = super::physics_overlay::overlay_update(Some(&at), Some(placement), settings)?;
	let (fragment, records) = super::physics_overlay_draw::draw(&d);
	Some((last, fragment, records))
}

/// DraftGhost's frame (`frameDraft`): the draft's character posed from the draft's take at the draft's own clock,
/// tinted teal at the state's opacity, its label over the head.
fn draft_drawn(s: &Studio, draft: &Value, draw: &crate::scene::SceneDraw) -> Option<(Value, Drawn, Option<f::Overlay>)> {
	let id = draft.get("characterId").and_then(Value::as_str)?;
	let take = take_of(draft.get("take")?)?;
	let state = draft_ghost_state(draft, s.overlays.now_ms);
	if !state.shown {
		return None;
	}
	let (subject, _) = subject_of(s, id)?;
	// GhostSet.update gives the slot the after-side look of rank 1 at order 40; frameDraft then sets its colour and
	// opacity
	let slot = ShownSlot { f: state.frame, color: hex_color_times(DRAFT_GHOST_COLOR, 1.15), opacity: state.opacity, order: super::ghost_set::GHOST_ORDER };
	// propTake: the draft take's own tracks (takeTracks) over its frame count
	let tracks = crate::scene::object_travel::object_tracks_of(&[&take]);
	let props = props_of(s, draw, &take, tracks, take.frame_count as f64);
	let mut drawn = draw_slots(&subject, &take, &[slot], Some(&props));
	if drawn.bones.is_empty() {
		return None;
	}
	// the label: the first depth-first bone whose name ends in "Head", LABEL_LIFT above it
	let rig = crate::scene::rig_model::build_rig_model(&subject.model)?;
	let head = rig.order.iter().position(|&b| rig.bone_names[b].ends_with("Head"));
	let mut label = None;
	if let Some(k) = head {
		let w = drawn.bones[0][k];
		let at = [w[12], w[13] + LABEL_LIFT, w[14]];
		let opacity = 1f64.min(state.opacity / DRAFT_GHOST_OPACITY);
		let scale = [LABEL_VIEW_HEIGHT * (LABEL_PX.0 / LABEL_PX.1), LABEL_VIEW_HEIGHT, 1.0];
		let world = t::compose(at, [0.0, 0.0, 0.0, 1.0], scale);
		drawn.records.push(sprite_record(&world, opacity));
		let text = draft.get("label").and_then(Value::as_str).unwrap_or("").to_string();
		label = Some(f::Overlay::Text { space: f::Space::World, at: [at[0] as f32, at[1] as f32, at[2] as f32], text, size_px: 13.0, color: [0.93, 0.96, 0.95, opacity as f32], pick: f::PickId(0) });
	}
	Some((state.to_value(), drawn, label))
}

/// page.js's record of the label sprite (three's shared sprite geometry, a SpriteMaterial with its canvas map).
fn sprite_record(world: &M4, opacity: f64) -> Value {
	let n = Value::Num;
	Value::obj(vec![
		("kind", Value::str("Sprite")),
		("name", Value::str("")),
		("layers", n(GIZMO_MASK as f64)),
		("owner", Value::Obj(Vec::new())),
		("world", Value::Arr(world.iter().map(|v| n(*v)).collect())),
		(
			"geometry",
			Value::obj(vec![
				("type", Value::str("BufferGeometry")),
				("vertices", n(4.0)),
				("indices", n(6.0)),
				("groups", n(0.0)),
				("drawRange", Value::Arr(vec![n(0.0), n(-1.0)])),
				("box", Value::Arr(vec![n(-0.5), n(-0.5), n(0.0), n(0.5), n(0.5), n(0.0)])),
				("sum", Value::Arr(vec![n(0.0), n(0.0), n(0.0)])),
				("attributes", Value::Arr(vec![Value::str("position"), Value::str("uv")])),
			]),
		),
		(
			"materials",
			Value::Arr(vec![Value::obj(vec![
				("type", Value::str("SpriteMaterial")),
				("color", Value::str("ffffff")),
				("emissive", Value::Null),
				("opacity", n(opacity)),
				("transparent", Value::Bool(true)),
				("visible", Value::Bool(true)),
				("side", n(0.0)),
				("depthTest", Value::Bool(false)),
				("depthWrite", Value::Bool(false)),
				("vertexColors", Value::Bool(false)),
				("map", Value::Bool(true)),
				("wireframe", Value::Bool(false)),
				("roughness", Value::Null),
				("metalness", Value::Null),
				("linewidth", Value::Null),
			])]),
		),
		("castShadow", Value::Bool(false)),
		("receiveShadow", Value::Bool(false)),
		("renderOrder", n(1000.0)),
		("instances", Value::Null),
	])
}

/// The overlays' pieces of furniture (furniture/mod.rs `mounted`): each one shown, with the oracle's records.
pub fn pieces(s: &Studio, draw: &crate::scene::SceneDraw) -> Vec<crate::furniture::Piece> {
	use crate::furniture::{Furniture, Kind, Piece};
	let shown = shown(s, draw);
	let mut out = Vec::new();
	if let Some((_, d)) = shown.ghosts {
		out.push(Piece { kind: Kind::ViewGhosts, furniture: Furniture { fragment: d.fragment, overlays: Vec::new() }, records: d.records });
	}
	if let Some((_, fragment, records)) = shown.physics {
		out.push(Piece { kind: Kind::PhysicsOverlay, furniture: Furniture { fragment, overlays: Vec::new() }, records });
	}
	if let Some((_, d, label)) = shown.draft {
		out.push(Piece { kind: Kind::DraftGhost, furniture: Furniture { fragment: d.fragment, overlays: label.into_iter().collect() }, records: d.records });
	}
	out.retain(|p| !p.records.is_empty());
	out
}

/// A compiled take as the page writes it for `take_of` (number arrays; `fps` the take's rate).
pub fn take_value(take: &Take, fps: f64) -> Value {
	let nums = |v: &[f32]| Value::Arr(v.iter().map(|x| Value::Num(*x as f64)).collect());
	let objects = take
		.objects
		.iter()
		.map(|(id, tr)| {
			let mut o = Vec::new();
			if let Some(p) = &tr.pos {
				o.push(("pos".to_string(), nums(p)));
			}
			if let Some(q) = &tr.quat {
				o.push(("quat".to_string(), nums(q)));
			}
			if let Some(v) = &tr.vis {
				o.push(("vis".to_string(), Value::Arr(v.iter().map(|x| Value::Num(*x as f64)).collect())));
			}
			(id.clone(), Value::Obj(o))
		})
		.collect();
	let mut out = Value::obj(vec![
		("schema", Value::str("cozyclay.take.v3")),
		("rig", Value::str(take.rig.clone())),
		("frameCount", Value::Num(take.frame_count as f64)),
		("fps", Value::Num(fps)),
		("bones", Value::Arr(take.bones.iter().map(|b| Value::str(b.clone())).collect())),
		("rot", nums(&take.rot)),
		("hips", nums(&take.hips)),
		("objects", Value::Obj(objects)),
	]);
	if let Some(s) = take.scale {
		out.set("scale", Value::Num(s));
	}
	out
}
