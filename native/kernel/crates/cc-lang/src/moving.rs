//! Things that move over time, written into the fields the Studio already plays (CONTRACT.md 20):
//! - a thing's pins become its travel route, `path` (src/object-path.js): the points are its spot and each pin's
//!   place, the average `speed` makes it arrive at its last pin's frame, and `timing.cuts` pin each pin's frame to
//!   the distance of its place along the route (src/speed-envelope.js), so it is at each place at its frame. A wait
//!   before the first move is a cut at that frame a millionth of the route along. `faceTravel` is face=travel.
//! - `with(b)` becomes `parent` = b's record id, on an object (src/object-travel.js: carried by b's travel) or on a
//!   cast row (src/object-travel.js carriedPointAt, src/props.jsx ObjectCarrier: the person rides b).
//!
//! Then each moving name is told what the document now holds at its frames, read back from the written records
//! (rule 6), and anything the document cannot hold is refused at the line, never dropped (rule 7).

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::Document;
use cc_doc::probe::SceneProbe;
use cc_doc::route::{self, Cut, Placer, Route, Timing, P3, ENVELOPE_POINTS, FPS, MAX_HEIGHT, MAX_POINTS, MAX_SPEED, MIN_SPEED, ROOM_LIMIT};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use crate::run::{Run, State};
use crate::value::{Rec, Thing};

/// How far along its route a thing that waits before its first move has gone by then: the timing pins a frame to a
/// distance above 0 only, so the wait is a millionth of the route.
pub const WAIT_FRACTION: f64 = 1e-6;
/// Told places are rounded to the centimetre; a held place further than this from the asked one is said.
const TOLD: f64 = 0.005;

fn fail(line: u32, name: &str, message: impl Into<String>) -> KernelError {
	KernelError::new(ErrorCode::Script, format!("{name}: {}", message.into())).at_line(line)
}
fn r2(v: f64) -> f64 {
	let r = math::round_to(v, 2);
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
fn place3(p: [f64; 3]) -> String {
	format!("({}, {}, {})", fmt_number(r2(p[0])), fmt_number(r2(p[1])), fmt_number(r2(p[2])))
}
fn place2(x: f64, z: f64) -> String {
	format!("({}, {})", fmt_number(r2(x)), fmt_number(r2(z)))
}

/// A thing's route as asked: the places it passes, in order, each with the frame it is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
	/// (frame, place): the spot at the frame it starts moving (0 when it does not wait), then each new place.
	pub keys: Vec<(f64, [f64; 3])>,
}

/// The distinct places of a thing's spot and pins, with the frame each is reached; a wait before the first move
/// moves the spot's frame. None when it never moves.
pub fn asked_of(t: &Thing, at: [f64; 3]) -> Option<Asked> {
	let same = |a: [f64; 3], b: [f64; 3]| math::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) < 1e-4;
	let mut keys: Vec<(f64, [f64; 3])> = vec![(0.0, at)];
	for p in &t.pins {
		let place = [r2(p.x), r2(p.y), r2(p.z)];
		let last = keys.last().map(|k| k.1).unwrap_or(at);
		if same(last, place) {
			// still: before the first move the start waits until this frame; after the last it changes nothing
			if keys.len() == 1 {
				keys[0].0 = p.frame;
			}
			continue;
		}
		keys.push((p.frame, place));
	}
	if keys.len() < 2 {
		return None;
	}
	Some(Asked { keys })
}

