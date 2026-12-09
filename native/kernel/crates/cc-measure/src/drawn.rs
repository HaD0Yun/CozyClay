//! What the kernel's pictures draw of the records it does not measure, as the `notMeasured` rows say it (rule 7).
//! Language lane `lang-effect`.
//!
//! Every picture the kernel draws is the Studio's picture of the document: the plan from above, a shot, each tile of a
//! sheet and a video (cozykernel, the document through cc-view's draw list on cc-gpu: a sculpt's parts as cc-shape
//! builds them, an effect's particles as src/effects/simulate.js places them; lane plan-picture moved the plan there
//! from a diagram of boxes). The rows of `Document::uninterpreted` (and crate cc-body's) were written when the kernel
//! drew only that diagram; here each row that said "not drawn" (an effect, a sculpt, any other object, a figure, a shot
//! with no key) says what the pictures draw.
//! Every sentence is read from the record's own fields; no kind of effect or shape has a sentence of its own (the
//! empty and the light keep the JS's own branch, props.jsx `EmptyMarker` and `SceneLight`).

use cc_doc::model::{Document, Uninterpreted};
use cc_doc::Value;

/// The renderer of an effect record (src/effects/effect-record.js `EFFECT_KIND`).
pub const EFFECT_RENDERER: &str = "effect";
/// Who draws the pictures, as every sentence here names them.
const PICTURES: &str = "the plan, shot pictures, sheets and videos (cozykernel, on the GPU)";
/// Who draws the pictures through a shot's camera (the plan looks from above, through no shot).
const THROUGH_SHOTS: &str = "shot pictures, sheets and videos (cozykernel, on the GPU)";

/// `isEffectivelyHidden(record, objects, [])` (src/object-hidden.js): the record or an object above it is hidden (as
/// the effects' simulation reads it, effectSceneOf).
pub fn effectively_hidden(objects: &[Value], record: &Value) -> bool {
	hidden_with(objects, &[], record)
}

/// `isEffectivelyHidden(record, objects, characters)` (src/object-hidden.js): the record, an object above it or a
/// figure carrying any of them is hidden.
pub fn hidden_with(objects: &[Value], characters: &[Value], record: &Value) -> bool {
	let by_id = |id: &str| objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id));
	let character_hidden = |id: &str| characters.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(id) && c.get("hidden").and_then(Value::as_bool) == Some(true));
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(record);
	while let Some(c) = current {
		let mut c = c;
		if let Some(id) = c.get("id").and_then(Value::as_str) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
			c = by_id(id).unwrap_or(c);
		}
		if c.get("hidden").and_then(Value::as_bool) == Some(true) {
			return true;
		}
		if c.path(&["attach", "characterId"]).and_then(Value::as_str).is_some_and(character_hidden) {
			return true;
		}
		current = c.get("parent").and_then(Value::as_str).and_then(by_id);
	}
	false
}

fn present(row: &Value, key: &str) -> bool {
	row.get(key).is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)))
}

fn num(v: f64) -> String {
	cc_doc::json::fmt_number(cc_doc::math::round(v * 1000.0) / 1000.0)
}

/// The `notMeasured` sentence of an effect record: what it is, what draws it and where, read from its fields.
pub fn effect_reason(objects: &[Value], row: &Value) -> String {
	let effect = row.get("effect");
	let field = |k: &str| effect.and_then(|e| e.get(k));
	let preset = field("preset").and_then(Value::as_str).unwrap_or("smoke");
	let trail = preset == "trail";
	let n = |k: &str| field(k).and_then(Value::as_f64);
	let what = if trail {
		format!("an effect ({preset}, a ribbon {} m wide)", num(n("width").unwrap_or(0.0)))
	} else {
		format!("an effect ({preset}, {} particles a second, each {} s)", num(n("rate").unwrap_or(0.0)), num(n("life").unwrap_or(0.0)))
	};
	if effectively_hidden(objects, row) {
		return format!("{what}: hidden, so no picture draws it; no fact measures it");
	}
	if !trail && n("rate") == Some(0.0) {
		return format!("{what}: rate 0, so it emits nothing and no picture shows it; no fact measures it");
	}
	if n("opacity") == Some(0.0) {
		return format!("{what}: opacity 0, so no picture shows it; no fact measures it");
	}
	// the simulation decides what there is to draw (a particle under the floor is gone, a trail draws only as it moves)
	let mark = if trail { "the ribbon the Studio's simulation gives it along the way it moves" } else { "the particles the Studio's simulation gives it" };
	let place = if present(row, "attach") { "from the record's own numbers, not on the bone it rides" } else { "where the record is at each frame, while it is shown" };
	format!("{what}: {PICTURES} draw {mark}, {place}; no fact measures it")
}

