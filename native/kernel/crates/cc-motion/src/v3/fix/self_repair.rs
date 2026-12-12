//! fix/self-repair.js. Self repair (spec.fix.self, after self_.rs): an arm part still in the character's own torso,
//! hips, neck, head or thigh past QA's BODY or FACE limit (self_hits.rs armHit) after the elbow plan and the skin pushes.
//! Over the whole take, the deepest hit first:
//!  - the arm moves out on that frame (self_moves.rs): on its IK the wrist target out along the skin's normal or the
//!    elbow turned about the shoulder-wrist line; on FK the arm raised out from the body or its elbow bent. Each is tried
//!    on that frame alone; the TRIES best are then tried spread over the frames within EASE of it (an FK move first held
//!    over the run of frames with a hit around it), smootherstep down to 0 at the window's edge; frames the keys hold the
//!    arm still on with its hand on the body count as one (clockOf). A move that adds a POP or a FLIP to the arm, or makes
//!    the elbow's or the wrist's POP worse, is not made (self_guard.rs);
//!  - again, until no hit is past the limit, MAX_IT moves are tried for each run of frames with a hit, or the take's
//!    budget is spent (IT_TAKE moves tried, SOLVE_TAKE frames solved).
//! Never worse: a span that neither takes GAIN off its deepest hit nor clears a frame gets its frames back; the others
//! stand together where QA (qa_of.rs) is no worse with them, else they are tried in halves on top of what stood, down to
//! one span. Where every span goes back, the search runs again with only moves that add no BODY or FACE subject QA did
//! not report. Reported in fixed.self: spans, depth [before, after], iterations, and left (the frames still past the
//! limit grouped by side and why).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{Host, QaGroup, QaView};
use super::qa_of::qa_of;
use super::self_guard::{arm_motion, key_off, keyed_hands, move_worse, pops_outside, ArmMotion, KeyedHand};
use super::self_hits::{arm_hit, hand_on_body, hands_past, ArmHit, Hold};
use super::self_moves::{apply, lever_at, moves_for, set_lever, Lever, GAIN};
use super::take::{fields, n, obj, s, span, Frame, FkArm, Out, SelfKey};
use crate::math as jm;

const EASE: i64 = 10;
const MAX_IT: usize = 48;
const TRIES: usize = 6;
const LEFT_MAX: usize = 6;
const RUN_FAILS: usize = 3;
/// The take's budget: IT_TAKE moves tried and SOLVE_TAKE frames solved over every search (counts, not time).
const IT_TAKE: usize = 160;
const SOLVE_TAKE: usize = 40000;
/// The kinds this repair is about; every other group must not get worse.
const OWN: [&str; 2] = ["BODY", "FACE"];
const KS: [&str; 2] = ["r", "l"];

/// easeAt(d): 1 at the moved frame, 0 at EASE + 1 frames away (smootherstep).
fn ease_at(d: f64) -> f64 {
	let t = jm::min(1.0, d / (EASE + 1) as f64);
	1.0 - t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// same(a, b): equal channel values (numbers or vectors) to 1e-9.
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
	match (a, b) {
		(Some(Value::Arr(x)), Some(Value::Arr(y))) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(Some(p), Some(q))),
		(Some(Value::Num(x)), Some(Value::Num(y))) => x == y || (x - y).abs() <= 1e-9,
		(a, b) => a == b,
	}
}

/// clockOf(out, k, on): side k's clock over the take's frame indices: it stops where the keys hold the arm still with its
/// hand on the body, so that held run is one instant to the ease.
fn clock_of<X: Clone>(out: &Out<X>, k: &str, on: &dyn Fn(usize) -> bool) -> Vec<f64> {
	let f = &out.frames;
	let other = format!("_{}", if k == "l" { "r" } else { "l" });
	let mut t = vec![0.0; f.len()];
	for j in 1..f.len() {
		let (a, b) = (&f[j - 1].c, &f[j].c);
		let mut names: Vec<&String> = vec![];
		for (nm, _) in fields(Some(a)).iter().chain(fields(Some(b)).iter()) {
			if !nm.ends_with(&other) && !names.contains(&nm) {
				names.push(nm);
			}
		}
		let still = on(j - 1) && on(j) && names.iter().all(|nm| same(a.get(nm), b.get(nm)));
		t[j] = t[j - 1] + if still { 0.0 } else { 1.0 };
	}
	t
}

/// windowOf(out, clock, ra, rb): side k's frame indices within EASE of ra..rb on its clock, each with its share.
fn window_of(nf: usize, clock: &[f64], ra: usize, rb: usize) -> Vec<(usize, f64)> {
	let mut at = vec![];
	for j in 0..nf {
		let d = jm::max_of(&[0.0, clock[ra] - clock[j], clock[j] - clock[rb]]);
		if d <= EASE as f64 {
			at.push((j, ease_at(d)));
		}
	}
	at
}

