//! Port of `src/motion3/refs.js` (153 lines). C2. Point references, the one grammar goals, probes and the timeline
//! use (spec.checks keep their older joint/prop/anchor subset, validate-common.js refOk):
//!   joint:<Bone> | bone:<Bone>          the bone's joint (the two are the same; names go through bones.js)
//!   prop:<prop>.<point>                 a point of a held prop (spec.props; "origin" always exists)
//!   anchor:<name>                       a spec anchor, resolved as the compiler resolves it
//!   landmark:mouth                      the measured face landmark
//!   person:<id>.<Bone>                  another character's joint where its installed take has it (people.js)
//!   object:<id>[.center|.top|.base|.rim] a body or a group (object-pose.js objectBoxesAt): the centre, top-face centre
//!                                       or bottom-face centre of the world AABB of its part boxes' corners (default
//!                                       center); .rim is its opening (a cup's, a can's): the top face of its highest
//!                                       part in the part's own axes, so it tilts with it, and measured against another
//!                                       point the edge of that face nearest the point (where a lip meets a cup)
//! Frames are absolute; a frame outside the compiled window (out.f0 ..) answers None.
use super::edit_lanes::{Body, CompiledOut, Lanes};
use super::edit_vals::{entries, get, truthy};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, scale, sub, V};
use cc_pose::m::motion3_compiler_skeleton::{bone_point_typed, Skeleton};

fn syntax(kind: &str) -> &'static str {
	match kind {
		"joint" => "joint:<Bone>",
		"bone" => "bone:<Bone>",
		"prop" => "prop:<prop>.<point>",
		"anchor" => "anchor:<name>",
		"landmark" => "landmark:mouth",
		"object" => "object:<id>[.center|.top|.base|.rim]",
		"person" => "person:<id>.<Bone>",
		_ => "undefined",
	}
}

/// A parsed ref: { kind, name, point } (point None where the JS has null).
#[derive(Clone, Debug, PartialEq)]
pub struct Ref {
	pub kind: String,
	pub name: String,
	pub point: Option<String>,
}

const POINTS: [&str; 4] = ["center", "top", "base", "rim"];

/// `parse(ref)`: `^([a-z]+):(.+)$`.
pub fn parse(r: &str) -> Option<Ref> {
	let colon = r.find(':')?;
	let (kind, rest) = (&r[..colon], &r[colon + 1..]);
	if kind.is_empty() || !kind.bytes().all(|b| b.is_ascii_lowercase()) || rest.is_empty() {
		return None;
	}
	let kind = kind.to_string();
	match kind.as_str() {
		"prop" => {
			let mut parts = rest.split('.');
			let name = parts.next().unwrap_or("").to_string();
			let point = parts.next().unwrap_or("").to_string();
			Some(Ref { kind, name, point: Some(point) })
		}
		"object" => {
			// /^(.+)\.(center|top|base|rim)$/s: the name is everything before the last such suffix
			for p in POINTS {
				let suffix = format!(".{p}");
				if rest.len() > suffix.len() && rest.ends_with(&suffix) {
					return Some(Ref { kind, name: rest[..rest.len() - suffix.len()].to_string(), point: Some(p.to_string()) });
				}
			}
			Some(Ref { kind, name: rest.to_string(), point: None })
		}
		"person" => {
			let dot = rest.rfind('.');
			match dot {
				Some(d) if d > 0 => Some(Ref { kind, name: rest[..d].to_string(), point: Some(rest[d + 1..].to_string()) }),
				_ => Some(Ref { kind, name: rest.to_string(), point: Some(String::new()) }),
			}
		}
		_ => Some(Ref { kind, name: rest.to_string(), point: None }),
	}
}

fn corners(b: &Body) -> Vec<V> {
	let mut out = Vec::with_capacity(8);
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				out.push(add(b.pos, apply(&b.r, [x * b.half[0], y * b.half[1], z * b.half[2]])));
			}
		}
	}
	out
}

