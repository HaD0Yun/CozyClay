//! qa/near.js. Measured, not judged (output.observations.near): how close each hand and foot comes to the scene
//! objects. A hand is its palm and its five fingertips, a foot its sole (geometry.js solePoints); every scene body is a
//! box at its pose that frame (object-pose.js: carried, hinged or still). Per frame the nearest body within FAR m names
//! its top group (the object) and the body (the part); consecutive frames near the same object make a run, and the RUNS
//! closest runs are kept, in frame order. gap is the signed distance to the box (sdBox), < 0 inside. No run: nothing
//! within FAR m. A hand is not measured against what it carries (it is on it), and a follow record (it rides the body)
//! is none of these objects.
//! Why: a hand meant to strum floated 20 cm in front of a guitar with QA clean (session df388a9b), and a toe went 4 cm
//! into a stair's edge during a swing (session e7edb718); no other answer said so.
use super::seam_b::{baked_at, cm, entries, ix, items, js_str, mat, nn, num, obj, truthy, v3_of, JsVal, Out, Pose, Sk, V3};
use crate::math as jm;

const FAR: f64 = 0.3;
const RUNS: usize = 2;
const TIPS: [&str; 5] = ["Thumb4", "Index4", "Middle4", "Ring4", "Pinky4"];
fn r3(v: f64) -> f64 {
	jm::round(v * 1000.0) / 1000.0
}

pub const NEAR_UNITS: &str = "near: hand (palm, fingertips), foot (sole) to the nearest object within 0.3 m (top group; part: the body at the closest frame), 2 closest runs; gap [min, f, max, f] m, < 0 inside";

const KEYS: [&str; 4] = ["hand_l", "hand_r", "foot_l", "foot_r"];

/// The effector points of a solved pose s, in KEYS order.
fn effector_points(out: &dyn Out, sk: &dyn Sk, s: &Pose) -> Vec<Vec<V3>> {
	let mut hands = Vec::new();
	let mut feet = Vec::new();
	for side in ["Left", "Right"] {
		let palm = cm::scale(cm::add(s.p[ix(sk, &format!("{}Hand", side))], s.p[ix(sk, &format!("{}HandMiddle1", side))]), 0.5);
		let mut h = vec![palm];
		h.extend(TIPS.iter().filter_map(|t| sk.index(&format!("{}Hand{}", side, t)).and_then(|i| s.p.get(i).copied())));
		hands.push(h);
		let sole = out.sole_points(sk, s, side);
		feet.push(vec![sole.heel, sole.ball, sole.tip]);
	}
	vec![hands[0].clone(), hands[1].clone(), feet[0].clone(), feet[1].clone()]
}

/// True while a spec.objects entry over body `id` (its own or a group's) hides it at absolute frame f.
fn hidden_at(out: &dyn Out, id: &str, f: i64) -> bool {
	let mut ids = vec![id.to_string()];
	ids.extend(items(out.scene().get("objects").get(id).get("ancestors")).iter().map(js_str));
	ids.iter().any(|k| {
		let o = out.spec().get("objects").get(k);
		truthy(o.get("visible")) && !(nn(baked_at(out, &js_str(o.get("visible")), f), 0.0) > 0.5)
	})
}

struct NBox {
	id: String,
	root: String,
	hand: Option<String>,
	b: JsVal,
	c: V3,
	r: f64,
}