/// The route value the document stores for asked places, in the form src/object-path.js createObjectPath returns,
/// or the sentence that says why the document cannot hold it.
pub fn route_of(asked: &Asked, keep_turn: bool, frame_count: u32) -> Result<Value, String> {
	let last_frame = frame_count as f64 - 1.0;
	if asked.keys.len() > MAX_POINTS {
		return Err(format!("a route holds at most {MAX_POINTS} places; this one has {}", asked.keys.len()));
	}
	for (frame, p) in &asked.keys {
		if p[0].abs() > ROOM_LIMIT || p[2].abs() > ROOM_LIMIT || p[1] < 0.0 || p[1] > MAX_HEIGHT {
			return Err(format!("its place {} at frame {} is outside a route's limits: x and z within -{ROOM_LIMIT}..{ROOM_LIMIT} m, its underside 0 to {MAX_HEIGHT} m high", place3(*p), fmt_number(*frame)));
		}
		if *frame > last_frame {
			return Err(format!("its pin at frame {} is past the timeline's last frame {}", fmt_number(*frame), fmt_number(last_frame)));
		}
	}
	let points: Vec<P3> = asked.keys.iter().map(|(_, p)| P3 { x: p[0], y: p[1], z: p[2] }).collect();
	let curve = route::curve(&points);
	let arrive = asked.keys.last().map(|k| k.0).unwrap_or(0.0);
	let speed = curve.length * FPS / arrive;
	if !(MIN_SPEED..=MAX_SPEED).contains(&speed) {
		return Err(format!(
			"its route is {} m long and reaches its last place at frame {}: {} m/s on average counted from frame 0; the document holds a route of {MIN_SPEED} to {MAX_SPEED} m/s on average",
			fmt_number(r2(curve.length)),
			fmt_number(arrive),
			fmt_number(math::round_to(speed, 3))
		));
	}
	let mut cuts: Vec<Cut> = Vec::new();
	let start = asked.keys[0].0;
	if start > 0.0 {
		cuts.push(Cut { t: start / arrive, d: WAIT_FRACTION });
	}
	for (i, (frame, _)) in asked.keys.iter().enumerate().take(asked.keys.len() - 1).skip(1) {
		cuts.push(Cut { t: frame / arrive, d: curve.cumulative[curve.authored[i]] / curve.length });
	}
	for pair in cuts.windows(2) {
		if pair[1].t <= pair[0].t + 1e-6 || pair[1].d <= pair[0].d + 1e-6 {
			return Err("two of its places are too close in time or along the route for the route's timing (a millionth of its length or of its time)".to_string());
		}
	}
	let timing = if cuts.is_empty() { None } else { Some(Timing { envelopes: vec![vec![1.0; ENVELOPE_POINTS]; cuts.len() + 1], cuts }) };
	let value = route::to_value(&Route { points, marks: Vec::new(), timing, speed, face_travel: !keep_turn, looped: false, extend: false });
	// what the Studio's loader makes of it must be this value again
	match route::create(Some(&value)) {
		Some(back) if route::to_value(&back).to_json() == value.to_json() => Ok(value),
		_ => Err("the route does not survive the Studio's reading of it".to_string()),
	}
}

/// Why a name cannot go with a carrier that has no record (it was deleted after the name was declared with it).
fn gone(name: &str, carrier: &str) -> String {
	format!("goes with {carrier}, which has no record in the scene: del({name}) too, or declare {name} again without with({carrier})")
}

fn object_row_mut<'a>(doc: &'a mut Document, id: &str) -> Option<&'a mut Value> {
	doc.scene_mut()?.get_mut("objects")?.as_arr_mut()?.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}
fn character_row_mut<'a>(doc: &'a mut Document, id: &str) -> Option<&'a mut Value> {
	doc.scene_mut()?.get_mut("stage")?.get_mut("characters")?.as_arr_mut()?.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}

fn moving_thing(t: &Thing) -> bool {
	!t.pins.is_empty() || t.with.is_some() || t.keep_turn
}

/// The value a name had before this eval, when it moved: the script then owns `path` and `parent` of its record
/// and takes them back when the words go.
fn moved_before(before: &State, name: &str) -> bool {
	match before.decls.get(name).map(|d| (*d.value).clone()) {
		Some(Rec::Thing(t)) => moving_thing(&t),
		Some(Rec::Person(p)) => p.with.is_some(),
		_ => false,
	}
}

