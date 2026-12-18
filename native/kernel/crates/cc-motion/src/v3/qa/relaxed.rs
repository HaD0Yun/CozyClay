//! qa/relaxed.js. What a spec relaxes in QA (#1125), as output.observations.relaxed (style.js observeMotion), so a
//! workaround cannot clear a problem unseen. Physics bench v2 (2026-11-07): agents raised checks.limits (roof fall back
//! r2/r3: accLimb 0.4 lifts the POP floor from 5 to 40 cm/f^2) and declared every body part supported (rolls r1,
//! handstand r2/r3, crawl r1), and QA then read 0 with the defect still there. One line each, at most LINES:
//!   limits    the checks.limits values above their defaults, with what QA no longer reports under them (a raised
//!             plantH or self makes QA stricter, and speed, knee and balance limits only opt a style check in)
//!   parts     checks.supports entries naming no part (CAPSULES: "thigh" has no side): they carry nothing
//!   never     entries whose part's skin never comes within NEAR (support.js) of their object: a false support
//!   claims    entries whose tol alone carries frames (nothing else does: support.js) where the part's skin is farther
//!             than NEAR from the object
//!   redundant entries the skin model carries the body on wherever they do (support.js): not needed
use super::seam_b::{entries, ix, items, js_str, nn, ns, truthy, JsVal, Out};
use super::support::{box_dist, skin_carries, BoxT, NEAR};
use crate::math as jm;

const NOT_RELAXED: [&str; 6] = ["plantH", "self", "speedCore", "speedLimb", "knee", "balance"];
fn hides(k: &str) -> Option<&'static str> {
	Some(match k {
		"allow" => "COLLIDE",
		"groundAllow" => "GROUND",
		"reach" => "REACH",
		"slide" => "SLIDE",
		"accCore" | "accLimb" => "POP, ACC",
		"flip" => "FLIP",
		"headAllow" => "FACE",
		"body" | "skin" => "BODY",
		"hands" => "SELF",
		"object" => "OBJECT",
		"grab" => "GRAB",
		_ => return None,
	})
}
/// A capsule's skin lies within this (m) outside its surface (the capsules sit up to 10 cm off the skin: floor.js).
const SKIN_OUT: f64 = 0.1;
const SUPPORT_TOL: f64 = 0.04;
const LINES: usize = 5;
const LISTED: usize = 4;
fn r3(v: f64) -> f64 {
	jm::round(v * 1000.0) / 1000.0
}
/// At most LISTED items of a list, the rest counted.
fn listed(items: &[String]) -> String {
	let head = items.iter().take(LISTED).cloned().collect::<Vec<_>>().join(", ");
	if items.len() > LISTED {
		format!("{} (+{} more)", head, items.len() - LISTED)
	} else {
		head
	}
}

fn limits_line(out: &dyn Out, limits: &JsVal) -> Option<String> {
	let qa = out.qa_limits();
	let up: Vec<(String, f64)> = entries(limits).into_iter().filter_map(|(k, v)| {
		let x = v.num()?;
		let d = qa.get(&k).num()?;
		(x > d && !NOT_RELAXED.contains(&k.as_str())).then_some((k, x))
	}).collect();
	if up.is_empty() {
		return None;
	}
	let mut kinds: Vec<String> = Vec::new();
	for (k, _) in &up {
		for kind in hides(k).map(|h| h.to_string()).unwrap_or_else(|| k.clone()).split(", ") {
			if !kinds.iter().any(|x| x == kind) {
				kinds.push(kind.to_string());
			}
		}
	}
	let list = up.iter().map(|(k, v)| format!("{} {} (default {})", k, ns(*v), js_str(qa.get(k)))).collect::<Vec<_>>().join(", ");
	Some(format!("checks.limits above the defaults: {}: {} under them go unreported; fix the motion, not the limit", list, kinds.join(", ")))
}

struct Claimed {
	f: i64,
	near: bool,
	d: f64,
}
struct Read {
	part: String,
	tol: f64,
	nearest: f64,
	ever: bool,
	seen: bool,
	frames: Vec<Claimed>,
}

/// Per frame of out: does entry sp's capsule test (style.js supported) carry the body, and how near its part's skin
/// comes to the object.
fn read_support(out: &dyn Out, sp: &JsVal) -> Read {
	let sk = out.sk();
	let part = if sp.get("part").is_nullish() { "hips".to_string() } else { js_str(sp.get("part")) };
	let caps = out.capsules_for(sk);
	let cap = caps.iter().find(|c| c.part == part).expect("readSupport: the entry's capsule");
	let tol = nn(sp.get("tol"), SUPPORT_TOL);
	let side = part.chars().last().map(|c| c.to_string()).unwrap_or_default();
	let hand = part == "hand_l" || part == "hand_r";
	let fingers = format!("fingers_{}", side);
	let keep = |p: &str| if hand { p == part || p == fingers } else { p == part };
	let object = js_str(sp.get("object"));
	let mut frames = Vec::new();
	let (mut nearest, mut ever, mut seen) = (f64::INFINITY, false, false);
	for (f, fr) in out.frames().iter().enumerate() {
		let all = out.objects_at(f as i64);
		let bx = all.get(&object);
		if !truthy(bx.get("half")) {
			continue;
		}
		seen = true;
		let p = &fr.s.p;
		let gap = jm::min_of(&out.seg_points(p[ix(sk, &cap.a)], p[ix(sk, &cap.b)]).into_iter().map(|q| out.sd_box(q, bx)).collect::<Vec<_>>()) - cap.r;
		let claimed = gap < tol;
		if !claimed && (ever || gap > NEAR + SKIN_OUT) {
			continue;
		}
		let b = BoxT::of(bx);
		let mut d = f64::INFINITY;
		let near = out.visit_skin(sk, &fr.s, &mut |_, x, y, z, r| {
			d = jm::min(d, box_dist(&b, x, y, z) - r);
			d < NEAR
		}, Some(&keep));
		nearest = jm::min(nearest, d);
		ever = ever || near;
		if claimed {
			frames.push(Claimed { f: f as i64, near, d });
		}
	}
	Read { part, tol, nearest, ever, seen, frames }
}

