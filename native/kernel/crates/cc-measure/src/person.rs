//! How a box person meets the set over its whole path: src/box-person-path.js, the same constants, samples,
//! grouping and sentences, against the set of the document's boxes (set.rs) instead of a drawn page.

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::{CharacterRecord, Posture};
use cc_doc::probe::{Placement, Rest};
use cc_doc::Value;

use crate::geom::V3;
use crate::path::{self, person_box};
use crate::set::{js_slice, Interval, Set};
use crate::{Fact, FactKind};

/// The three questions src/box-person-path.js asks of a set view (column, along, front) and the label it names an
/// object by: answered from the document's boxes (`Set`) or from what the page draws (cc-measure page.rs).
pub trait SetQuery {
	fn column(&self, x: f64, z: f64) -> Vec<Interval>;
	fn along(&self, origin: V3, dir_xz: (f64, f64), far: f64) -> Vec<(String, f64)>;
	fn front(&self, id: &str) -> Option<f64>;
	fn label(&self, id: Option<&str>) -> String;
}

impl SetQuery for Set {
	fn column(&self, x: f64, z: f64) -> Vec<Interval> {
		Set::column(self, x, z)
	}
	fn along(&self, origin: V3, dir_xz: (f64, f64), far: f64) -> Vec<(String, f64)> {
		Set::along(self, origin, dir_xz, far)
	}
	fn front(&self, id: &str) -> Option<f64> {
		Set::front(self, id)
	}
	fn label(&self, id: Option<&str>) -> String {
		Set::label(self, id)
	}
}

/// A surface this close to the body's underside carries it; an overlap deeper than this is one. Metres.
pub const TOUCH: f64 = 0.03;
/// How far behind a seated figure's back its seat is looked for, metres.
pub const BEHIND: f64 = 1.0;
/// The path is measured every this many frames, and at each pin's frame and the frame before it.
pub const FRAME_STEP: u32 = 4;
/// Facts told per figure, earliest first.
pub const PER_FIGURE: usize = 10;
/// Edge rows of the sample grid sit this far inside the box's footprint, metres.
pub const INSET: f64 = 0.03;

fn r2(v: f64) -> f64 {
	math::round(v * 100.0) / 100.0
}
fn wrap(deg: f64) -> f64 {
	let d = ((deg + 180.0) % 360.0 + 360.0) % 360.0 - 180.0;
	if d == -180.0 {
		180.0
	} else {
		d
	}
}
/// The highest surface a sitting or lying figure rests on when no height is given, metres.
fn rest_reach(posture: Posture) -> Option<f64> {
	match posture {
		Posture::Sit => Some(0.9),
		Posture::Lie => Some(1.2),
		Posture::Stand => None,
	}
}
fn part_name(posture: Posture) -> &'static str {
	match posture {
		Posture::Stand => "feet",
		Posture::Sit => "base",
		Posture::Lie => "body",
	}
}
fn posture_word(posture: Posture) -> &'static str {
	match posture {
		Posture::Stand => "standing",
		Posture::Sit => "sitting",
		Posture::Lie => "lying",
	}
}

/// The sample grid over the footprint of the box in `posture`: (x, z) in its own frame, and the box's height.
pub fn body_samples(posture: Posture) -> (Vec<(f64, f64)>, f64) {
	let (min, max) = person_box(posture);
	let height = max[1] - min[1];
	let spread = |lo: f64, hi: f64, n: usize| -> Vec<f64> { (0..n).map(|i| lo + INSET + (i as f64 * (hi - lo - 2.0 * INSET)) / (n as f64 - 1.0)).collect() };
	let along = (math::ceil((max[2] - min[2]) / 0.4) + 1.0).max(3.0) as usize;
	let zs = spread(min[2], max[2], along);
	let mut out = Vec::new();
	for x in spread(min[0], max[0], 3) {
		for z in &zs {
			out.push((x, *z));
		}
	}
	(out, height)
}