/// `EMPTY_KIND` and `LIGHT_KIND` (src/scene-objects.js, src/object-look.js): the two renderers props.jsx draws as no
/// mesh of their own (an empty as the editor's marker, a light as the light it gives), the JS's own branch.
const EMPTY_RENDERER: &str = "empty";
const LIGHT_RENDERER: &str = "light";
/// The end of a row `Document::uninterpreted` and crate cc-body write when the kernel drew only a diagram of boxes.
const NOT_DRAWN: &str = ", not drawn";
/// The row of a shot with no camera key, as `Document::uninterpreted` writes it.
const NO_KEY_SHOT: &str = "no camera key: its camera is not sampled, its framing not measured, and it cannot be drawn";

/// What the pictures draw of an object record the kernel does not measure (not an effect), read from its fields:
/// nothing when it, an object above it or a figure carrying it is hidden; an empty's glow halo only (props.jsx draws an empty as the
/// editor's marker); a light's light (and its glow halo); anything else where it is at each frame, while shown.
fn object_drawn(objects: &[Value], characters: &[Value], row: &Value) -> String {
	if hidden_with(objects, characters, row) {
		return "hidden, so no picture draws it".to_string();
	}
	let renderer = row.get("renderer").and_then(Value::as_str).unwrap_or("");
	let glow = row.get("glow").is_some_and(|g| g.as_obj().is_some());
	match renderer {
		EMPTY_RENDERER if glow => format!("{PICTURES} draw its glow's halo where it is at each frame, while it glows (an empty itself is the editor's mark)"),
		EMPTY_RENDERER => "no picture draws it (an empty is the editor's mark)".to_string(),
		LIGHT_RENDERER => format!("{PICTURES} light the scene with it{}, while it is shown", if glow { " and draw its glow's halo" } else { "" }),
		_ => format!("{PICTURES} draw it where it is at each frame, while it is shown"),
	}
}

/// The `notMeasured` rows with the sentences of effect, sculpt and other object records, figures and shots made true
/// of the pictures the kernel draws now (a sculpt a human project measures by its bounding box has
/// `crate::body::not_measured`'s own row).
pub fn told(doc: &Document, rows: Vec<Uninterpreted>) -> Vec<Uninterpreted> {
	let objects: Vec<Value> = doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let cast = doc.characters();
	let figures: Vec<Value> = doc.scene().and_then(|s| s.path(&["stage", "characters"])).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	rows.into_iter()
		.map(|u| {
			let reason = match u.what.as_str() {
				"object" => {
					let Some(row) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(u.id.as_str())) else { return u };
					let renderer = row.get("renderer").and_then(Value::as_str).unwrap_or("");
					if renderer == EFFECT_RENDERER {
						effect_reason(&objects, row)
					} else if let Some(head) = u.reason.strip_suffix(NOT_DRAWN) {
						let drawn = object_drawn(&objects, &figures, row);
						// a sculpt not all boxes: the pictures draw its parts
						let drawn = if renderer == "sculpt" && u.reason.starts_with("a part that is not a plain box") { drawn.replace("draw it where", "draw its parts where") } else { drawn };
						format!("{head}; {drawn}")
					} else if renderer == "sculpt" && u.reason.contains("drawn there as its bounding box (its parts are not plain boxes)") {
						u.reason.replace("drawn there as its bounding box (its parts are not plain boxes)", &format!("drawn there with its parts by {PICTURES} (the kernel reads it as its bounding box: its parts are not plain boxes),"))
					} else {
						return u;
					}
				}
				// a figure the kernel does not read is drawn by the pictures as the page draws it; an imported rig's
				// mesh is not (cc-view does not port its retarget), so its row stays as written
				"character" if !u.reason.starts_with("an imported rig") => {
					let Some(head) = u.reason.strip_suffix(NOT_DRAWN) else { return u };
					let hidden = cast.iter().any(|c| c.id == u.id && c.hidden);
					let drawn = if hidden { "hidden, so no picture draws it".to_string() } else { format!("{PICTURES} draw its figure") };
					format!("{head}; {drawn}")
				}
				// a shot no key poses: the pictures through it take the shot camera's preset framing
				// (shot_camera.rs `seed_shot_camera`, ShotRig's `medium` around the active figure)
				"shot" if u.reason == NO_KEY_SHOT => format!("no camera key: its camera is not sampled and its framing not measured; {THROUGH_SHOTS} draw it through the shot camera's preset framing (medium, around the active figure), which no key moves"),
				_ => return u,
			};
			Uninterpreted { reason, ..u }
		})
		.collect()
}