/// A move's window as bestMove reads it.
struct Win {
	at: Vec<(usize, f64)>,
	lo: usize,
	hi: usize,
	prev: ArmMotion,
	rest: [f64; 2],
	base: Measure,
	hands: Vec<f64>,
}

#[derive(Clone, Copy)]
struct Measure {
	max: f64,
	sum: f64,
	fresh: usize,
}

/// A move bestMove picked.
#[derive(Clone)]
struct Best {
	mv: Lever,
	at: Vec<(usize, f64)>,
	held: bool,
	clean: bool,
	clear: bool,
	size: f64,
	gain: [f64; 2],
}

enum Pick {
	Move(Best),
	/// None: the take's budget is spent.
	Why(Option<String>),
}

struct Opts<'a> {
	wide: bool,
	strict: bool,
	whole: &'a ArmMotion,
}

/// The repair's running state: the hits per side and frame, the subjects QA reported, the counts.
struct State {
	hits: BTreeMap<&'static str, Vec<Option<ArmHit>>>,
	known: Option<Vec<String>>,
	it: usize,
	solved: Cell<usize>,
	broke: bool,
}

impl State {
	fn hit(&self, k: &str, j: i64) -> Option<&ArmHit> {
		if j < 0 {
			return None;
		}
		self.hits[k].get(j as usize).and_then(|h| h.as_ref())
	}
	fn open(&self, k: &str, j: usize) -> bool {
		self.hits[k][j].as_ref().is_some_and(|h| h.past > 0.0)
	}
	fn spent(&self) -> bool {
		self.it >= IT_TAKE || self.solved.get() >= SOLVE_TAKE
	}
	fn read<H: Host>(&mut self, host: &H, out: &Out<H::X>, body: &H::Body, j: usize) {
		for k in KS {
			let h = arm_hit(host, out, body, j, k, self.known.as_ref());
			self.hits.get_mut(k).unwrap()[j] = h;
		}
	}
	fn deep_in(&self, a: usize, b: usize) -> f64 {
		let mut v = vec![0.0];
		for k in KS {
			for j in a..=b {
				v.push(if self.open(k, j) { self.hits[k][j].as_ref().unwrap().depth } else { 0.0 });
			}
		}
		jm::max_of(&v)
	}
	fn open_in(&self, a: usize, b: usize) -> usize {
		KS.iter().map(|k| (a..=b).filter(|j| self.open(k, *j)).count()).sum()
	}
}