/// The scene bodies at absolute frame f as boxes with their top group, the hand carrying them and a bounding sphere;
/// follow records left out.
fn boxes_at(out: &dyn Out, f: i64) -> Vec<NBox> {
	let (scene, spec) = (out.scene(), out.spec());
	let mut boxes = Vec::new();
	for (id, o) in entries(scene.get("objects")) {
		let up: Vec<String> = items(o.get("ancestors")).iter().map(js_str).collect();
		if std::iter::once(&id).chain(up.iter()).any(|k| out.is_follow(spec.get("objects").get(k))) || hidden_at(out, &id, f) {
			continue;
		}
		let Some(pose) = out.object_pose_at(&id, f) else { continue };
		let half = v3_of(o.get("half"));
		let r = mat(pose.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
		let b = obj(vec![("pos", pose.get("pos").clone()), ("R", pose.get("R").clone()), ("half", o.get("half").clone())]);
		boxes.push(NBox {
			root: up.last().cloned().unwrap_or_else(|| id.clone()),
			hand: out.hand_of(&id, f),
			c: cm::add(v3_of(pose.get("pos")), cm::apply(r, [0.0, half[1], 0.0])),
			r: cm::len(half),
			b,
			id,
		});
	}
	boxes
}

/// Nearest box to a point set: (root, part, gap) within FAR, else None; the boxes hand `side` carries are left out.
fn nearest(out: &dyn Out, points: &[V3], boxes: &[NBox], side: Option<&str>) -> Option<(String, String, f64)> {
	let c = cm::scale(points.iter().fold([0.0, 0.0, 0.0], |a, p| cm::add(a, *p)), 1.0 / points.len() as f64);
	let spread = jm::max_of(&points.iter().map(|p| cm::dist(*p, c)).collect::<Vec<_>>());
	let mut best: Option<(String, String, f64)> = None;
	for b in boxes {
		if side.is_some() && b.hand.as_deref() == side {
			continue;
		}
		if cm::dist(c, b.c) - b.r - spread > best.as_ref().map(|x| x.2).unwrap_or(FAR) {
			continue;
		}
		let gap = jm::min_of(&points.iter().map(|p| out.sd_box(*p, &b.b)).collect::<Vec<_>>());
		if gap <= FAR && best.as_ref().is_none_or(|x| gap < x.2) {
			best = Some((b.root.clone(), b.id.clone(), gap));
		}
	}
	best
}

struct Run {
	object: String,
	part: String,
	frames: [i64; 2],
	gap: [f64; 4],
}

/// Runs of frames with the same nearest object -> the RUNS closest, in frame order.
fn runs_of(rows: &[Option<(String, String, f64)>], f0: i64) -> Vec<JsVal> {
	let mut runs: Vec<Run> = Vec::new();
	for (i, row) in rows.iter().enumerate() {
		let Some((root, part, gap)) = row else { continue };
		let f = i as i64 + f0;
		match runs.last_mut() {
			Some(last) if last.object == *root && last.frames[1] == f - 1 => {
				last.frames[1] = f;
				if *gap < last.gap[0] {
					last.gap[0] = *gap;
					last.gap[1] = f as f64;
					last.part = part.clone();
				}
				if *gap > last.gap[2] {
					last.gap[2] = *gap;
					last.gap[3] = f as f64;
				}
			}
			_ => runs.push(Run { object: root.clone(), part: part.clone(), frames: [f, f], gap: [*gap, f as f64, *gap, f as f64] }),
		}
	}
	runs.sort_by(|a, b| (a.gap[0] - b.gap[0]).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	runs.truncate(RUNS);
	runs.sort_by_key(|r| r.frames[0]);
	runs.into_iter().map(|r| {
		let mut o = vec![("object".to_string(), JsVal::Str(r.object.clone()))];
		if r.part != r.object {
			o.push(("part".into(), JsVal::Str(r.part)));
		}
		o.push(("frames".into(), JsVal::array(vec![num(r.frames[0] as f64), num(r.frames[1] as f64)])));
		o.push(("gap".into(), JsVal::array(vec![num(r3(r.gap[0])), num(r.gap[1]), num(r3(r.gap[2])), num(r.gap[3])])));
		JsVal::object(o)
	}).collect()
}

/// observeNear(sk, out) -> { hand_l?, hand_r?, foot_l?, foot_r? } (None when nothing is within FAR m of any of them,
/// or the scene has no bodies). Frames are absolute (out.f0 added).
pub fn observe_near(sk: &dyn Sk, out: &dyn Out) -> Option<JsVal> {
	if entries(out.scene().get("objects")).is_empty() {
		return None;
	}
	let f0 = out.f0();
	let mut rows: [Vec<Option<(String, String, f64)>>; 4] = Default::default();
	for (i, fr) in out.frames().iter().enumerate() {
		let f = i as i64 + f0;
		let boxes = boxes_at(out, f);
		let pts = effector_points(out, sk, &fr.s);
		for (j, k) in KEYS.iter().enumerate() {
			// a hand is on what it carries: measure it against everything else
			rows[j].push(nearest(out, &pts[j], &boxes, k.strip_prefix("hand_")));
		}
	}
	let near: Vec<(String, JsVal)> = KEYS.iter().enumerate().filter_map(|(j, k)| {
		let r = runs_of(&rows[j], f0);
		(!r.is_empty()).then(|| (k.to_string(), JsVal::array(r)))
	}).collect();
	if near.is_empty() {
		None
	} else {
		Some(JsVal::object(near))
	}
}
