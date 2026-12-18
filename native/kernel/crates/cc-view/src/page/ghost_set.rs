//! Port of `src/ghost-set.js` (258 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Ported: `rideIds`, `takeTracks`, and the choices `GhostSet.update` makes per slot (which slot shows which entry, its
//! colour and opacity, the render orders of the depth twin and the colour, whether it re-poses). The slots' meshes are
//! view_ghosts_draw.rs (lane page-overlays); what follows was the earlier lane's note: the
//! slots' meshes themselves (a clone of the live rig posed by character-playback.js `playTakeFrame` from a take v3,
//! and the carried records' meshes, `propSources`): a take v3's playback is motion3's, which neither cc-motion nor
//! the scene lane plays, and the corpus has no ghost on (the setting is off by default). `renderWithGhosts` (the
//! contact sheet's ghosts) is the picture group's capture path.
#![allow(dead_code)]

use crate::page::view_ghosts::{ghost_look, GhostEntry};
use cc_doc::json::Value;

/// JS `GHOST_ORDER`: ghosts draw after the other see-through things, nearest in time first.
pub const GHOST_ORDER: f64 = 40.0;

fn truthy(v: Option<&Value>) -> bool {
	v.is_some_and(crate::page::view_ghosts::truthy)
}

/// JS key of a record id as `new Set` and `Map` hold it: the value's JSON text (ids are strings in the documents).
fn id_key(v: Option<&Value>) -> String {
	v.map_or("undefined".into(), Value::to_json)
}

/// JS `rideIds(objects, take)`: ids of the records a character's take moves (its `objects` tracks with `pos`) and
/// everything grouped under them, in record order, hidden ones left out.
pub fn ride_ids(objects: &[Value], take: &Value) -> Vec<Value> {
	let moved: Vec<String> = take.get("objects").and_then(Value::as_obj).unwrap_or(&[]).iter().filter(|(_, t)| truthy(t.get("pos"))).map(|(id, _)| Value::str(id.clone()).to_json()).collect();
	if moved.is_empty() {
		return Vec::new();
	}
	// new Map(objects.map(o => [o.id, o])): the last record of an id wins
	let by_id = |key: &str| objects.iter().rev().find(|o| id_key(o.get("id")) == key);
	fn rides<'a>(o: Option<&'a Value>, seen: &mut Vec<String>, moved: &[String], by_id: &dyn Fn(&str) -> Option<&'a Value>) -> bool {
		let Some(o) = o else { return false };
		let id = id_key(o.get("id"));
		if seen.contains(&id) {
			return false;
		}
		seen.push(id.clone());
		moved.contains(&id) || rides(by_id(&id_key(o.get("parent"))), seen, moved, by_id)
	}
	objects
		.iter()
		.filter(|o| !truthy(o.get("hidden")) && rides(Some(o), &mut Vec::new(), &moved, &by_id))
		.map(|o| o.get("id").cloned().unwrap_or(Value::Null))
		.collect()
}

/// JS `takeTracks(take)`: the take's own object tracks as object-travel.js reads them, `{ frameCount, ...track }`.
pub fn take_tracks(take: &Value) -> Vec<(String, Value)> {
	let frame_count = take.get("frameCount").cloned();
	take.get("objects")
		.and_then(Value::as_obj)
		.unwrap_or(&[])
		.iter()
		.map(|(id, track)| {
			let mut fields: Vec<(String, Value)> = Vec::new();
			fields.push(("frameCount".into(), frame_count.clone().unwrap_or(Value::Null)));
			if let Some(own) = track.as_obj() {
				for (k, v) in own {
					if let Some(slot) = fields.iter_mut().find(|(name, _)| name == k) {
						slot.1 = v.clone();
					} else {
						fields.push((k.clone(), v.clone()));
					}
				}
			}
			if frame_count.is_none() && !track.as_obj().is_some_and(|o| o.iter().any(|(k, _)| k == "frameCount")) {
				// `{ frameCount: undefined, ...track }`: JSON leaves an undefined field out
				fields.retain(|(k, _)| k != "frameCount");
			}
			(id.clone(), Value::Obj(fields))
		})
		.collect()
}

/// What one slot shows after `GhostSet.update` (the slot at index i takes entry i).
#[derive(Debug, Clone, PartialEq)]
pub struct SlotLook {
	pub visible: bool,
	/// The material colour: the look's colour times 1.3 (linear, as three.js `Color.multiplyScalar`), `[r, g, b]`.
	pub color: [f64; 3],
	pub opacity: f64,
	/// The depth twin's render order; the colour mesh draws at order + 1.
	pub order: f64,
	/// The frame it is posed at.
	pub f: f64,
	/// Whether this update re-posed it (its frame, take or tracks changed).
	pub posed: bool,
}

/// A slot's memory across updates: its frame and which take and tracks it was posed from (JS `slot.f`, `slot.take`,
/// `slot.tracks`; the take and tracks by identity in the JS, by a caller's token here).
#[derive(Debug, Clone, Default)]
pub struct Slot {
	pub f: Option<f64>,
	pub take: Option<u64>,
	pub tracks: Option<u64>,
	pub order: Option<f64>,
}

/// three.js `Color.set("#rrggbb")` in the linear working space (sRGB hex to linear), times `scale`.
pub fn hex_color_times(hex: &str, scale: f64) -> [f64; 3] {
	let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
	let c = |shift: u32| {
		let s = ((v >> shift) & 255) as f64 / 255.0;
		let lin = if s < 0.04045 { s * 0.0773993808 } else { cc_doc::math::pow(s * 0.9478672986 + 0.0521327014, 2.4) };
		lin * scale
	};
	[c(16), c(8), c(0)]
}

/// `GhostSet.update({ entries, take, ... count })` over `slots` (grown to the entries as `addSlot` does): per slot what
/// it shows. `take`, `tracks`: the take's and the prop tracks' identities (None: no take, so no entries).
pub fn update_slots(slots: &mut Vec<Slot>, entries: &[GhostEntry], take: Option<u64>, tracks: Option<u64>, has_rig: bool, count: f64) -> Vec<SlotLook> {
	let entries: &[GhostEntry] = if !has_rig || take.is_none() { &[] } else { entries };
	while slots.len() < entries.len() {
		slots.push(Slot::default());
	}
	let mut out = Vec::new();
	for (i, slot) in slots.iter_mut().enumerate() {
		let Some(entry) = entries.get(i) else {
			out.push(SlotLook { visible: false, color: [0.0; 3], opacity: 0.0, order: slot.order.unwrap_or(f64::NAN), f: slot.f.unwrap_or(f64::NAN), posed: false });
			continue;
		};
		let (hex, opacity) = ghost_look(entry.side, entry.rank, count);
		let order = GHOST_ORDER + 2.0 * i as f64;
		slot.order = Some(order);
		let same = slot.f == Some(entry.f) && slot.take == take && slot.tracks == tracks;
		if !same {
			slot.f = Some(entry.f);
			slot.take = take;
			slot.tracks = tracks;
		}
		out.push(SlotLook { visible: true, color: hex_color_times(hex, 1.3), opacity, order, f: entry.f, posed: !same });
	}
	out
}