fn boxes_point(boxes: &[Body], which: Option<&str>) -> V {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for b in boxes {
		for p in corners(b) {
			for i in 0..3 {
				lo[i] = crate::math::min(lo[i], p[i]);
				hi[i] = crate::math::max(hi[i], p[i]);
			}
		}
	}
	let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
	match which {
		Some("top") => [c[0], hi[1], c[2]],
		Some("base") => [c[0], lo[1], c[2]],
		_ => c,
	}
}

/// An opening: { o (centre), n (axis), r (the smaller half width) }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
	pub o: V,
	pub n: V,
	pub r: f64,
}

/// `openingOf(boxes)`: the top face of the highest part in its own axes; None for no boxes.
pub fn opening_of(boxes: &[Body]) -> Option<Opening> {
	let tops = boxes.iter().map(|b| Opening { o: add(b.pos, apply(&b.r, [0.0, 2.0 * b.half[1], 0.0])), n: [b.r[0][1], b.r[1][1], b.r[2][1]], r: crate::math::min(b.half[0], b.half[2]) });
	tops.reduce(|p, q| if q.o[1] > p.o[1] { q } else { p })
}

/// The point of an opening's edge nearest p (its centre when p is on the axis).
fn rim_near(op: &Opening, p: V) -> V {
	let v = sub(p, op.o);
	let along = v[0] * op.n[0] + v[1] * op.n[1] + v[2] * op.n[2];
	let across = sub(v, scale(op.n, along));
	let d = len(across);
	if d > 1e-6 {
		add(op.o, across.map(|x| (x * op.r) / d))
	} else {
		op.o
	}
}

/// The frame index of absolute frame f, when the compile has it.
pub fn frame_index<O: CompiledOut + ?Sized>(out: &O, f: i64) -> Option<usize> {
	let i = f - out.f0();
	(i >= 0 && (i as usize) < out.frames_len()).then_some(i as usize)
}

/// `refPoint(out, f, ref)`: the world point of `ref` at absolute frame f, or None.
pub fn ref_point<L: Lanes>(l: &L, out: &L::Out, f: i64, r: &str) -> Option<V> {
	let i = frame_index(out, f)?;
	let r = parse(r)?;
	let s = out.state(i)?;
	let sk = out.sk();
	match r.kind.as_str() {
		"joint" | "bone" => {
			let bone = l.resolve_bone(sk, &r.name).0?;
			s.p.get(sk.idx(&bone)?).copied().flatten()
		}
		"prop" => out.prop_point(i, &r.name, r.point.as_deref().unwrap_or("")),
		"anchor" => {
			if truthy(get(get(out.spec(), "anchors"), &r.name)) {
				l.resolve_anchor(out, &r.name, i, f)
			} else {
				None
			}
		}
		"landmark" => {
			let local = match r.name.as_str() {
				"mouth" => sk.landmarks.mouth,
				"headCentre" => sk.landmarks.head_centre,
				_ => return None,
			};
			Some(bone_point_typed(s, sk.idx("Head")?, local))
		}
		"object" => {
			let boxes = l.object_boxes_at(out, &r.name, f)?;
			if r.point.as_deref() == Some("rim") {
				opening_of(&boxes).map(|op| op.o)
			} else {
				Some(boxes_point(&boxes, r.point.as_deref()))
			}
		}
		"person" => l.person_joint(out.scene(), &r.name, r.point.as_deref().unwrap_or(""), f),
		_ => None,
	}
}