/// bestMove(out, engine, body, k, i, h, hits, known, clock, { wide, strict, whole, spent }).
#[allow(clippy::too_many_arguments)]
fn best_move<H: Host>(out: &mut Out<H::X>, engine: &mut H, st: &State, body: &H::Body, k: &str, i: usize, h: &ArmHit, clock: &[f64], o: Opts) -> Pick {
	let nf = out.n();
	let known = st.known.as_ref();
	let kn: &[String] = known.map(|v| v.as_slice()).unwrap_or(&[]);
	let measure = |lo: usize, hi: usize, hit: &dyn Fn(usize) -> Option<ArmHit>| {
		let (mut max, mut sum, mut fresh) = (0.0f64, 0.0, 0usize);
		for j in lo..=hi {
			let x = hit(j);
			let p = jm::max(0.0, x.as_ref().map_or(0.0, |x| x.past));
			max = jm::max(max, p);
			sum += p;
			fresh += x.as_ref().map_or(0, |x| x.seen.iter().filter(|t| !kn.contains(t)).count());
		}
		Measure { max, sum, fresh }
	};
	let frame = |out: &Out<H::X>, engine: &H, at: Vec<(usize, f64)>| -> Win {
		let (lo, hi) = (at[0].0, at[at.len() - 1].0);
		let prev = arm_motion(engine, out, k, lo as i64 - 3, hi as i64 + 5);
		let rest = pops_outside(o.whole, prev.lo, prev.hi);
		let base = measure(lo, hi, &|j| st.hits[k][j].clone());
		let hands = (lo..=hi).map(|j| hands_past(engine, out, j)).collect();
		Win { at, lo, hi, prev, rest, base, hands }
	};
	// the run: the frames with a hit around i, across gaps of up to 2 EASE
	let hit_near = |j: i64, d: i64| (0..2 * EASE).map(|n| j + d * (n + 1)).any(|x| st.hit(k, x).is_some_and(|h| h.past > 0.0));
	let (mut ra, mut rb) = (i as i64, i as i64);
	while ra > 0 && hit_near(ra, -1) {
		ra -= 1;
	}
	while rb < nf as i64 - 1 && hit_near(rb, 1) {
		rb += 1;
	}
	while !st.hit(k, ra).is_some_and(|h| h.past > 0.0) {
		ra += 1;
	}
	while !st.hit(k, rb).is_some_and(|h| h.past > 0.0) {
		rb -= 1;
	}
	let (ra, rb) = (ra as usize, rb as usize);
	let mut best: Option<Best> = None;
	// an elbow bend is eased or held over these frames: it may unbend the elbow no further than the least bent of them
	let at_here = window_of(nf, clock, i, i);
	let at_run = if ra < rb { Some(window_of(nf, clock, ra, rb)) } else { None };
	let f0 = out.f0;
	let floor = jm::min_of(
		&at_run.as_ref().unwrap_or(&at_here).iter().map(|(j, _)| super::take::num_or(&out.frames[*j].c, &format!("abend_{k}"), 0.0) + lever_at(out, k, f0 + *j as i64).bend.unwrap_or(0.0)).collect::<Vec<_>>(),
	);
	let found = moves_for(out, engine, &st.solved, body, k, i, h, known, o.wide, floor);
	let mut no: BTreeSet<String> = BTreeSet::new();
	let tries: Vec<_> = found.list.iter().take(TRIES).cloned().collect();
	let is_fk = |m: &Lever| m.out.is_some_and(|x| x != 0.0 && !x.is_nan()) || m.bend.is_some_and(|x| x != 0.0 && !x.is_nan());
	let fk = at_run.is_some() && tries.iter().any(|c| is_fk(&c.mv));
	// the run's window is read only for an FK move to hold over it
	let here = frame(out, engine, at_here);
	let run = if fk { Some(frame(out, engine, at_run.clone().unwrap())) } else { None };
	let plain = |x: &Best| x.held && !x.mv.bend.is_some_and(|b| b != 0.0 && !b.is_nan());
	for c in &tries {
		let wins: Vec<(&Win, bool)> = if is_fk(&c.mv) { run.iter().map(|w| (w, true)).chain([(&here, false)]).collect() } else { vec![(&here, false)] };
		for (w, held) in wins {
			if st.spent() {
				return match best {
					Some(b) => Pick::Move(b),
					None => Pick::Why(None),
				};
			}
			let undo = apply(out, engine, &st.solved, k, &c.mv, &w.at);
			let mut worse = move_worse(&w.prev, &arm_motion(engine, out, k, w.lo as i64 - 3, w.hi as i64 + 5), w.rest).to_string();
			if worse.is_empty() && (w.lo..=w.hi).map(|j| hands_past(engine, out, j)).enumerate().any(|(n, p)| p > 0.0 && p > w.hands[n] + 1e-9) {
				worse = "the hands into each other".into();
			}
			let now = if worse.is_empty() { Some(measure(w.lo, w.hi, &|j| arm_hit(engine, out, body, j, k, known))) } else { None };
			let clear_i = worse.is_empty() && arm_hit(engine, out, body, i, k, known).map_or(-1.0, |x| x.past) <= 0.0;
			undo.undo(out);
			// a move that deepens the window's deepest hit is not made
			let Some(now) = now.filter(|now| !(now.max > w.base.max + 1e-12)) else {
				no.insert(if worse.is_empty() { "a frame around it deeper".into() } else { worse });
				continue;
			};
			let r = Best { mv: c.mv, at: w.at.clone(), held, clean: now.fresh <= w.base.fresh, clear: clear_i, size: c.size, gain: [w.base.max - now.max, w.base.sum - now.sum] };
			if !(r.clear || r.gain[0] >= GAIN || r.gain[1] >= GAIN) || (o.strict && !r.clean) {
				no.insert(if o.strict && !r.clean { "a new BODY or FACE subject".into() } else { format!("under {} mm off the frames around it", super::take::js(GAIN * 1000.0)) });
				continue;
			}
			// of the moves that clear the frame, one held over the run wins, the arm raised out over the elbow bent, then the smaller
			let better = match &best {
				None => true,
				Some(b) => {
					if r.clean != b.clean {
						r.clean
					} else if r.clear != b.clear {
						r.clear
					} else if r.clear {
						if r.held != b.held {
							r.held
						} else if plain(&r) != plain(b) {
							plain(&r)
						} else {
							r.size < b.size
						}
					} else {
						let d0 = r.gain[0] - b.gain[0];
						(if d0 != 0.0 && !d0.is_nan() { d0 } else { r.gain[1] - b.gain[1] }) > 0.0
					}
				}
			};
			if better {
				best = Some(r);
			}
			let b = best.as_ref().unwrap();
			// movesFor sorts the moves that clear the frame by size: none after a clean one that clears it can win
			if b.clean && b.clear && (plain(b) || !fk) {
				return Pick::Move(best.unwrap());
			}
		}
	}
	if let Some(b) = best {
		return Pick::Move(b);
	}
	// none: why, for fixed.self.left
	let txt = |x: &Option<String>| x.clone().unwrap_or_else(|| "undefined".into());
	let why = if !found.list.is_empty() {
		format!("the moves that help on the frame are turned down ({})", no.into_iter().collect::<Vec<_>>().join("; "))
	} else if found.lifts {
		"the moves that help on the frame lift the elbow".into()
	} else if let Some(near) = &found.nearest {
		format!("the nearest move on the frame leaves {} into {} {} cm past the limit", txt(&near.part), txt(&near.into), jm::to_fixed(near.past * 100.0, 1))
	} else {
		"no move to try".into()
	};
	Pick::Why(Some(why))
}