fn to_world(x: f64, z: f64, heading: f64, sample: (f64, f64), scale: f64) -> (f64, f64) {
	let a = heading * math::PI / 180.0;
	let (s, c) = (math::sin(a), math::cos(a));
	let (sx, sz) = (sample.0 * scale, sample.1 * scale);
	(x + sx * c + sz * s, z - sx * s + sz * c)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
	On,
	In,
	Over,
}
impl How {
	fn as_str(self) -> &'static str {
		match self {
			How::On => "on",
			How::In => "in",
			How::Over => "over",
		}
	}
}

#[derive(Clone, Debug)]
struct RestOf {
	how: How,
	id: Option<String>,
	gap: f64,
}

fn rest_of(column: &[Interval], y: f64) -> RestOf {
	let (mut id, mut top): (Option<&str>, f64) = (None, 0.0);
	for iv in column {
		if iv.bottom <= y + TOUCH && iv.top > top {
			id = Some(&iv.id);
			top = iv.top;
		}
	}
	let id = id.map(str::to_string);
	if (top - y).abs() <= TOUCH {
		RestOf { how: How::On, id, gap: 0.0 }
	} else if top > y {
		RestOf { how: How::In, id, gap: 0.0 }
	} else {
		RestOf { how: How::Over, id, gap: y - top }
	}
}

/// src/box-person-path.js restHeight over the set.
pub fn rest_height<S: SetQuery + ?Sized>(set: &S, posture: Posture, x: f64, z: f64, heading: f64, scale: f64) -> Rest {
	let Some(reach) = rest_reach(posture) else { return Rest { y: 0.0, on: None } };
	let (samples, _) = body_samples(posture);
	let columns: Vec<Vec<Interval>> = samples
		.iter()
		.map(|s| {
			let (wx, wz) = to_world(x, z, heading, *s, scale);
			set.column(wx, wz)
		})
		.collect();
	let mut tops = vec![0.0];
	for column in &columns {
		for iv in column {
			if iv.top > TOUCH && iv.top <= reach {
				tops.push(iv.top);
			}
		}
	}
	let (mut best_y, mut best_carried, mut best_on): (f64, i64, Option<String>) = (0.0, -1, None);
	for top in tops {
		let mut by: Vec<(Option<String>, i64)> = Vec::new();
		for column in &columns {
			let rest = rest_of(column, top);
			if rest.how == How::On {
				match by.iter_mut().find(|(id, _)| *id == rest.id) {
					Some(slot) => slot.1 += 1,
					None => by.push((rest.id, 1)),
				}
			}
		}
		let carried: i64 = by.iter().map(|(_, n)| n).sum();
		if carried > best_carried || (carried == best_carried && top > best_y) {
			best_y = top;
			best_carried = carried;
			let mut sorted = by.clone();
			sorted.sort_by(|a, b| b.1.cmp(&a.1));
			best_on = sorted.into_iter().next().and_then(|(id, _)| id);
		}
	}
	Rest { y: r2(best_y), on: best_on }
}

/// One placement of a figure measured against the set.
#[derive(Clone, Debug)]
struct Measured {
	posture: Posture,
	y: f64,
	x: f64,
	z: f64,
	rests: Vec<RestOf>,
	/// (object id, deepest overlap), in the order first met.
	inside: Vec<(String, f64)>,
	/// (seat id, angle deg, back gap m).
	seat: Option<(String, Option<f64>, Option<f64>)>,
}

