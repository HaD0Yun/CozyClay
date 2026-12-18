//! Port of `src/closeup-framing.js` (lane tr-camera): verify_result visual "closeup", which objects it frames and where
//! its three cameras stand. The JS names and order are kept. studio-closeup.js (the page) measures the drawn box on the
//! kernel (cc-viewport r_close.rs) and asks these through `view.camera`.
//!
//! A refusal is an error `$<CODE> <message>` (StudioProtocolError's code and words); the page's glue throws it as one.
use cc_doc::json::Value;
use cc_doc::math;

const CLOSEUP_MAX_TARGETS: usize = 4;
/// JS `CLOSEUP_PANE`.
pub const CLOSEUP_PANE: (f64, f64) = (420.0, 480.0);
const FOV: f64 = 30.0;
const MARGIN: f64 = 1.1;
const PAD: f64 = 0.02;
const MIN_HALF: f64 = 0.08;
const UP: V3 = [0.0, 1.0, 0.0];
const FIGURE_HALF: f64 = 0.28;
const GAP: f64 = 0.12;

type V3 = [f64; 3];

fn rad(d: f64) -> f64 {
	(d * math::PI) / 180.0
}
fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// motion3/compiler/math.js `norm`: a / |a|, or zero for a length at or under 1e-12.
fn norm(a: V3) -> V3 {
	let l = math::hypot3(a[0], a[1], a[2]);
	if l > 1e-12 {
		[a[0] / l, a[1] / l, a[2] / l]
	} else {
		[0.0, 0.0, 0.0]
	}
}

fn fail(message: String) -> String {
	format!("$INVALID_ARGUMENT {message}")
}

fn id_of(o: &Value) -> Option<&str> {
	o.get("id").and_then(Value::as_str)
}

/// scene-objects.js `descendantsOf(objects, id)`: breadth-first, in record order per level.
pub fn descendants_of<'a>(objects: &'a [Value], id: &str) -> Vec<&'a Value> {
	let mut out = Vec::new();
	let mut seen = vec![id.to_string()];
	let mut frontier = vec![id.to_string()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for object in objects {
			let parent = object.get("parent").and_then(Value::as_str).filter(|p| !p.is_empty());
			let oid = id_of(object).unwrap_or("").to_string();
			if parent.is_some_and(|p| frontier.iter().any(|f| f == p)) && !seen.contains(&oid) {
				seen.push(oid.clone());
				out.push(object);
				next.push(oid);
			}
		}
		frontier = next;
	}
	out
}

/// JS `closeupTargets(args, { objects, characters }, receipt)`: `{ targets, ids }`.
pub fn closeup_targets(args: &Value, objects: &[Value], characters: &[Value], receipt: Option<&Value>) -> Result<Value, String> {
	let has = |id: &str| objects.iter().any(|o| id_of(o) == Some(id));
	let asked: Vec<String> = match args.get("targets").filter(|v| !v.is_null()) {
		Some(t) => t.as_arr().unwrap_or(&[]).iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json())).collect(),
		None => receipt
			.and_then(|r| r.get("affectedIds"))
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.filter_map(Value::as_str)
			.filter(|id| has(id))
			.take(CLOSEUP_MAX_TARGETS)
			.map(str::to_string)
			.collect(),
	};
	if asked.is_empty() {
		return Err(fail("visual \"closeup\" frames objects: send targets with 1 to 4 object ids.".into()));
	}
	if asked.len() > CLOSEUP_MAX_TARGETS {
		return Err(fail(format!("visual \"closeup\" frames at most {CLOSEUP_MAX_TARGETS} objects at once; {} were sent.", asked.len())));
	}
	for id in &asked {
		if characters.iter().any(|c| id_of(c) == Some(id)) {
			return Err(fail(format!("visual \"closeup\" frames objects; {id} is a character (a contact_sheet with views frames a character).")));
		}
		if !has(id) {
			return Err(format!("$STALE_TARGET visual \"closeup\": no object {id} in this scene."));
		}
	}
	let mut ids: Vec<String> = Vec::new();
	for id in &asked {
		for one in std::iter::once(id.clone()).chain(descendants_of(objects, id).into_iter().map(|o| id_of(o).unwrap_or("").to_string())) {
			if !ids.contains(&one) {
				ids.push(one);
			}
		}
	}
	Ok(Value::obj(vec![("targets", Value::Arr(asked.into_iter().map(Value::Str).collect())), ("ids", Value::Arr(ids.into_iter().map(Value::Str).collect()))]))
}

/// A world box `{ min: [x, y, z], max }`.
#[derive(Debug, Clone, Copy)]
pub struct Box3 {
	pub min: V3,
	pub max: V3,
}

/// JS `figureSpot(box, view)`.
pub fn figure_spot(b: &Box3, view: &str) -> V3 {
	let mid = |i: usize| (b.min[i] + b.max[i]) / 2.0;
	let off = GAP + FIGURE_HALF;
	match view {
		"front" => [b.min[0] - off, 0.0, mid(2)],
		"side" => [mid(0), 0.0, b.max[2] + off],
		_ => [b.min[0] - off, 0.0, b.max[2] + off],
	}
}