/// worseWhy(next, base): why QA `next` is worse than `base` for a span ("" when it is not).
fn worse_why<H: Host>(host: &H, next: &H::Qa, base: &H::Qa) -> String {
	let held = |q: &H::Qa| q.goals().into_iter().filter(|g| g.1).map(|g| g.0).collect::<Vec<_>>();
	let (hb, hn) = (held(base), held(next));
	if let Some(lost) = hb.iter().find(|nm| !hn.contains(nm)) {
		return format!("goal \"{lost}\" no longer holds");
	}
	if !host.no_worse(next, base) {
		let v = host.compare_qa(next, base);
		let js = super::take::js;
		return format!("QA worse (problems {} -> {}, summed severity {} -> {})", js(v.problems[0]), js(v.problems[1]), js(v.sev[0]), js(v.sev[1]));
	}
	let was: Vec<(String, f64)> = base.groups().iter().map(|g| (host.group_key(g), g.severity.unwrap_or(0.0))).collect();
	let get = |key: &str| was.iter().find(|(k, _)| k == key).map(|(_, v)| *v);
	let rose = next.groups().into_iter().find(|g: &QaGroup| {
		!OWN.contains(&g.kind.as_str())
			&& !(g.kind == "KEY" && (g.subject.starts_with("hand_l off its key") || g.subject.starts_with("hand_r off its key")))
			&& g.severity.unwrap_or(0.0) > get(&host.group_key(g)).unwrap_or(0.0) + 0.01
	});
	match rose {
		Some(g) => format!("{} {} {}", g.kind, g.subject, if get(&host.group_key(&g)).is_some() { "worse" } else { "new" }),
		None => String::new(),
	}
}

/// A run of consecutive numbers with the same why.
#[derive(Clone, Debug, PartialEq)]
struct Run {
	a: usize,
	b: usize,
	why: String,
}

/// runsOf(list): runs of consecutive numbers of `list` ([x, why]) with the same why.
fn runs_of(list: &[(usize, String)]) -> Vec<Run> {
	let mut runs: Vec<Run> = vec![];
	for (x, why) in list {
		match runs.last_mut() {
			Some(r) if r.b + 1 == *x && r.why == *why => r.b = *x,
			_ => runs.push(Run { a: *x, b: *x, why: why.clone() }),
		}
	}
	runs
}

/// The first ` <digits>.<digit> cm past the limit` in a why: its start, end and the number.
fn cm_past(why: &str) -> Option<(usize, usize, f64)> {
	const TAIL: &str = " cm past the limit";
	let bytes = why.as_bytes();
	for (sp, _) in why.match_indices(' ') {
		let mut i = sp + 1;
		let d0 = i;
		while i < bytes.len() && bytes[i].is_ascii_digit() {
			i += 1;
		}
		if i == d0 || i + 1 >= bytes.len() || bytes[i] != b'.' || !bytes[i + 1].is_ascii_digit() {
			continue;
		}
		let end = i + 2;
		if why[end..].starts_with(TAIL) {
			return Some((sp, end + TAIL.len(), why[d0..end].parse().unwrap_or(0.0)));
		}
	}
	None
}

struct Group {
	side: String,
	why: String,
	frames: usize,
	a: i64,
	b: i64,
	cm: f64,
}

/// leftOf(list): fixed.self.left from [{ f, side, why }], grouped by side and why.
fn left_of(list: &[(i64, &str, String)]) -> Vec<Value> {
	let mut groups: Vec<(String, Group)> = vec![];
	for (f, side, why) in list {
		let cm = cm_past(why);
		let key = match cm {
			Some((a, b, _)) => format!("{side} {}{}{}", &why[..a], " past the limit", &why[b..]),
			None => format!("{side} {why}"),
		};
		if !groups.iter().any(|(k, _)| *k == key) {
			groups.push((key.clone(), Group { side: side.to_string(), why: key[2..].to_string(), frames: 0, a: *f, b: *f, cm: 0.0 }));
		}
		let g = &mut groups.iter_mut().find(|(k, _)| *k == key).unwrap().1;
		g.frames += 1;
		g.b = *f;
		g.cm = jm::max(g.cm, cm.map_or(0.0, |c| c.2));
	}
	let mut out = vec![];
	for side in KS {
		let mut mine: Vec<&Group> = groups.iter().map(|(_, g)| g).filter(|g| g.side == side).collect();
		mine.sort_by(|p, q| (q.frames as i64 - p.frames as i64).cmp(&0).then((p.a - q.a).cmp(&0)));
		let rest: Vec<&Group> = if mine.len() > LEFT_MAX { mine.split_off(LEFT_MAX) } else { vec![] };
		let mut rows: Vec<(String, String, usize, i64, i64, f64)> = mine.iter().map(|g| (g.side.clone(), g.why.clone(), g.frames, g.a, g.b, g.cm)).collect();
		if !rest.is_empty() {
			rows.push((
				side.into(),
				format!("other reasons ({} more)", rest.len()),
				rest.iter().map(|g| g.frames).sum(),
				rest.iter().map(|g| g.a).min().unwrap(),
				rest.iter().map(|g| g.b).max().unwrap(),
				0.0,
			));
		}
		for (_, why, frames, a, b, cm) in rows {
			let why = if cm != 0.0 { format!("{why} (up to {} cm)", jm::to_fixed(cm, 1)) } else { why };
			out.push(obj(vec![("at", s(span(a, b))), ("side", s(side)), ("why", s(why)), ("frames", n(frames as f64))]));
		}
	}
	out
}