fn measure<S: SetQuery + ?Sized>(place: &Placement, scale: f64, set: &S) -> Measured {
	let posture = place.posture;
	let y = if place.y.is_finite() { place.y } else { 0.0 };
	let (samples, height) = body_samples(posture);
	let mut rests = Vec::new();
	let mut inside: Vec<(String, f64)> = Vec::new();
	for s in &samples {
		let (wx, wz) = to_world(place.x, place.z, place.heading, *s, scale);
		let column = set.column(wx, wz);
		rests.push(rest_of(&column, y));
		for iv in &column {
			let depth = iv.top.min(y + height * scale) - iv.bottom.max(y + 0.0 * scale);
			if depth <= TOUCH {
				continue;
			}
			match inside.iter_mut().find(|(id, _)| *id == iv.id) {
				Some(slot) => slot.1 = slot.1.max(depth),
				None => inside.push((iv.id.clone(), depth)),
			}
		}
	}
	let mut m = Measured { posture, y: r2(y), x: place.x, z: place.z, rests, inside, seat: None };
	if posture != Posture::Sit {
		return m;
	}
	let mut count: Vec<(String, usize)> = Vec::new();
	for rest in &m.rests {
		if let (Some(id), true) = (&rest.id, rest.how != How::Over) {
			match count.iter_mut().find(|(i, _)| i == id) {
				Some(slot) => slot.1 += 1,
				None => count.push((id.clone(), 1)),
			}
		}
	}
	count.sort_by(|a, b| b.1.cmp(&a.1));
	let Some((seat, _)) = count.into_iter().next() else { return m };
	let front = set.front(&seat);
	let a = place.heading * math::PI / 180.0;
	let back = (-math::sin(a), -math::cos(a));
	let behind = -person_box(Posture::Sit).0[2] * scale;
	let mut distances = Vec::new();
	for h in [0.2, 0.45, 0.7] {
		for (id, distance) in set.along([place.x, y + h * scale, place.z], back, behind + BEHIND) {
			if id == seat {
				distances.push(distance);
			}
		}
	}
	let angle = front.map(|f| math::round(wrap(place.heading - f)));
	let back_gap = if distances.is_empty() { None } else { Some(r2(distances.iter().cloned().fold(f64::INFINITY, f64::min) - behind)) };
	m.seat = Some((seat, angle, back_gap));
	m
}