/// `refDistance(out, f, a, b)`: metres between refs a and b at absolute frame f, or None when either is unknown there.
/// A bare object:<id> means "to the object's surface" (sdBox, 0 inside); two bare objects measure a's centre to b's
/// surface; an opening (.rim) against another point measures to the edge of it nearest that point.
pub fn ref_distance<L: Lanes>(l: &L, out: &L::Out, f: i64, a: &str, b: &str) -> Option<f64> {
	let bare = |r: &str| parse(r).filter(|r| r.kind == "object" && r.point.is_none());
	let surf = match (bare(a), bare(b)) {
		(_, Some(rb)) => Some((a, rb)),
		(Some(ra), None) => Some((b, ra)),
		_ => None,
	};
	if let Some((other, own)) = surf {
		let p = ref_point(l, out, f, other)?;
		let boxes = l.object_boxes_at(out, &own.name, f)?;
		let d = crate::math::min_of(&boxes.iter().map(|x| l.sd_box(p, x)).collect::<Vec<_>>());
		return Some(crate::math::max(0.0, d));
	}
	let rim = |r: &str| parse(r).filter(|r| r.kind == "object" && r.point.as_deref() == Some("rim"));
	let (ra, rb) = (rim(a), rim(b));
	if ra.is_some() || rb.is_some() {
		let (own, other) = match ra {
			Some(ra) => (ra, b),
			None => (rb.unwrap(), a),
		};
		let p = ref_point(l, out, f, other);
		let op = l.object_boxes_at(out, &own.name, f).and_then(|bx| opening_of(&bx));
		return match (p, op) {
			(Some(p), Some(op)) => Some(len(sub(p, rim_near(&op, p)))),
			_ => None,
		};
	}
	let p = ref_point(l, out, f, a)?;
	let q = ref_point(l, out, f, b)?;
	Some(len(sub(p, q)))
}

/// `bareRefs(spec, { sk, scene }, ref, kinds)`: the prefixed refs a bare name could mean in this spec, rig and scene.
pub fn bare_refs<L: Lanes>(l: &L, spec: &Value, sk: Option<&Skeleton>, scene: &Value, r: &str, kinds: &[String]) -> Vec<String> {
	if r.is_empty() {
		return Vec::new();
	}
	let has = |k: &str| kinds.iter().any(|x| x == k);
	let mut id = r;
	for p in POINTS {
		if let Some(x) = r.strip_suffix(&format!(".{p}")) {
			id = x;
			break;
		}
	}
	let mut split = r.split('.');
	let prop = split.next().unwrap_or("");
	let point = split.next();
	let mut out = Vec::new();
	if has("object") && (truthy(get(get(scene, "objects"), id)) || !l.parts_of(scene, id).is_empty()) {
		out.push(format!("object:{r}"));
	}
	let bone = match sk {
		Some(sk) if has("joint") || has("bone") => l.resolve_bone(sk, r).0,
		_ => None,
	};
	if let Some(bone) = bone {
		out.push(format!("{}:{bone}", if has("joint") { "joint" } else { "bone" }));
	}
	if has("anchor") && truthy(get(get(spec, "anchors"), r)) {
		out.push(format!("anchor:{r}"));
	}
	let p = get(get(spec, "props"), prop);
	if has("prop") && truthy(p) && (point == Some("origin") || truthy(get(get(p, "points"), point.unwrap_or("undefined")))) {
		out.push(format!("prop:{r}"));
	}
	if has("landmark") && r == "mouth" {
		out.push("landmark:mouth".into());
	}
	out
}

/// `bareHint`: `; did you mean "object:empty-2"?` for a bare name, or "".
fn bare_hint<L: Lanes>(l: &L, spec: &Value, sk: Option<&Skeleton>, scene: &Value, r: &str, kinds: &[String]) -> String {
	let known = bare_refs(l, spec, sk, scene, r, kinds);
	if known.is_empty() {
		String::new()
	} else {
		format!("; did you mean {}?", known.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(" or "))
	}
}