/// Write `path` and `parent` for every declared name whose words move it, refuse what the document cannot hold at
/// the name's line, and tell each moving name that this eval touched what the document now holds.
/// `ids`: (name, record id) of every bound name; `touched`: the names this eval assigned.
pub fn apply(doc: &mut Document, ids: &[(String, String)], run: &Run, before: &State, touched: &[String], probe: &dyn SceneProbe, notes: &mut Vec<String>) -> KernelResult<()> {
	let id_of = |name: &str| ids.iter().find(|(n, _)| n == name).map(|(_, id)| id.clone());
	let line_of = |name: &str| run.decls.get(name).map(|d| d.line).unwrap_or(0);
	let frame_count = doc.frame_count();
	let mut told: Vec<String> = Vec::new();
	for (name, d) in &run.decls.items {
		let value = (*d.value).clone();
		let owned = moved_before(before, name);
		let is_touched = touched.contains(name);
		match value {
			Rec::Thing(t) => {
				if !moving_thing(&t) && !owned {
					continue;
				}
				let Some(id) = id_of(name) else { continue };
				let row = doc.object_value(&id).cloned();
				let Some(row) = row else { continue };
				if is_touched || owned {
					let at = [row.get("x").and_then(Value::as_f64).unwrap_or(0.0), row.get("y").and_then(Value::as_f64).unwrap_or(0.0), row.get("z").and_then(Value::as_f64).unwrap_or(0.0)];
					let path = match asked_of(&t, at) {
						Some(asked) => route_of(&asked, t.keep_turn, frame_count).map_err(|m| fail(line_of(name), name, m))?,
						None => Value::Null,
					};
					if row.get("path") != Some(&path) && (moving_thing(&t) || owned) {
						if let Some(r) = object_row_mut(doc, &id) {
							r.set("path", path);
						}
					}
				}
				let parent = match &t.with {
					Some(carrier) => Value::str(id_of(carrier).ok_or_else(|| fail(line_of(name), name, gone(name, carrier)))?),
					None => Value::Null,
				};
				if row.get("parent") != Some(&parent) && (t.with.is_some() || owned) {
					if let Some(r) = object_row_mut(doc, &id) {
						r.set("parent", parent);
					}
				}
				if is_touched && moving_thing(&t) {
					told.push(name.clone());
				}
			}
			Rec::Person(p) => {
				if p.with.is_none() && !owned {
					continue;
				}
				let Some(id) = id_of(name) else { continue };
				let parent = match &p.with {
					Some(carrier) => Value::str(id_of(carrier).ok_or_else(|| fail(line_of(name), name, gone(name, carrier)))?),
					None => Value::Null,
				};
				if doc.character_value(&id).and_then(|r| r.get("parent")) != Some(&parent) {
					if let Some(r) = character_row_mut(doc, &id) {
						r.set("parent", parent);
					}
				}
				if is_touched && p.with.is_some() {
					told.push(name.clone());
				}
			}
			_ => {}
		}
	}
	// a thing that goes with itself through others would be placed by no one (the Studio stops at the loop)
	for (name, d) in &run.decls.items {
		if let Rec::Thing(t) = &*d.value {
			let mut seen = vec![name.clone()];
			let mut next = t.with.clone();
			while let Some(carrier) = next {
				if seen.contains(&carrier) {
					return Err(fail(line_of(name), name, format!("goes with {} which goes with it in turn: with() makes no loop", seen[1..].iter().chain(std::iter::once(&carrier)).cloned().collect::<Vec<_>>().join(" -> "))));
				}
				seen.push(carrier.clone());
				next = match run.decls.get(&carrier).map(|d| (*d.value).clone()) {
					Some(Rec::Thing(c)) => c.with.clone(),
					_ => None,
				};
			}
		}
	}
	for name in told {
		notes.push(tell(doc, run, &name, &id_of, probe));
	}
	Ok(())
}

fn frame_text(f: f64) -> String {
	format!("f{}", fmt_number(math::round_to(f, 2)))
}