fn corners(b: &Box3) -> Vec<V3> {
	let pick = |s: usize| if s == 0 { b.min } else { b.max };
	let mut out = Vec::with_capacity(8);
	for i in 0..2 {
		for j in 0..2 {
			for k in 0..2 {
				out.push([pick(i)[0], pick(j)[1], pick(k)[2]]);
			}
		}
	}
	out
}

/// One closeup camera.
#[derive(Debug, Clone)]
pub struct CloseCam {
	pub name: String,
	pub eye: V3,
	pub target: V3,
	pub quaternion: [f64; 4],
	pub fov_deg: f64,
	pub near: f64,
	pub far: f64,
}

fn max_of(v: impl Iterator<Item = f64>) -> f64 {
	v.fold(f64::NEG_INFINITY, |m, x| if x > m || x.is_nan() { x } else { m })
}
fn min_of(v: impl Iterator<Item = f64>) -> f64 {
	v.fold(f64::INFINITY, |m, x| if x < m || x.is_nan() { x } else { m })
}

/// JS `fit(name, points, back, upHint, aspect)`.
fn fit(name: &str, points: &[V3], back: V3, up_hint: V3, aspect: f64) -> CloseCam {
	let right = norm(cross(up_hint, back));
	let up = cross(back, right);
	let c0 = scale(points.iter().fold([0.0; 3], |s, p| add(s, *p)), 1.0 / points.len() as f64);
	let rel: Vec<V3> = points.iter().map(|p| sub(*p, c0)).collect();
	let xs: Vec<f64> = rel.iter().map(|q| dot(*q, right)).collect();
	let ys: Vec<f64> = rel.iter().map(|q| dot(*q, up)).collect();
	let zs: Vec<f64> = rel.iter().map(|q| dot(*q, back)).collect();
	let cx = (min_of(xs.iter().copied()) + max_of(xs.iter().copied())) / 2.0;
	let cy = (min_of(ys.iter().copied()) + max_of(ys.iter().copied())) / 2.0;
	let tan = math::tan(rad(FOV / 2.0));
	let d = max_of((0..rel.len()).map(|i| zs[i] + MARGIN * (((xs[i] - cx).abs() + PAD).max(MIN_HALF) / aspect).max(((ys[i] - cy).abs() + PAD).max(MIN_HALF)) / tan));
	let target = add(c0, add(scale(right, cx), scale(up, cy)));
	let eye = add(target, scale(back, d));
	let zmax = max_of(zs.iter().copied());
	let depth = zmax - min_of(zs.iter().copied());
	let radius = max_of(rel.iter().map(|q| math::hypot3(q[0], q[1], q[2])));
	let m = [[right[0], up[0], back[0]], [right[1], up[1], back[1]], [right[2], up[2], back[2]]];
	CloseCam {
		name: name.to_string(),
		eye,
		target,
		quaternion: crate::scene::character_playback::quat_from_mat(&m),
		fov_deg: FOV,
		near: 0.01f64.max(0.1f64.min((d - zmax) * 0.5)),
		far: 100f64.max(d + depth + radius * 4.0),
	}
}

fn look(yaw: f64, elevation: f64) -> V3 {
	[math::sin(rad(yaw)) * math::cos(rad(elevation)), math::sin(rad(elevation)), math::cos(rad(yaw)) * math::cos(rad(elevation))]
}

/// JS `closeupCameras(box, { aspect, figureHeight })`.
pub fn closeup_cameras(b: &Box3, aspect: f64, figure_height: f64) -> Vec<CloseCam> {
	let size = max_of((0..3).map(|i| b.max[i] - b.min[i]));
	let strip = (2.0 * FIGURE_HALF).min(0.2f64.max(size / 2.0));
	let top = figure_height.min(b.max[1].max(0.25));
	let seen = |view: &str| -> Vec<V3> {
		let [x, _, z] = figure_spot(b, view);
		let toward: [f64; 2] = if view == "side" { [0.0, -1.0] } else { [1.0, if view == "front" { 0.0 } else { -1.0 }] };
		let span = |c: f64, k: usize| -> (f64, f64) {
			if toward[k] != 0.0 {
				let (p, q) = (c + toward[k] * (FIGURE_HALF - strip), c + toward[k] * FIGURE_HALF);
				if p <= q {
					(p, q)
				} else {
					(q, p)
				}
			} else {
				(c - FIGURE_HALF, c + FIGURE_HALF)
			}
		};
		let (x0, x1) = span(x, 0);
		let (z0, z1) = span(z, 1);
		let mut out = corners(b);
		out.extend(corners(&Box3 { min: [x0, 0.0, z0], max: [x1, top, z1] }));
		out
	};
	let second = if b.max[0] - b.min[0] >= b.max[2] - b.min[2] { "front" } else { "side" };
	vec![
		fit("three-quarter", &seen("three-quarter"), look(35.0, 20.0), UP, aspect),
		fit(second, &seen(second), if second == "front" { look(0.0, 8.0) } else { look(90.0, 8.0) }, UP, aspect),
		fit("top", &corners(b), UP, [0.0, 0.0, -1.0], aspect),
	]
}