/// `checkRef(spec, err, { sk, scene }, at, ref, kinds)`: validates ref against the spec (props, anchors), the rig
/// (bones) and the scene (objects and groups); reports one message through err, prefixed `${at} "${ref}"`.
pub fn check_ref<L: Lanes>(l: &L, spec: &Value, err: &mut dyn FnMut(String), sk: Option<&Skeleton>, scene: &Value, at: &str, r: &str, kinds: &[String]) -> bool {
	let parsed = parse(r);
	let tag = format!("{at} \"{r}\"");
	let Some(p) = parsed.as_ref().filter(|p| kinds.iter().any(|k| *k == p.kind)) else {
		let hint = if parsed.is_some() { String::new() } else { bare_hint(l, spec, sk, scene, r, kinds) };
		err(format!("{tag} must be {}{hint}", kinds.iter().map(|k| syntax(k)).collect::<Vec<_>>().join(", ")));
		return false;
	};
	match p.kind.as_str() {
		"joint" | "bone" => {
			let (bone, hint) = match sk {
				Some(sk) => l.resolve_bone(sk, &p.name),
				None => (Some(p.name.clone()), String::new()),
			};
			if bone.is_none() {
				err(format!("{tag}: unknown bone{hint}"));
			}
			bone.is_some()
		}
		"prop" => {
			let point = p.point.clone().unwrap_or_default();
			let pr = get(get(spec, "props"), &p.name);
			let ok = truthy(pr) && (point == "origin" || truthy(get(get(pr, "points"), &point)));
			if !ok {
				err(format!("{tag}: spec.props has no point {}.{point}", p.name));
			}
			ok
		}
		"anchor" => {
			let anchors = get(spec, "anchors");
			let ok = truthy(get(anchors, &p.name));
			if !ok {
				let names: Vec<String> = entries(anchors).iter().map(|(k, _)| k.clone()).collect();
				err(format!("{tag}: no anchor \"{}\" in spec.anchors{}", p.name, l.did_you_mean(&p.name, &names)));
			}
			ok
		}
		"landmark" => {
			if p.name != "mouth" {
				err(format!("{tag}: the only landmark is \"mouth\""));
			}
			p.name == "mouth"
		}
		"person" => {
			let point = p.point.clone().unwrap_or_default();
			let ok = l.person_joint(scene, &p.name, &point, 0).is_some();
			if !ok {
				err(format!("{tag}: no person \"{}\" with joint \"{point}\" (people with an installed take: {})", p.name, l.people_list(scene)));
			}
			ok
		}
		_ => l.object_ok(err, scene, &tag, &p.name, true),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parse_reads_the_grammar() {
		assert_eq!(parse("joint:LeftHand"), Some(Ref { kind: "joint".into(), name: "LeftHand".into(), point: None }));
		assert_eq!(parse("prop:cup.rim.x"), Some(Ref { kind: "prop".into(), name: "cup".into(), point: Some("rim".into()) }));
		assert_eq!(parse("prop:cup"), Some(Ref { kind: "prop".into(), name: "cup".into(), point: Some(String::new()) }));
		assert_eq!(parse("object:a.b.top"), Some(Ref { kind: "object".into(), name: "a.b".into(), point: Some("top".into()) }));
		assert_eq!(parse("object:table"), Some(Ref { kind: "object".into(), name: "table".into(), point: None }));
		assert_eq!(parse("person:p1.Head"), Some(Ref { kind: "person".into(), name: "p1".into(), point: Some("Head".into()) }));
		assert_eq!(parse("person:p1"), Some(Ref { kind: "person".into(), name: "p1".into(), point: Some(String::new()) }));
		assert_eq!(parse("Joint:x"), None);
		assert_eq!(parse("hips"), None);
		assert_eq!(parse("joint:"), None);
	}

	#[test]
	fn opening_is_the_highest_top() {
		let b = |y: f64| Body::new([0.0, y, 0.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.1, 0.2, 0.05]);
		let op = opening_of(&[b(0.0), b(1.0)]).unwrap();
		assert_eq!(op.o, [0.0, 1.4, 0.0]);
		assert_eq!(op.r, 0.05);
		assert_eq!(boxes_point(&[b(0.0)], Some("top")), [0.0, 0.4, 0.0]);
		assert_eq!(boxes_point(&[b(0.0)], None), [0.0, 0.2, 0.0]);
		assert!(opening_of(&[]).is_none());
	}
}