/// A moved span the gate weighs.
#[derive(Clone, Debug)]
struct Span {
	a: usize,
	b: usize,
	depth: [f64; 2],
	open: [usize; 2],
	key: Option<KeyedHand>,
	undone: Option<String>,
}

/// What a frame index held before or after the moves: its solved frame and both sides' levers.
type Saved = BTreeMap<usize, (Rc<Frame>, [Lever; 2])>;

struct Gated<Q> {
	spans: Vec<Span>,
	kept: Vec<Span>,
	qa: Option<Q>,
}

/// The lever maps the repair writes (skinPush, swivel, fkArm of both sides), for snap and back.
#[derive(Clone)]
struct Snap {
	frames: Vec<Rc<Frame>>,
	maps: (super::take::Sides<super::ext::V3>, super::take::Sides<f64>, super::take::Sides<FkArm>),
}

/// selfRepair(out, engine).
pub fn self_repair<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	out.self_keys = None;
	let body = engine.body_for(out)?;
	let nf = out.n();
	let f0 = out.f0;
	let mut st = State { hits: KS.iter().map(|k| (*k, vec![None; nf])).collect(), known: None, it: 0, solved: Cell::new(0), broke: false };
	for j in 0..nf {
		st.read(engine, out, &body, j);
	}
	if !KS.iter().any(|k| (0..nf).any(|j| st.open(k, j))) {
		return None;
	}
	// a hand held on the other arm is on the body where that arm has no hit of its own
	let clock: BTreeMap<&str, Vec<f64>> = KS
		.iter()
		.map(|k| {
			let o = if *k == "l" { "r" } else { "l" };
			let on = |j: usize| hand_on_body(engine, out, &body, j, k, !st.open(o, j));
			(*k, clock_of(out, k, &on))
		})
		.collect();
	let worst0 = st.deep_in(0, nf - 1);
	// the BODY and FACE subjects of the arms QA reports before the repair: a move should not add another
	let mut known: Vec<String> = vec![];
	for k in KS {
		for h in st.hits[k].iter().flatten() {
			for t in &h.seen {
				if !known.contains(t) {
					known.push(t.clone());
				}
			}
		}
	}
	st.known = Some(known);
	let mut done: BTreeSet<String> = BTreeSet::new();
	let mut why_of: BTreeMap<String, String> = BTreeMap::new();
	let keyed = keyed_hands(engine, out, &body);
	out.self_keys = Some(keyed.iter().map(|x| SelfKey { j: x.j, k: x.k.clone(), t: x.t, d0: x.d0, d1: None }).collect());
	// the move cap: MAX_IT for each run of frames with a hit QA reads
	let cap = MAX_IT * KS.iter().map(|k| runs_of(&(0..nf).filter(|j| st.open(k, *j)).map(|j| (j, String::new())).collect::<Vec<_>>()).len()).sum::<usize>();
	let levers = |out: &Out<H::X>, x: usize| [lever_at(out, KS[0], f0 + x as i64), lever_at(out, KS[1], f0 + x as i64)];

	// search(wide, strict, before): moves deepest first until no hit is left or each is tried (or the cap); `before` gets
	// the levers and solved frame of every frame index moved, as they were. -> how many moves it made.
	let search = |out: &mut Out<H::X>, engine: &mut H, st: &mut State, done: &mut BTreeSet<String>, why_of: &mut BTreeMap<String, String>, wide: bool, strict: bool, before: &mut Saved| -> usize {
		let mut moves = 0;
		let mut whole: BTreeMap<&str, ArmMotion> = KS.iter().map(|k| (*k, arm_motion(engine, out, k, 0, nf as i64 - 1))).collect();
		done.clear();
		// the wider moves are larger: every run of frames the keys hold an arm still on is one instant to their ease
		let tick: BTreeMap<&str, Vec<f64>> = if wide { KS.iter().map(|k| (*k, clock_of(out, k, &|_| true))).collect() } else { clock.clone() };
		let run_of = |st: &State, k: &str, j: usize| {
			let mut a = j;
			while a > 0 && st.open(k, a - 1) {
				a -= 1;
			}
			a
		};
		let mut fails: BTreeMap<String, usize> = BTreeMap::new();
		let mut moved_runs: BTreeSet<String> = BTreeSet::new();
		let mut tries = 0usize;
		loop {
			let mut pick: Option<(&str, usize, ArmHit)> = None;
			for k in KS {
				for j in 0..nf {
					if st.open(k, j) && !done.contains(&format!("{k}{j}")) {
						let h = st.hits[k][j].as_ref().unwrap();
						if pick.as_ref().is_none_or(|p| h.past > p.2.past) {
							pick = Some((k, j, h.clone()));
						}
					}
				}
			}
			let Some((k, j, h)) = pick else { return moves };
			// out of moves with hits still open: the cap, or the take's budget
			if tries >= cap || st.spent() {
				st.broke = true;
				return moves;
			}
			tries += 1;
			st.it += 1;
			let best = best_move(out, engine, st, &body, k, j, &h, &tick[k], Opts { wide, strict, whole: &whole[k] });
			let best = match best {
				Pick::Why(None) => {
					st.broke = true;
					return moves;
				}
				Pick::Why(Some(why)) => {
					done.insert(format!("{k}{j}"));
					why_of.insert(format!("{k}{j}"), why);
					// failed(k, j, h): a run with the hand on the body whose RUN_FAILS deepest frames found no move is not tried further
					let a = run_of(st, k, j);
					let r = format!("{k}{a}");
					let nfail = {
						let e = fails.entry(r.clone()).or_insert(0);
						*e += 1;
						*e
					};
					if h.hold == Some(Hold::Body) && nfail >= RUN_FAILS && !moved_runs.contains(&r) {
						let mut x = a;
						while x < nf && st.open(k, x) {
							if done.insert(format!("{k}{x}")) {
								why_of.insert(format!("{k}{x}"), format!("not tried: the {RUN_FAILS} deepest frames of its run found no move"));
							}
							x += 1;
						}
					}
					continue;
				}
				Pick::Move(b) => b,
			};
			moved_runs.insert(format!("{k}{}", run_of(st, k, j)));
			for (x, _) in &best.at {
				if !before.contains_key(x) {
					before.insert(*x, (out.frames[*x].clone(), levers(out, *x)));
				}
			}
			let _ = apply(out, engine, &st.solved, k, &best.mv, &best.at);
			// touch(lo, hi): the guard's whole-take motion kept up to date where the move solved frames
			let (lo, hi) = (best.at[0].0 as i64, best.at[best.at.len() - 1].0 as i64);
			for kk in KS {
				let m = arm_motion(engine, out, kk, lo - 3, hi + 5);
				let wm = whole.get_mut(kk).unwrap();
				for q in 0..2 {
					let mut f = m.lo;
					while f <= m.hi {
						wm.pops[q][f as usize] = m.pops[q][f as usize];
						f += 1;
					}
				}
			}
			moves += 1;
			// the window changed: its frames may take a move again
			for (x, _) in &best.at {
				st.read(engine, out, &body, *x);
				done.remove(&format!("{k}{x}"));
			}
		}
	};

	let put = |out: &mut Out<H::X>, st: &mut State, engine: &H, sp: &Span, from: &Saved| {
		for x in sp.a..=sp.b {
			let (fr, v) = &from[&x];
			out.frames[x] = fr.clone();
			for (q, k) in KS.iter().enumerate() {
				set_lever(out, k, f0 + x as i64, v[q]);
			}
			st.read(engine, out, &body, x);
		}
	};

	// gate(before): the spans of frames moved since `before`, each kept only where QA is no worse with it
	let gate = |out: &mut Out<H::X>, engine: &H, st: &mut State, before: &Saved| -> Gated<H::Qa> {
		let after: Saved = before.keys().map(|x| (*x, (out.frames[*x].clone(), levers(out, *x)))).collect();
		let mut kept: Vec<Span> = vec![];
		let mut spans: Vec<Span> = runs_of(&before.keys().map(|x| (*x, String::new())).collect::<Vec<_>>())
			.into_iter()
			.map(|r| Span { a: r.a, b: r.b, depth: [0.0, st.deep_in(r.a, r.b)], open: [0, st.open_in(r.a, r.b)], key: None, undone: None })
			.collect();
		for sp in spans.iter_mut() {
			put(out, st, engine, sp, before);
			sp.depth[0] = st.deep_in(sp.a, sp.b);
			sp.open[0] = st.open_in(sp.a, sp.b);
			let was = key_off(out, &keyed, sp.a, sp.b);
			put(out, st, engine, sp, &after);
			// the keyed free hand the span pulls farthest off its key
			let mut now: Vec<KeyedHand> = key_off(out, &keyed, sp.a, sp.b).into_iter().enumerate().map(|(q, x)| KeyedHand { d0: was[q].d, ..x }).collect();
			now.sort_by(|p, q| ((q.d - q.d0) - (p.d - p.d0)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			sp.key = now.into_iter().next();
		}
		// a span that neither takes GAIN off its deepest hit nor clears a frame goes back without asking QA
		let gains = |sp: &Span| sp.depth[0] - sp.depth[1] >= GAIN || sp.open[1] < sp.open[0];
		let mut rest: Vec<usize> = (0..spans.len()).filter(|q| gains(&spans[*q])).collect();
		rest.sort_by(|p, q| {
			let (p, q) = (&spans[*p], &spans[*q]);
			let d = q.depth[0] - p.depth[0];
			if d != 0.0 && !d.is_nan() {
				d.partial_cmp(&0.0).unwrap()
			} else {
				p.a.cmp(&q.a)
			}
		});
		for q in 0..spans.len() {
			if !gains(&spans[q]) {
				let sp = spans[q].clone();
				put(out, st, engine, &sp, before);
				spans[q].undone = Some(format!("the span's deepest hit did not drop {} mm and no frame cleared", super::take::js(GAIN * 1000.0)));
			}
		}
		// settle(group, base): the group stands where QA is no worse with it, else its halves on top of what stood
		fn settle<H: Host>(
			out: &mut Out<H::X>,
			engine: &H,
			st: &mut State,
			spans: &mut [Span],
			kept: &mut Vec<Span>,
			group: &[usize],
			base: H::Qa,
			put: &dyn Fn(&mut Out<H::X>, &mut State, &H, &Span, &Saved),
			before: &Saved,
			after: &Saved,
		) -> H::Qa {
			for q in group {
				let sp = spans[*q].clone();
				put(out, st, engine, &sp, after);
			}
			let qa = qa_of(out, engine);
			let no = worse_why(engine, &qa, &base);
			if no.is_empty() {
				kept.extend(group.iter().map(|q| spans[*q].clone()));
				return qa;
			}
			for q in group {
				let sp = spans[*q].clone();
				put(out, st, engine, &sp, before);
			}
			if group.len() == 1 {
				spans[group[0]].undone = Some(no);
				return base;
			}
			let half = group.len() >> 1;
			let first = settle(out, engine, st, spans, kept, &group[..half], base, put, before, after);
			settle(out, engine, st, spans, kept, &group[half..], first, put, before, after)
		}
		// QA of the take before the repair is read only when a span may stand
		let mut qa = None;
		if !rest.is_empty() {
			for q in &rest {
				let sp = spans[*q].clone();
				put(out, st, engine, &sp, before);
			}
			let base = qa_of(out, engine);
			qa = Some(settle(out, engine, st, &mut spans, &mut kept, &rest, base, &put, before, &after));
		}
		// the kept spans carry what the gate learned of them (their undone stays None)
		Gated { spans, kept, qa }
	};

	let snap = |out: &Out<H::X>| Snap { frames: out.frames.clone(), maps: (out.ctx.skin_push.clone(), out.ctx.swivel.clone(), out.ctx.fk_arm.clone()) };
	let back = |out: &mut Out<H::X>, st: &mut State, engine: &H, sn: &Snap| {
		for (x, fr) in sn.frames.iter().enumerate() {
			out.frames[x] = fr.clone();
		}
		out.ctx.skin_push = sn.maps.0.clone();
		out.ctx.swivel = sn.maps.1.clone();
		out.ctx.fk_arm = sn.maps.2.clone();
		for j in 0..nf {
			st.read(engine, out, &body, j);
		}
	};
	// first the moves round the hit; then, on what they leave, the wider set as well. The two stand together where QA is
	// no worse with them; where the gate takes a span of them back, the first moves alone are gated too, and the take
	// keeps whichever of the two QA reads no worse
	let attempt = |out: &mut Out<H::X>, engine: &mut H, st: &mut State, done: &mut BTreeSet<String>, why_of: &mut BTreeMap<String, String>, strict: bool| -> Gated<H::Qa> {
		let mut before: Saved = BTreeMap::new();
		search(out, engine, st, done, why_of, false, strict, &mut before);
		let made = !before.is_empty();
		let first = snap(out);
		let first_before = before.clone();
		let wider = made && KS.iter().any(|k| (0..nf).any(|j| st.open(k, j))) && search(out, engine, st, done, why_of, true, strict, &mut before) > 0;
		let mut got = gate(out, engine, st, &before);
		if wider && !st.broke && got.spans.iter().any(|sp| sp.undone.is_some()) {
			let both = snap(out);
			back(out, st, engine, &first);
			let alone = gate(out, engine, st, &first_before);
			let take_alone = !alone.kept.is_empty()
				&& (got.kept.is_empty()
					|| match (&got.qa, &alone.qa) {
						(Some(g), Some(a)) => !engine.no_worse(g, a),
						_ => true,
					});
			if take_alone {
				got = alone;
			} else {
				back(out, st, engine, &both);
			}
		}
		got
	};
	// where the gate takes every span back, the search again with only moves that add no subject, unless a search ran out
	let start = snap(out);
	let mut chosen = attempt(out, engine, &mut st, &mut done, &mut why_of, false);
	if !st.broke && chosen.kept.is_empty() && chosen.spans.iter().any(|sp| sp.undone.is_some()) {
		back(out, &mut st, engine, &start);
		let strict = attempt(out, engine, &mut st, &mut done, &mut why_of, true);
		if !strict.kept.is_empty() {
			chosen = strict;
		} else {
			back(out, &mut st, engine, &start);
		}
	}
	let Gated { spans, mut kept, .. } = chosen;
	kept.sort_by(|p, q| p.a.cmp(&q.a));
	// what the repair left of each keyed hand (d1): QA's KEY reads the repair's own pull
	let offs = key_off(out, &keyed, 0, nf - 1);
	if let Some(sk) = out.self_keys.as_mut() {
		for x in offs {
			if let Some(y) = sk.iter_mut().find(|y| y.j == x.j && y.k == x.k) {
				y.d1 = Some(x.d);
			}
		}
	}
	// what is still past the limit, and why
	let mut still: Vec<(i64, &str, String)> = vec![];
	for k in KS {
		for j in 0..nf {
			if !st.open(k, j) {
				continue;
			}
			let h = st.hits[k][j].as_ref().unwrap();
			let why = if let Some(u) = spans.iter().rev().find(|sp| sp.undone.is_some() && j >= sp.a && j <= sp.b) {
				format!("undone: {}", u.undone.as_ref().unwrap())
			} else if !done.contains(&format!("{k}{j}")) {
				if st.spent() {
					format!("the take's budget ({IT_TAKE} moves tried or {SOLVE_TAKE} frames solved)")
				} else {
					format!("the move cap ({MAX_IT} for each run of frames with a hit)")
				}
			} else {
				let more = why_of.get(&format!("{k}{j}")).map(|w| format!(": {w}")).unwrap_or_default();
				let head = match h.hold {
					Some(Hold::Fk) => "no FK move (the arm out, the elbow bent) clears it within the limits",
					Some(_) => "the hand stays on its target and no elbow turn clears it",
					None => "no move clears it within the limits",
				};
				format!("{head}{more}")
			};
			still.push((f0 + j as i64, k, why));
		}
	}
	let left = left_of(&still);
	let mut fields = vec![
		(
			"spans",
			Value::Arr(
				kept.iter()
					.map(|sp| {
						let mut f = vec![("at", s(span(f0 + sp.a as i64, f0 + sp.b as i64))), ("depth", Value::Arr(vec![n(round4(sp.depth[0])), n(round4(sp.depth[1]))]))];
						if let Some(k) = &sp.key {
							f.push(("key", Value::Arr(vec![n(round4(k.d0)), n(round4(k.d))])));
						}
						obj(f)
					})
					.collect(),
			),
		),
		("depth", Value::Arr(vec![n(round4(worst0)), n(round4(st.deep_in(0, nf - 1)))])),
		("iterations", n(st.it as f64)),
	];
	if !left.is_empty() {
		fields.push(("left", Value::Arr(left)));
	}
	fields.push(("how", s("an arm left in the torso, hips, head or thigh moved out, deepest first: on its IK the wrist target out along the skin or the elbow turned, on FK the arm raised out from the body or the elbow bent; eased over the frames around; a span QA reads worse with gets its frames back")));
	Some(obj(fields))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ease_at_is_smootherstep_to_the_window_edge() {
		assert_eq!(ease_at(0.0), 1.0);
		assert_eq!(ease_at(11.0), 0.0);
		assert!((ease_at(5.5) - 0.5).abs() < 1e-12);
	}

	#[test]
	fn runs_of_joins_consecutive_frames_with_one_why() {
		let r = runs_of(&[(1, "a".into()), (2, "a".into()), (3, "b".into()), (5, "b".into())]);
		assert_eq!(r, vec![Run { a: 1, b: 2, why: "a".into() }, Run { a: 3, b: 3, why: "b".into() }, Run { a: 5, b: 5, why: "b".into() }]);
	}

	#[test]
	fn left_of_groups_by_side_and_why_and_keeps_the_most_cm() {
		let list = vec![
			(10, "r", "no move clears it within the limits: the nearest move on the frame leaves farm_r into torso_hi 1.2 cm past the limit".to_string()),
			(11, "r", "no move clears it within the limits: the nearest move on the frame leaves farm_r into torso_hi 2.5 cm past the limit".to_string()),
			(30, "l", "the move cap (48 for each run of frames with a hit)".to_string()),
		];
		let left = left_of(&list);
		assert_eq!(
			left[0].to_json(),
			r#"{"at":"f10-f11","side":"r","why":"no move clears it within the limits: the nearest move on the frame leaves farm_r into torso_hi past the limit (up to 2.5 cm)","frames":2}"#
		);
		assert_eq!(left[1].to_json(), r#"{"at":"f30-f30","side":"l","why":"the move cap (48 for each run of frames with a hit)","frames":1}"#);
	}

	#[test]
	fn same_reads_vectors_to_a_nanometre() {
		let a = Value::Arr(vec![Value::Num(1.0), Value::Num(2.0)]);
		let b = Value::Arr(vec![Value::Num(1.0 + 1e-10), Value::Num(2.0)]);
		assert!(same(Some(&a), Some(&b)));
		assert!(same(None, None));
		assert!(!same(Some(&Value::Num(1.0)), None));
	}
}