fn v3_value(v: V3) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

fn v3_of(v: Option<&Value>) -> V3 {
	let a = v.and_then(Value::as_arr).unwrap_or(&[]);
	let n = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
	[n(0), n(1), n(2)]
}

fn box_of(v: Option<&Value>) -> Box3 {
	Box3 { min: v3_of(v.and_then(|b| b.get("min"))), max: v3_of(v.and_then(|b| b.get("max"))) }
}

/// The ops `closeupTargets`, `figureSpot`, `closeupCameras` (camera/tr_camera.rs).
pub fn answer(op: &str, args: &[Value]) -> Option<Result<Value, String>> {
	let a = |i: usize| args.get(i);
	Some(match op {
		// (args, { objects, characters }, receipt)
		"closeupTargets" => {
			let s = a(1);
			let list = |k: &str| s.and_then(|s| s.get(k)).and_then(Value::as_arr).unwrap_or(&[]);
			closeup_targets(a(0).unwrap_or(&Value::Null), list("objects"), list("characters"), a(2).filter(|r| !r.is_null()))
		}
		"figureSpot" => Ok(v3_value(figure_spot(&box_of(a(0)), a(1).and_then(Value::as_str).unwrap_or("three-quarter")))),
		// (box, { aspect, figureHeight }): the glue gives figureHeight (figure.js standingHeight)
		"closeupCameras" => {
			let o = a(1);
			let aspect = o.and_then(|o| o.get("aspect")).and_then(Value::as_f64).unwrap_or(CLOSEUP_PANE.0 / CLOSEUP_PANE.1);
			let height = o.and_then(|o| o.get("figureHeight")).and_then(Value::as_f64).unwrap_or(f64::NAN);
			Ok(Value::Arr(
				closeup_cameras(&box_of(a(0)), aspect, height)
					.into_iter()
					.map(|c| {
						Value::obj(vec![
							("name", Value::Str(c.name)),
							("eye", v3_value(c.eye)),
							("target", v3_value(c.target)),
							("quaternion", Value::Arr(c.quaternion.iter().map(|x| Value::Num(*x)).collect())),
							("fovDeg", Value::Num(c.fov_deg)),
							("near", Value::Num(c.near)),
							("far", Value::Num(c.far)),
						])
					})
					.collect(),
			))
		}
		_ => return None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	#[test]
	fn targets_take_descendants_and_refuse() {
		let s = json::parse(r#"{"objects":[{"id":"g"},{"id":"a","parent":"g"},{"id":"b","parent":"a"}],"characters":[{"id":"c"}]}"#).unwrap();
		let out = answer("closeupTargets", &[json::parse(r#"{"targets":["g"]}"#).unwrap(), s.clone()]).unwrap().unwrap();
		assert_eq!(out.to_json(), r#"{"targets":["g"],"ids":["g","a","b"]}"#);
		let e = answer("closeupTargets", &[json::parse(r#"{"targets":["c"]}"#).unwrap(), s.clone()]).unwrap().unwrap_err();
		assert!(e.starts_with("$INVALID_ARGUMENT visual \"closeup\" frames objects; c is a character"));
		let e = answer("closeupTargets", &[json::parse(r#"{"targets":["x"]}"#).unwrap(), s.clone()]).unwrap().unwrap_err();
		assert!(e.starts_with("$STALE_TARGET"));
		let r = answer("closeupTargets", &[json::parse("{}").unwrap(), s, json::parse(r#"{"affectedIds":["zz","a"]}"#).unwrap()]).unwrap().unwrap();
		assert_eq!(r.to_json(), r#"{"targets":["a"],"ids":["a","b"]}"#);
	}

	#[test]
	fn spot_and_cameras() {
		let b = Box3 { min: [-0.5, 0.0, -0.25], max: [0.5, 1.0, 0.25] };
		assert_eq!(figure_spot(&b, "front"), [-0.9, 0.0, 0.0]);
		assert_eq!(figure_spot(&b, "side"), [0.0, 0.0, 0.65]);
		let cams = closeup_cameras(&b, 420.0 / 480.0, 1.7385);
		let names: Vec<&str> = cams.iter().map(|c| c.name.as_str()).collect();
		assert_eq!(names, ["three-quarter", "front", "top"]);
		// the top camera looks straight down from above the box's middle
		let top = &cams[2];
		assert!((top.eye[0]).abs() < 1e-12 && top.eye[1] > 1.0 && (top.eye[2]).abs() < 1e-12);
		let q = top.quaternion;
		assert!((math::hypot_of(&q) - 1.0).abs() < 1e-12);
	}
}
