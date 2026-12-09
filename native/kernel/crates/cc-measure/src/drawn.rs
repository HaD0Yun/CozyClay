//! What the kernel's pictures draw of the records it does not measure, as the `notMeasured` rows say it (rule 7).
//! Language lane `lang-effect`.
//!
//! The kernel draws two kinds of picture: the plan (cc-render, a diagram from above of what it measures: boxes, a
//! sculpt read by its bounding box as that box) and the Studio's pictures through the shot cameras, a shot, each
//! tile of a sheet and a video (cozykernel, the document through cc-view's draw list on cc-gpu: a sculpt's parts as
//! cc-shape builds them, an effect's particles as src/effects/simulate.js places them). The rows of
//! `Document::uninterpreted` were written when the kernel drew only the plan; here an effect's row and a sculpt's row
//! say what each picture draws. Every sentence is read from the record's own fields; no kind of effect or shape has
//! a sentence of its own.

use cc_doc::model::{Document, Uninterpreted};
use cc_doc::Value;

/// The renderer of an effect record (src/effects/effect-record.js `EFFECT_KIND`).
pub const EFFECT_RENDERER: &str = "effect";
/// Who draws the pictures through the shot cameras, as every sentence here names them.
const PICTURES: &str = "shot pictures, sheets and videos (cozykernel, on the GPU)";

/// `isEffectivelyHidden(record, objects, [])` (src/object-hidden.js): the record or an object above it is hidden.
pub fn effectively_hidden(objects: &[Value], record: &Value) -> bool {
	let by_id = |id: &str| objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id));
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(record);
	while let Some(c) = current {
		if let Some(id) = c.get("id").and_then(Value::as_str) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
		}
		let c = c.get("id").and_then(Value::as_str).and_then(by_id).unwrap_or(c);
		if c.get("hidden").and_then(Value::as_bool) == Some(true) {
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
	format!("{what}: {PICTURES} draw {mark}, {place}; the plan does not draw it; no fact measures it")
}

/// The `notMeasured` rows with the sentences of effect and sculpt records made true of the pictures the kernel draws
/// now. `bounded`: the ids of the sculpts a human project measures by their bounding box (their row is
/// `crate::body::not_measured`'s own).
pub fn told(doc: &Document, rows: Vec<Uninterpreted>) -> Vec<Uninterpreted> {
	let objects: Vec<Value> = doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	rows.into_iter()
		.map(|u| {
			if u.what != "object" {
				return u;
			}
			let Some(row) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(u.id.as_str())) else { return u };
			let renderer = row.get("renderer").and_then(Value::as_str).unwrap_or("");
			let reason = if renderer == EFFECT_RENDERER {
				effect_reason(&objects, row)
			} else if renderer == "sculpt" && u.reason == "a part that is not a plain box: carried; not measured, not drawn" {
				format!("a part that is not a plain box: carried; not measured; the plan does not draw it; {PICTURES} draw its parts")
			} else if renderer == "sculpt" && u.reason.contains("drawn there as its bounding box (its parts are not plain boxes)") {
				u.reason.replace("drawn there as its bounding box (its parts are not plain boxes)", &format!("the plan draws its bounding box there (its parts are not plain boxes), {PICTURES} its parts,"))
			} else {
				return u;
			};
			Uninterpreted { reason, ..u }
		})
		.collect()
}