/// What the document now holds for one moving name, read from its records (rule 6).
fn tell(doc: &Document, run: &Run, name: &str, id_of: &dyn Fn(&str) -> Option<String>, probe: &dyn SceneProbe) -> String {
	let placer = Placer::of(doc);
	let Some(id) = id_of(name) else { return format!("{name}: no record in the scene") };
	let label = |n: &str| format!("{n} ({})", id_of(n).unwrap_or_default());
	match run.decls.get(name).map(|d| (*d.value).clone()) {
		Some(Rec::Thing(t)) => {
			let row = doc.object_value(&id).cloned().unwrap_or(Value::Null);
			let mut parts: Vec<String> = Vec::new();
			let path = row.get("path").filter(|p| !p.is_null());
			if let Some(r) = route::create(path) {
				let c = route::curve(&r.points);
				let take = route::Take::of(doc);
				let asked = asked_of(&t, [row.get("x").and_then(Value::as_f64).unwrap_or(0.0), row.get("y").and_then(Value::as_f64).unwrap_or(0.0), row.get("z").and_then(Value::as_f64).unwrap_or(0.0)]);
				let mut steps: Vec<String> = Vec::new();
				for (i, (frame, want)) in asked.map(|a| a.keys).unwrap_or_default().into_iter().enumerate() {
					let held = route::transform_at(path, frame, take).map(|a| [a.x, a.y, a.z]).unwrap_or(want);
					let off = math::hypot3(held[0] - want[0], held[1] - want[1], held[2] - want[2]);
					let turn = route::transform_at(path, frame, take).and_then(|a| a.rot).map(|r| format!(" turn {}", fmt_number(math::round(crate::records::wrap_angle(r))))).unwrap_or_default();
					let when = if i == 0 && frame > 0.0 { format!("f0-{}", frame_text(frame)) } else { frame_text(frame) };
					steps.push(format!("{when} {}{turn}{}", place3(held), if off > TOLD { format!(" (asked {})", place3(want)) } else { String::new() }));
				}
				let arrive = route::arrival_frame(&r, &c, take).unwrap_or(0.0);
				// a route of a thing that goes with another is in the frame of that thing as it is declared
				let on = t.with.as_ref().map(|w| format!(" on {w} as {w} is declared")).unwrap_or_default();
				parts.push(format!("route{on} {} m: {}; still after {}{}", fmt_number(r2(c.length)), steps.join(" -> "), frame_text(arrive), if r.face_travel { ", faces its way of travel" } else { ", keeps its own turn" }));
			} else if !t.pins.is_empty() {
				parts.push("its pins never leave its spot: it stands still (no route)".to_string());
			}
			if let Some(carrier) = &t.with {
				let frames = route::carried_key_frames(doc, &id);
				if frames.is_empty() {
					parts.push(format!("goes with {} over the whole timeline; {carrier} does not move", label(carrier)));
				} else {
					let at = |f: f64| placer.world_at(&id, f).map(|m| route::apply(&m, [0.0, 0.0, 0.0]));
					let steps: Vec<String> = frames.iter().filter_map(|f| at(*f).map(|p| format!("{} {}", frame_text(*f), place3(p)))).collect();
					parts.push(format!("goes with {} over the whole timeline: its spot {}", label(carrier), steps.join(" -> ")));
				}
			}
			format!("{name}: {}", parts.join("; "))
		}
		Some(Rec::Person(p)) => {
			let carrier = p.with.clone().unwrap_or_default();
			let cid = id_of(&carrier).unwrap_or_default();
			let frames = route::carried_key_frames(doc, &cid);
			let character = doc.characters().into_iter().find(|c| c.id == id);
			let spot = |f: f64| -> Option<[f64; 3]> {
				let c = character.as_ref()?;
				let own = if c.is_box_person() { probe.placement_at(c, f).ok().map(|pl| [pl.x, pl.y, pl.z]) } else { Some([c.x, c.y, c.z]) }?;
				Some(match placer.carry_at(&cid, f) {
					Some(m) => route::apply(&m, own),
					None => own,
				})
			};
			let whose = if character.as_ref().is_some_and(|c| c.is_box_person()) { "its spot" } else { "its row's spot (its body motion goes with it)" };
			if frames.is_empty() {
				return format!("{name}: rides {} over the whole timeline; {carrier} does not move", label(&carrier));
			}
			let steps: Vec<String> = frames.iter().filter_map(|f| spot(*f).map(|s| format!("{} {}", frame_text(*f), place2(s[0], s[2])))).collect();
			format!("{name}: rides {} over the whole timeline, its pins on {carrier} as {carrier} is declared: {whose} {}", label(&carrier), steps.join(" -> "))
		}
		_ => format!("{name}: nothing moves it"),
	}
}
