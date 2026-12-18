//! The declarations after a page's own edit (CONTRACT.md 5): the records are the truth. When a `patch` changed a
//! record a name binds, the declared value follows where the edit maps to it (a moved or turned thing, a moved or
//! turned person, its posture, colour, size or pins, a shot's range), and the name is marked `edited` so the scene
//! as script says its line is no longer what the record holds (rule 7). A removed record removes its name.

use cc_doc::model::{Document, KERNEL_BLOCK_KEY};
use cc_doc::Value;

use crate::value::{rec_from_value, rec_to_value, Pin, Rec};

fn records<'a>(doc: &'a Document, path: &[&str]) -> &'a [Value] {
	doc.scene().and_then(|s| s.path(path)).and_then(Value::as_arr).unwrap_or(&[])
}
fn find<'a>(list: &'a [Value], id: &str) -> Option<&'a Value> {
	list.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}
fn num(v: &Value, k: &str) -> Option<f64> {
	v.get(k).and_then(Value::as_f64)
}

/// The fields of a rig figure's row its script line says (CONTRACT-HUMAN.md 3.1): an edit of any other field (the
/// take a motion installs, the pins a motion clears) leaves the line true.
const RIG_OWNED: [&str; 8] = ["x", "y", "z", "rot", "tint", "scale", "model", "hidden"];

/// The declared value a bound record now stands for, from the value before and the record after.
fn follow(value: &Rec, record: &Value) -> Rec {
	match value {
		Rec::Thing(t) => {
			let mut t = t.clone();
			t.at = [num(record, "x").unwrap_or(t.at[0]), num(record, "y").unwrap_or(t.at[1]), num(record, "z").unwrap_or(t.at[2])];
			t.turn = num(record, "rot").unwrap_or(t.turn);
			Rec::Thing(t)
		}
		Rec::Person(p) => {
			let mut p = p.clone();
			p.at = [num(record, "x").unwrap_or(p.at[0]), num(record, "z").unwrap_or(p.at[1])];
			p.face = num(record, "rot").unwrap_or(p.face);
			if p.rig {
				// a rig figure's posture and travel are its take's, not the script's
				p.color = record.get("tint").and_then(Value::as_str).map(str::to_string);
				if let Some(scale) = num(record, "scale") {
					p.scale = if scale == 1.0 && p.scale.is_none() { None } else { Some(scale) };
				}
				return Rec::Person(p);
			}
			if let Some(posture) = record.get("posture").and_then(Value::as_str) {
				p.posture = posture.to_string();
			}
			p.color = record.get("tint").and_then(Value::as_str).map(str::to_string);
			if let Some(scale) = num(record, "scale") {
				p.scale = if scale == 1.0 && p.scale.is_none() { None } else { Some(scale) };
			}
			let before = p.pins.clone();
			p.pins = record
				.path(&["layer", "waypoints"])
				.and_then(Value::as_arr)
				.unwrap_or(&[])
				.iter()
				.map(|w| {
					let frame = num(w, "frame").unwrap_or(0.0);
					let own_y = before.iter().find(|b| b.frame == frame).and_then(|b| b.y);
					Pin { frame, x: num(w, "x").unwrap_or(0.0), z: num(w, "z").unwrap_or(0.0), posture: w.get("posture").and_then(Value::as_str).map(str::to_string), face: num(w, "heading"), y: own_y.and(num(w, "y")) }
				})
				.collect();
			Rec::Person(p)
		}
		Rec::Motion(m) => Rec::Motion(m.clone()),
		Rec::Shot(s) => {
			let mut s = s.clone();
			if let (Some(a), Some(b)) = (num(record, "startFrame"), num(record, "endFrame")) {
				s.start = a;
				s.end = b + 1.0;
			}
			Rec::Shot(s)
		}
	}
}

/// Bring the kernel block in line with a page's edit from `before` to `doc`.
pub fn after_patch(before: &Document, doc: &mut Document) {
	let Some(rows) = doc.scene().and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "names"])).and_then(Value::as_arr).map(|r| r.to_vec()) else { return };
	let mut out = Vec::new();
	let mut changed = false;
	for row in rows {
		let (Some(kind), Some(id)) = (row.get("kind").and_then(Value::as_str), row.get("id").and_then(Value::as_str)) else {
			out.push(row);
			continue;
		};
		let path: &[&str] = match kind {
			"thing" => &["objects"],
			"person" => &["stage", "characters"],
			"shot" => &["shotDocument", "shots"],
			_ => {
				// a motion ask is no record: a page's edit does not reach it
				out.push(row);
				continue;
			}
		};
		let rig = row.get("value").and_then(|v| v.get("figure")).and_then(Value::as_str) == Some("rig");
		let (old, new) = (find(records(before, path), id), find(records(doc, path), id));
		match (old, new) {
			(_, None) => changed = true, // the record is gone: so is its name
			(Some(o), Some(n)) if o != n && (!rig || RIG_OWNED.iter().any(|k| o.get(k) != n.get(k))) => {
				let mut row = row.clone();
				if let Some(value) = row.get("value").and_then(rec_from_value) {
					row.set("value", rec_to_value(&follow(&value, n)));
				}
				row.set("edited", Value::Bool(true));
				out.push(row);
				changed = true;
			}
			_ => out.push(row),
		}
	}
	if changed {
		if let Some(block) = doc.scene_mut().and_then(|s| s.get_mut("stage")).and_then(|s| s.get_mut(KERNEL_BLOCK_KEY)) {
			// a name whose value was the same value as another's is no longer one with it once either is edited
			let names: Vec<String> = out.iter().filter_map(|r| r.get("name").and_then(Value::as_str).map(str::to_string)).collect();
			let edited: Vec<String> = out.iter().filter(|r| r.get("edited").is_some()).filter_map(|r| r.get("name").and_then(Value::as_str).map(str::to_string)).collect();
			for row in out.iter_mut() {
				let stale = row.get("sameAs").and_then(Value::as_str).map(|s| !names.contains(&s.to_string()) || edited.contains(&s.to_string()) || row.get("edited").is_some()).unwrap_or(false);
				if stale {
					row.remove("sameAs");
				}
			}
			block.set("names", Value::Arr(out));
		}
	}
}
