//! The kernel's bodies and body facts against today's JavaScript on many motions (tools/body-corpus.mjs):
//!   cargo run --release -p cc-measure --example body_corpus -- <corpus dir> [<report.json>]
//! Per motion: every joint, joint turn and drawn part at every sampled frame (tolerance 0.0001 m), the lowest foot
//! point and joint; then per kind of body fact what the JavaScript tells and what the kernel tells of the same
//! document: `pose` text, `travel` runs, `floor` (measure.mjs footLow / jointLow past 10 mm), `inside` (insideRows),
//! `contact` (contactsOf with the clip alone). A JavaScript row the kernel does not tell is a disagreement; a kernel
//! fact the JavaScript has no row for is counted by its cause (an object or a body the motion's scene did not name,
//! the body's own seat or hold, which the JavaScript leaves out by the spec's words).

use std::collections::BTreeMap;

use cc_doc::model::Document;
use cc_doc::Value;
use cc_measure::body::body_facts;
use cc_measure::{Fact, FactKind};

const TOLERANCE: f64 = 1e-4;

fn nums(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect()
}

fn far(a: &[f64], b: &[f64]) -> f64 {
	a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
	v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn n(v: &Value, key: &str) -> f64 {
	v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[derive(Default)]
struct Tally {
	compared: usize,
	agree: usize,
	extra: BTreeMap<String, usize>,
	disagree: Vec<String>,
}

impl Tally {
	fn line(&self, kind: &str) -> String {
		let extra: Vec<String> = self.extra.iter().map(|(k, v)| format!("{v} {k}")).collect();
		format!("{kind}: {} of {} JavaScript rows agree{}{}", self.agree, self.compared, if extra.is_empty() { String::new() } else { format!("; besides: {}", extra.join(", ")) }, if self.disagree.is_empty() { String::new() } else { format!("; {} differ", self.disagree.len()) })
	}
}

fn main() {
	let args: Vec<String> = std::env::args().collect();
	let dir = args.get(1).expect("usage: body_corpus <corpus dir> [<report.json>]");
	let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".cclayproject")).collect();
	names.sort();
	let started = std::time::Instant::now();
	let (mut clips, mut bodies, mut frames, mut worst_joint, mut worst_quat, mut worst_part, mut worst_low, mut over) = (0, 0, 0usize, 0.0f64, 0.0f64, 0.0f64, 0.0f64, Vec::new());
	let (mut pose, mut travel, mut floor, mut inside, mut contact) = (Tally::default(), Tally::default(), Tally::default(), Tally::default(), Tally::default());
	let mut depth_gaps: Vec<f64> = Vec::new();
	for name in &names {
		let stem = name.trim_end_matches(".cclayproject");
		let doc = Document::parse(&std::fs::read_to_string(format!("{dir}/{name}")).unwrap()).unwrap();
		let js = cc_doc::json::parse(&std::fs::read_to_string(format!("{dir}/{stem}.js.json")).unwrap()).unwrap();
		clips += 1;
		let look = cc_body::look_of(&doc).unwrap();
		let all = cc_body::bodies(&doc).unwrap();
		let mut clip_worst = 0.0f64;
		for want in js.get("bodies").and_then(Value::as_arr).unwrap() {
			let body = all.iter().find(|b| b.id == s(want, "id")).unwrap_or_else(|| panic!("{stem}: no body {}", s(want, "id")));
			bodies += 1;
			for frame in want.get("frames").and_then(Value::as_arr).unwrap() {
				let f = n(frame, "frame") as u32;
				let p = cc_body::pose_at(&doc, body, f).unwrap();
				for (j, w) in frame.get("joints").and_then(Value::as_arr).unwrap().iter().enumerate() {
					let d = far(&p.joints[j], &nums(Some(w)));
					worst_joint = worst_joint.max(d);
					clip_worst = clip_worst.max(d);
				}
				for (j, w) in frame.get("quats").and_then(Value::as_arr).unwrap().iter().enumerate() {
					let (q, w) = (p.quats[j], nums(Some(w)));
					worst_quat = worst_quat.max(far(&q, &w).min(far(&[-q[0], -q[1], -q[2], -q[3]], &w)));
				}
				for (part, w) in cc_body::parts_at(look, body, &p).unwrap().iter().zip(frame.get("parts").and_then(Value::as_arr).unwrap()) {
					assert_eq!(part.name, s(w, "name"));
					let d = far(&part.centre, &nums(w.get("centre"))).max(far(&part.half, &nums(w.get("half"))));
					worst_part = worst_part.max(d);
					clip_worst = clip_worst.max(d);
				}
				let (foot, joint) = cc_body::lowest_at(body, &p).unwrap();
				worst_low = worst_low.max((foot - n(frame, "lowestFootY")).abs()).max((joint - n(frame, "lowestJointY")).abs());
				frames += 1;
			}
		}
		if clip_worst > TOLERANCE {
			over.push(format!("{stem}: {clip_worst:.6} m"));
		}

		let facts = body_facts(&doc).unwrap();
		let ids: Vec<(String, String)> = js.path(&["ids", "characters"]).and_then(Value::as_obj).unwrap().iter().map(|(w, s)| (w.clone(), s.as_str().unwrap_or("").to_string())).collect();
		let studio = |w: &str| ids.iter().find(|(a, _)| a == w).map(|(_, b)| b.clone()).unwrap_or_default();
		let props: Vec<(String, String)> = js.path(&["ids", "props"]).and_then(Value::as_obj).unwrap().iter().map(|(p, o)| (p.clone(), o.as_str().unwrap_or("").to_string())).collect();
		let object = |p: &str| props.iter().find(|(a, _)| a == p).map(|(_, b)| b.clone()).unwrap_or_default();
		let of = |kind: FactKind, who: &str| -> Vec<&Fact> { facts.iter().filter(|f| f.kind == kind && f.subject == who).collect() };
		// pose
		for (writer, id) in &ids {
			let line = js.path(&["agent", "bodies"]).and_then(|b| b.get(&format!("{writer} ({id})")).or_else(|| b.get(writer))).and_then(Value::as_str).unwrap_or("");
			let ours = of(FactKind::Pose, id);
			pose.compared += 1;
			if ours.len() == 1 && ours[0].text == line {
				pose.agree += 1;
			} else {
				pose.disagree.push(format!("{stem} {id}: kernel {:?} | JavaScript {line}", ours.first().map(|f| &f.text)));
			}
		}
		// travel
		for (writer, id) in &ids {
			let want: Vec<&Value> = js.get("travel").and_then(Value::as_arr).unwrap().iter().filter(|t| s(t, "who") == writer).collect();
			let ours = of(FactKind::Travel, id);
			for (i, t) in want.iter().enumerate() {
				travel.compared += 1;
				let r2 = |v: f64| (v * 100.0).round() / 100.0;
				match ours.get(i) {
					Some(f) if (f.frames.0 as f64, f.frames.1 as f64) == (n(t, "a"), n(t, "b")) && f.data.get("distanceM").and_then(Value::as_f64) == Some(r2(n(t, "distance"))) && f.data.get("seconds").and_then(Value::as_f64) == Some(r2(n(t, "seconds"))) && f.data.get("speedMps").and_then(Value::as_f64) == Some(r2(n(t, "speed"))) => travel.agree += 1,
					other => travel.disagree.push(format!("{stem} {id}: kernel {:?} f{:?} | JavaScript {} f{}-{} {} m {} s {} m/s", other.map(|f| &f.text), other.map(|f| f.frames), s(t, "verb"), n(t, "a"), n(t, "b"), n(t, "distance"), n(t, "seconds"), n(t, "speed"))),
				}
			}
			if ours.len() > want.len() {
				*travel.extra.entry("runs the JavaScript has not".into()).or_default() += ours.len() - want.len();
			}
		}
		// floor: measure.mjs tells the lowest foot point and the lowest joint of all bodies, past 10 mm under
		let js_under = js.get("rows").and_then(Value::as_arr).unwrap().iter().any(|r| n(r, "value") < -10.0);
		let ours_under = facts.iter().any(|f| f.kind == FactKind::Floor);
		floor.compared += 1;
		if js_under == ours_under {
			floor.agree += 1;
		} else {
			floor.disagree.push(format!("{stem}: JavaScript under {js_under}, kernel {ours_under}"));
		}
		// inside
		let spec_text = js.get("spec").map(Value::to_json).unwrap_or_default();
		let mut matched: Vec<*const Fact> = Vec::new();
		for row in js.get("inside").and_then(Value::as_arr).unwrap() {
			let Some(who) = row.get("who").and_then(Value::as_str) else { continue };
			let (id, obj) = (studio(who), object(s(row, "prop")));
			inside.compared += 1;
			let ours = of(FactKind::Inside, &id).into_iter().find(|f| f.data.get("objectId").and_then(Value::as_str) == Some(obj.as_str()));
			let js_depth = n(row, "valueMm") / 1000.0;
			match ours {
				Some(f) => {
					matched.push(f as *const Fact);
					let depth = f.data.get("depthM").and_then(Value::as_f64).unwrap_or(0.0);
					depth_gaps.push(depth - js_depth);
					let same = f.data.get("part").and_then(Value::as_str) == Some(s(row, "part")) && f.data.get("atFrame").and_then(Value::as_f64) == Some(n(row, "frame")) && f.data.get("frameCount").and_then(Value::as_f64) == Some(n(row, "frames")) && (depth - js_depth).abs() <= 0.005;
					let (kf, jf) = (f.data.get("frameCount").and_then(Value::as_f64).unwrap_or(0.0), n(row, "frames"));
					let at_gap = (f.data.get("atFrame").and_then(Value::as_f64).unwrap_or(0.0) - n(row, "frame")).abs();
					let spec_words = spec_text.contains(&format!("\"on\":\"{}\"", s(row, "prop"))) || spec_text.contains(&format!("\"prop\":\"{}\"", s(row, "prop")));
					if same {
						inside.agree += 1;
					} else if kf == jf && (depth - js_depth).abs() <= 0.005 && at_gap <= 3.0 {
						*inside.extra.entry("differ only in the deepest frame, a near tie (depths within 0.005 m, at most 3 frames apart)".into()).or_default() += 1;
					} else if kf > jf && spec_words && (depth + 0.005 >= js_depth) {
						*inside.extra.entry("differ by frames the JavaScript leaves out by the spec's words (a sit, lie, carry or hold of that prop): the kernel counts them".into()).or_default() += 1;
					} else {
						inside.disagree.push(format!("{stem} {id} in {obj}: kernel {} f{}-{} | JavaScript {} {:.4} m at f{} on {} frames f{}-{}", f.text, f.frames.0, f.frames.1, s(row, "part"), js_depth, n(row, "frame"), n(row, "frames"), n(row, "first"), n(row, "last")));
					}
				}
				None => inside.disagree.push(format!("{stem} {id} in {obj}: kernel none | JavaScript {} {:.4} m at f{} on {} frames", s(row, "part"), js_depth, n(row, "frame"), n(row, "frames"))),
			}
		}
		for f in facts.iter().filter(|f| f.kind == FactKind::Inside && !matched.contains(&(*f as *const Fact))) {
			let obj = f.data.get("objectId").and_then(Value::as_str).unwrap_or("");
			let prop = props.iter().find(|(_, o)| o == obj).map(|(p, _)| p.clone());
			let cause = if all.iter().any(|b| b.id == obj) {
				"in another body (the JavaScript's inside rows read props)"
			} else if prop.is_none() {
				"in an object the motion's scene does not name"
			} else if prop.as_ref().is_some_and(|p| spec_text.contains(&format!("\"on\":\"{p}\"")) || spec_text.contains(&format!("\"prop\":\"{p}\""))) {
				"with a prop the spec sits on, carries or holds (left out by the spec's words)"
			} else {
				"other (listed)"
			};
			*inside.extra.entry(cause.into()).or_default() += 1;
			if cause == "other (listed)" {
				inside.disagree.push(format!("{stem}: kernel only: {} {} f{}-{}", f.subject, f.text, f.frames.0, f.frames.1));
			}
		}
		// contacts
		let mut matched: Vec<*const Fact> = Vec::new();
		// the JavaScript rows the kernel counts in a body's "more places" fact of that object (past CONTACT_ROWS)
		let mut counted: Vec<(*const Fact, f64)> = Vec::new();
		for c in js.get("contacts").and_then(Value::as_arr).unwrap() {
			let obj = object(s(c, "prop"));
			for row in c.get("rows").and_then(Value::as_arr).unwrap() {
				let id = studio(s(row, "who"));
				contact.compared += 1;
				let at = nums(row.get("at"));
				let ours = of(FactKind::Contact, &id).into_iter().find(|f| f.data.get("objectId").and_then(Value::as_str) == Some(obj.as_str()) && f.data.get("part").and_then(Value::as_str) == Some(s(row, "part")) && (f.frames.0 as f64, f.frames.1 as f64) == (n(row, "from"), n(row, "to")));
				match ours {
					Some(f) if far(&nums(f.data.get("at")), &at) <= 0.0100001 => {
						matched.push(f as *const Fact);
						contact.agree += 1;
					}
					None if of(FactKind::Contact, &id).into_iter().any(|f| f.data.get("objectId").and_then(Value::as_str) == Some(obj.as_str()) && f.data.get("more").is_some() && f.frames.0 as f64 <= n(row, "from") && f.frames.1 as f64 >= n(row, "to") && f.data.get("longestFrames").and_then(Value::as_f64).unwrap_or(0.0) >= n(row, "frames")) => {
						let rest = of(FactKind::Contact, &id).into_iter().find(|f| f.data.get("objectId").and_then(Value::as_str) == Some(obj.as_str()) && f.data.get("more").is_some()).unwrap() as *const Fact;
						match counted.iter_mut().find(|(f, _)| *f == rest) {
							Some(slot) => slot.1 += 1.0,
							None => counted.push((rest, 1.0)),
						}
						contact.agree += 1;
						*contact.extra.entry("JavaScript rows counted in a body's \"more places\" fact of that object (past the 6 longest)".into()).or_default() += 1;
					}
					other => {
						if let Some(f) = other {
							matched.push(f as *const Fact);
						}
						let near: Vec<String> = of(FactKind::Contact, &id).iter().filter(|f| f.data.get("objectId").and_then(Value::as_str) == Some(obj.as_str()) && f.data.get("part").and_then(Value::as_str) == Some(s(row, "part"))).map(|f| format!("f{}-{} {}", f.frames.0, f.frames.1, f.text)).collect();
						contact.disagree.push(format!("{stem} {id} {} on {obj}: JavaScript f{}-{} at {at:?} | kernel {near:?}", s(row, "part"), n(row, "from"), n(row, "to")));
					}
				}
			}
		}
		for f in facts.iter().filter(|f| f.kind == FactKind::Contact && !matched.contains(&(*f as *const Fact))) {
			let obj = f.data.get("objectId").and_then(Value::as_str).unwrap_or("");
			if let Some(more) = f.data.get("more").and_then(Value::as_f64) {
				// a "more places" fact counts exactly the JavaScript rows it stands for (on a prop of the motion's scene)
				let rows = counted.iter().find(|(c, _)| *c == f as *const Fact).map(|(_, k)| *k).unwrap_or(0.0);
				if props.iter().any(|(_, o)| o == obj) && rows != more {
					contact.disagree.push(format!("{stem}: {} f{}-{} {}: the JavaScript has {rows} rows past the longest", f.subject, f.frames.0, f.frames.1, f.text));
				}
				continue;
			}
			let cause = if !props.iter().any(|(_, o)| o == obj) { "on an object the motion's scene does not name" } else { "other (listed)" };
			*contact.extra.entry(cause.into()).or_default() += 1;
			if cause == "other (listed)" {
				contact.disagree.push(format!("{stem}: kernel only: {} f{}-{} {}", f.subject, f.frames.0, f.frames.1, f.text));
			}
		}
	}
	depth_gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
	let q = |p: f64| depth_gaps.get(((depth_gaps.len() as f64 - 1.0) * p).round() as usize).copied().unwrap_or(0.0);
	let mut out = vec![
		format!("{clips} motions, {bodies} bodies, {frames} body frames in {:.1} s", started.elapsed().as_secs_f64()),
		format!("joints within {worst_joint:.7} m, joint turns within {worst_quat:.7}, drawn parts within {worst_part:.7} m, lowest points within {worst_low:.7} m; motions past {TOLERANCE} m: {}", over.len()),
		pose.line("pose"),
		travel.line("travel"),
		floor.line("floor (per motion: under the floor past 0.01 m or not)"),
		inside.line("inside"),
		format!("inside depth, the kernel's told depth (to 0.01 m) less the JavaScript's, metres: least {:.4}, median {:.4}, most {:.4} ({} pairs)", q(0.0), q(0.5), q(1.0), depth_gaps.len()),
		contact.line("contact"),
	];
	for t in [&pose, &travel, &floor, &inside, &contact] {
		for d in t.disagree.iter().take(40) {
			out.push(format!("  {d}"));
		}
	}
	for o in over.iter().take(20) {
		out.push(format!("  past tolerance: {o}"));
	}
	let text = out.join("\n");
	println!("{text}");
	if let Some(path) = args.get(2) {
		std::fs::write(path, format!("{text}\n")).unwrap();
	}
}