/// Frames (indexes of out.frames) as absolute runs, at most 3: "f65-66, f122-137".
fn span(fs: &[i64], f0: i64) -> String {
	let mut runs: Vec<[i64; 2]> = Vec::new();
	for &f in fs {
		match runs.last_mut() {
			Some(last) if f == last[1] + 1 => last[1] = f,
			_ => runs.push([f, f]),
		}
	}
	let text = runs.iter().take(3).map(|[a, b]| format!("f{}{}", a + f0, if b > a { format!("-{}", b + f0) } else { String::new() })).collect::<Vec<_>>().join(", ");
	if runs.len() > 3 {
		format!("{}, ...", text)
	} else {
		text
	}
}
/// How near a part came: the metres, or past what readSupport reads (its capsule farther than NEAR + SKIN_OUT), or no
/// such body.
fn nearest_of(r: &Read) -> String {
	if !r.seen {
		"not a scene body QA reads".into()
	} else if r.nearest.is_finite() {
		format!("nearest {} m", ns(r3(r.nearest)))
	} else {
		format!("nearest over {} m", ns(r3(NEAR + SKIN_OUT)))
	}
}

/// observations.relaxed lines for compile out and its checks ([] when the spec relaxes nothing).
pub fn relaxed_checks(out: &dyn Out, checks: &JsVal) -> Vec<String> {
	let mut lines: Vec<String> = limits_line(out, checks.get("limits")).into_iter().collect();
	let f0 = out.f0();
	let (mut unknown, mut never, mut redundant): (Vec<String>, Vec<String>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
	let mut carried: Vec<(i64, bool)> = Vec::new();
	let mut carries = |f: i64| -> bool {
		if let Some((_, c)) = carried.iter().find(|(g, _)| *g == f) {
			return *c;
		}
		let c = skin_carries(out, f);
		carried.push((f, c));
		c
	};
	let capsules = out.capsules();
	for (i, sp) in items(checks.get("supports")).iter().enumerate() {
		let part = if sp.get("part").is_nullish() { "hips".to_string() } else { js_str(sp.get("part")) };
		if !capsules.iter().any(|c| c.part == part) {
			unknown.push(js_str(sp.get("part")));
			continue;
		}
		// the frames only this entry keeps out of FLOAT with its part off its object: nothing else carries the body there
		let r = read_support(out, sp);
		let object = js_str(sp.get("object"));
		let at = format!("checks.supports[{}] {} on {}", i, r.part, object);
		let off: Vec<&Claimed> = if r.ever { r.frames.iter().filter(|x| !x.near && !carries(x.f)).collect() } else { Vec::new() };
		if !r.ever && !r.frames.is_empty() {
			lines.push(format!("{}: {} never comes within {} m of {} ({}), yet tol {} carries {}", at, r.part, ns(NEAR), object, nearest_of(&r), ns(r.tol), span(&r.frames.iter().map(|x| x.f).collect::<Vec<_>>(), f0)));
		} else if !r.ever {
			never.push(format!("[{}] {} on {} ({})", i, r.part, object, nearest_of(&r)));
		} else if !off.is_empty() {
			lines.push(format!("{}: tol {} alone carries {}, {} up to {} m off {}", at, ns(r.tol), span(&off.iter().map(|x| x.f).collect::<Vec<_>>(), f0), r.part, ns(r3(jm::max_of(&off.iter().map(|x| x.d).collect::<Vec<_>>()))), object));
		} else if r.frames.iter().all(|x| carries(x.f)) {
			redundant.push(format!("[{}] {}", i, r.part));
		}
	}
	if !unknown.is_empty() {
		let mut once: Vec<String> = Vec::new();
		for u in unknown {
			if !once.contains(&u) {
				once.push(u);
			}
		}
		let parts = capsules.iter().map(|c| c.part.clone()).filter(|p| !p.ends_with("_r")).collect::<Vec<_>>().join(", ");
		lines.push(format!("checks.supports part {}: no such part (sides: thigh_l, thigh_r, ...; parts: {}): those entries carry nothing", listed(&once), parts));
	}
	if !never.is_empty() {
		lines.push(format!("checks.supports {}: never within {} m of it: a support the body does not touch carries nothing true", listed(&never), ns(NEAR)));
	}
	if !redundant.is_empty() {
		lines.push(format!("checks.supports {}: the skin on the floor or a hand on a body carries it wherever they do: not needed", listed(&redundant)));
	}
	if lines.len() > LINES {
		let more = lines.len() - LINES + 1;
		lines.truncate(LINES - 1);
		lines.push(format!("{} more relaxed checks", more));
	}
	lines
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn spans_and_lists() {
		assert_eq!(span(&[3, 4, 5, 9, 20, 21, 30], 60), "f63-65, f69, f80-81, ...");
		assert_eq!(span(&[0], 0), "f0");
		let l: Vec<String> = ["a", "b", "c", "d", "e", "f"].iter().map(|s| s.to_string()).collect();
		assert_eq!(listed(&l), "a, b, c, d (+2 more)");
		assert_eq!(hides("accLimb"), Some("POP, ACC"));
	}
}