/// What an observation is about, beyond its key and words.
#[derive(Clone, Debug)]
enum Obs {
	Support { posture: Posture, y: f64, body: String },
	Inside { id: String, depth: f64, word: &'static str },
	Facing { id: String, angle: Option<f64>, back_gap: Option<f64>, body: String },
}

fn observations<S: SetQuery + ?Sized>(m: &Measured, moving: bool, set: &S) -> Vec<(String, Obs)> {
	let mut out = Vec::new();
	let word = if m.posture == Posture::Stand && moving { "walking" } else { posture_word(m.posture) };
	let walking = word == "walking";
	let part = part_name(m.posture);
	let mut told = m.posture != Posture::Stand || m.y > TOUCH;
	// one part per posture: every sample bears on what is under it
	let total = m.rests.len();
	let mut groups: Vec<(String, RestOf, usize, f64)> = Vec::new();
	for rest in &m.rests {
		let key = format!("{}|{}", rest.how.as_str(), rest.id.as_deref().unwrap_or("null"));
		match groups.iter_mut().find(|g| g.0 == key) {
			Some(g) => {
				g.2 += 1;
				g.3 = g.3.max(rest.gap);
			}
			None => groups.push((key, rest.clone(), 1, 0.0f64.max(rest.gap))),
		}
		if (rest.how == How::On && rest.id.is_some()) || rest.how == How::Over {
			told = true;
		}
	}
	groups.sort_by(|a, b| b.2.cmp(&a.2));
	let share = |n: usize| if walking { String::new() } else { format!(" {}%", fmt_number(math::round(100.0 * n as f64 / total as f64))) };
	let mut keys: Vec<String> = groups
		.iter()
		.map(|(_, rest, n, gap)| {
			let over = if rest.how == How::Over { fmt_number(math::round(gap * 20.0)) } else { String::new() };
			format!("{}{}{}{}", rest.how.as_str(), rest.id.as_deref().unwrap_or("null"), share(*n), over)
		})
		.collect();
	keys.sort();
	let part_key = format!("{part}:{}", keys.join(","));
	let rows: Vec<String> = groups
		.iter()
		.map(|(_, rest, n, gap)| {
			let label = set.label(rest.id.as_deref());
			match rest.how {
				How::On => format!("on {label}{}", share(*n)),
				How::In => format!("sunk into {label}{}", share(*n)),
				How::Over => format!("{} m over {label}{}", fmt_number(r2(*gap)), share(*n)),
			}
		})
		.collect();
	let part_text = format!("{part} {}", rows.join(", "));
	if told {
		out.push((format!("support|{}|{}|{}", m.posture.as_str(), fmt_number(m.y), part_key), Obs::Support { posture: m.posture, y: m.y, body: format!("{word} at y {}: {part_text}", fmt_number(m.y)) }));
	}
	for (id, depth) in &m.inside {
		out.push((format!("inside|{id}|{word}"), Obs::Inside { id: id.clone(), depth: *depth, word }));
	}
	if let Some((id, angle, back_gap)) = &m.seat {
		let angle_text = match angle {
			None => "at an unknown angle".to_string(),
			Some(a) => format!("{} deg", fmt_number(*a)),
		};
		let back_text = match back_gap {
			None => format!("nothing of {id} within {} m behind its back", fmt_number(BEHIND)),
			Some(g) => format!("its back is {} m from {id} behind it", fmt_number(*g)),
		};
		let key = format!("facing|{id}|{}|{}", angle.map(fmt_number).unwrap_or_else(|| "null".into()), back_gap.map(|g| fmt_number(math::round(g * 20.0))).unwrap_or_else(|| "-".into()));
		let body = format!("sitting on {}: its front is {angle_text} from {id}'s front (local +z); {back_text}", set.label(Some(id)));
		out.push((key, Obs::Facing { id: id.clone(), angle: *angle, back_gap: *back_gap, body }));
	}
	out
}

/// The frames a figure's path is measured at (src/box-person-path.js sampleFrames).
pub fn sample_frames(c: &CharacterRecord, frame_count: u32) -> Vec<f64> {
	let fc = frame_count as f64;
	let last = (fc - 1.0).min(c.waypoints.iter().map(|p| p.frame).fold(0.0, f64::max));
	let mut frames = vec![0.0];
	let mut f = FRAME_STEP as f64;
	while f < last {
		frames.push(f);
		f += FRAME_STEP as f64;
	}
	for pin in &c.waypoints {
		if pin.frame < fc {
			frames.push(pin.frame);
			if pin.frame > 0.0 {
				frames.push(pin.frame - 1.0);
			}
		}
	}
	frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	frames.dedup();
	frames
}

struct Span {
	key: String,
	obs: Obs,
	first: f64,
	last: f64,
}

pub fn frame_text(first: f64, last: f64) -> String {
	if first == last {
		format!("frame {}", fmt_number(first))
	} else {
		format!("frames {}-{}", fmt_number(first), fmt_number(last))
	}
}

/// The text a fact carries: the base's sentence cut to 240 UTF-16 units as the base cuts it, then without its
/// leading frames (`frames 4-7 ` or `frames 0-96: `).
fn fact_text(first: f64, last: f64, separator: &str, body: &str) -> String {
	let prefix = format!("{}{separator}", frame_text(first, last));
	let full = js_slice(&format!("{prefix}{body}"), 240);
	full.strip_prefix(&prefix).map(str::to_string).unwrap_or_default()
}

/// The facts of one box person's whole path against the set (src/box-person-path.js figureFacts).
pub fn figure_facts<S: SetQuery + ?Sized>(c: &CharacterRecord, frame_count: u32, set: &S) -> Vec<Fact> {
	figure_facts_with(c, frame_count, set, &|frame| path::root_path(c, frame))
}

/// `figure_facts` with the placement at each frame given (the page's placementAt, which also reads Pose-mode keys).
pub fn figure_facts_with<S: SetQuery + ?Sized>(c: &CharacterRecord, frame_count: u32, set: &S, place_at: &dyn Fn(f64) -> Placement) -> Vec<Fact> {
	let scale = path::scale_of(c);
	let frames = sample_frames(c, frame_count.max(1));
	let end = (frame_count.max(1) as f64 - 1.0).max(0.0);
	let mut cache: Vec<((i64, i64, i64, i64, Posture), Measured)> = Vec::new();
	let mut spans: Vec<Span> = Vec::new();
	let mut open: Vec<(String, usize)> = Vec::new();
	// travel while seated or lying: (posture, first, last, distance)
	let mut travel: Vec<(Posture, f64, f64, f64)> = Vec::new();
	let mut moving: Option<usize> = None;
	let mut previous: Option<Measured> = None;
	for (i, frame) in frames.iter().enumerate() {
		let place = place_at(*frame);
		let key = (math::round(place.x * 1000.0) as i64, math::round(place.z * 1000.0) as i64, math::round(place.y * 1000.0) as i64, math::round(place.heading * 1000.0) as i64, place.posture);
		let m = match cache.iter().find(|(k, _)| *k == key) {
			Some((_, m)) => m.clone(),
			None => {
				let m = measure(&place, scale, set);
				cache.push((key, m.clone()));
				m
			}
		};
		let last = match frames.get(i + 1) {
			Some(next) => next - 1.0,
			None => end,
		};
		let moved = previous.as_ref().map(|p| math::hypot(m.x - p.x, m.z - p.z)).unwrap_or(0.0);
		if let Some(p) = &previous {
			if moved > 0.005 && m.posture != Posture::Stand && p.posture == m.posture {
				let extend = moving.map(|at| travel[at].0 == m.posture && travel[at].2 >= frames[i - 1]).unwrap_or(false);
				if extend {
					let at = moving.unwrap();
					travel[at].3 += moved;
					travel[at].2 = *frame;
				} else {
					travel.push((m.posture, frames[i - 1], *frame, moved));
					moving = Some(travel.len() - 1);
				}
			}
		}
		let mut seen: Vec<String> = Vec::new();
		for (key, obs) in observations(&m, moved > 0.005, set) {
			seen.push(key.clone());
			match open.iter().find(|(k, _)| *k == key) {
				Some((_, at)) => {
					let span = &mut spans[*at];
					span.last = last;
					if let (Obs::Inside { depth: was, .. }, Obs::Inside { depth, .. }) = (&mut span.obs, &obs) {
						if *depth > *was {
							*was = *depth;
						}
					}
				}
				None => {
					spans.push(Span { key: key.clone(), obs, first: *frame, last });
					open.push((key, spans.len() - 1));
				}
			}
		}
		open.retain(|(k, _)| seen.contains(k));
		previous = Some(m);
	}
	let mut facts: Vec<Fact> = spans
		.iter()
		.map(|span| {
			let frames = (span.first as u32, span.last as u32);
			let _ = &span.key;
			match &span.obs {
				Obs::Support { posture, y, body } => Fact { kind: FactKind::Support, subject: c.id.clone(), frames, text: fact_text(span.first, span.last, " ", body), data: Value::obj(vec![("posture", Value::str(posture.as_str())), ("y", Value::num(*y))]) },
				Obs::Inside { id, depth, word } => {
					let body = format!("{word}: overlaps {}, up to {} m of the box's height", set.label(Some(id)), fmt_number(r2(*depth)));
					Fact { kind: FactKind::Inside, subject: c.id.clone(), frames, text: fact_text(span.first, span.last, " ", &body), data: Value::obj(vec![("objectId", Value::str(id.clone())), ("depthM", Value::num(r2(*depth)))]) }
				}
				Obs::Facing { id, angle, back_gap, body } => Fact {
					kind: FactKind::Facing,
					subject: c.id.clone(),
					frames,
					text: fact_text(span.first, span.last, " ", body),
					data: Value::obj(vec![("objectId", Value::str(id.clone())), ("angleDeg", angle.map(Value::num).unwrap_or(Value::Null)), ("backGapM", back_gap.map(Value::num).unwrap_or(Value::Null))]),
				},
			}
		})
		.collect();
	for (posture, first, last, distance) in travel.into_iter().filter(|t| t.3 > 0.05) {
		let body = format!("moves {} m while {}", fmt_number(r2(distance)), posture_word(posture));
		facts.push(Fact { kind: FactKind::Travel, subject: c.id.clone(), frames: (first as u32, last as u32), text: fact_text(first, last, ": ", &body), data: Value::obj(vec![("distanceM", Value::num(r2(distance))), ("posture", Value::str(posture.as_str()))]) });
	}
	if facts.is_empty() {
		facts.push(Fact { kind: FactKind::Clear, subject: c.id.clone(), frames: (0, end as u32), text: fact_text(0.0, end, ": ", "on the floor, and no object overlaps the box"), data: Value::obj(Vec::<(&str, Value)>::new()) });
	}
	facts.sort_by_key(|f| f.frames.0);
	facts.truncate(PER_FIGURE);
	facts
}
