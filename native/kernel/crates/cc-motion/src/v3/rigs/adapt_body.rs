//! Port of `native/kernel/crates/cc-motion/rigs/adapt-body.js`. The collision body of an adapted rig (index.rs register_rig): the X Bot's
//! fitted body (x-bot-tpose-body.json, body.js) refitted to the rig's bones. Each bone's signed distance grid is
//! resampled through a linear map in that bone's bind frame (the adapted rig's bone frames are the X Bot's turned onto
//! its bones, adapt_pose.rs): along the bone by the bone's length ratio, across it by the girth ratio (the stature's), and
//! for the trunk sideways by the hip width (Hips, Spine) or the shoulder width (Spine1, Spine2) ratio; the head scales
//! whole with the head. Distances scale by the smaller of the across ratios; the limb skin radii by the girth. Without a
//! mesh the girth is an estimate: a slender or heavy character reads the X Bot's build at its own height.
use crate::v3::val::{fields, nums, vec3};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{apply, dist, dot, len, norm, scale, sub, t as tr, M3, V};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const MAX: f64 = 127.0;

/// A bone's signed distance grid: its corner `min`, its cell counts and its distances (body.js decode's Int8Array).
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
	pub min: V,
	pub dims: [usize; 3],
	pub data: Vec<i8>,
}

/// body.js's fit: { model, step, unit, grids, radii }.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyFit {
	pub model: String,
	pub step: f64,
	pub unit: Value,
	pub grids: Vec<(String, Grid)>,
	/// bone -> its skin profile [[t, r], ...]
	pub radii: Vec<(String, Vec<[f64; 2]>)>,
}

/// /^(Spine\d?|Neck|Head)$/
fn trunk(n: &str) -> bool {
	matches!(n, "Neck" | "Head" | "Spine") || n.strip_prefix("Spine").is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit())
}

/// body.js's bone axis: the trunk child, a hand's middle knuckle, else the first child.
fn axis_of(sk: &Skeleton, b: usize) -> Option<usize> {
	sk.children[b].iter().copied().find(|j| trunk(&sk.names[*j])).or_else(|| if sk.names[b].ends_with("Hand") { sk.idx(&format!("{}Middle1", sk.names[b])) } else { sk.children[b].first().copied() })
}

fn inverse(mm: &M3) -> M3 {
	let [[a, b, c], [d, e, f], [g, h, i]] = *mm;
	let (aa, bb, cc) = (e * i - f * h, f * g - d * i, d * h - e * g);
	let det = a * aa + b * bb + c * cc;
	[[aa / det, (c * h - b * i) / det, (b * f - c * e) / det], [bb / det, (a * i - c * g) / det, (c * d - a * f) / det], [cc / det, (b * g - a * h) / det, (a * e - b * d) / det]]
}

/// g x I + (a - g) u u' + (w - g) l l' (u the unit bone axis, l the unit sideways axis across it, or None).
fn stretch(u: V, a: f64, g: f64, l: Option<V>, w: f64) -> M3 {
	let mut out = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			out[i][j] = (if i == j { g } else { 0.0 }) + (a - g) * u[i] * u[j] + l.map(|l| (w - g) * l[i] * l[j]).unwrap_or(0.0);
		}
	}
	out
}

/// body.js `decode(text)`: a grid's base64 bytes as signed bytes (a grid already decoded passes as it is).
pub fn decode(data: &Value) -> Vec<i8> {
	match data {
		Value::Str(text) => cc_pose::trace::b64(text).into_iter().map(|b| b as i8).collect(),
		Value::Arr(_) => nums(Some(data)).into_iter().map(|x| x as i8).collect(),
		_ => Vec::new(),
	}
}

/// Grid g (min, dims, data at `step`) resampled through mm, its distances times k.
fn resample(g: &Grid, step: f64, mm: &M3, k: f64) -> Grid {
	let [nx, ny, nz] = g.dims;
	let mi = inverse(mm);
	let mut lo = [f64::INFINITY; 3];
	let mut hi = [f64::NEG_INFINITY; 3];
	for c in 0..8 {
		let p = apply(mm, [0, 1, 2].map(|i| g.min[i] + ((c >> i) & 1) as f64 * (g.dims[i] as f64 - 1.0) * step));
		for i in 0..3 {
			lo[i] = lo[i].min(p[i]);
			hi[i] = hi[i].max(p[i]);
		}
	}
	let dims = [0, 1, 2].map(|i| (cc_doc::math::ceil((hi[i] - lo[i]) / step - 1e-6) + 1.0) as usize);
	let [mx, my, mz] = dims;
	let mut data = vec![0i8; mx * my * mz];
	let src = &g.data;
	let at = |x: usize, y: usize, z: usize| src.get((x * ny + y) * nz + z).copied().unwrap_or(0) as f64;
	let cell = |f: f64, n: usize| {
		let c = (n as f64 - 1.0).min(0f64.max(f));
		let i = (n as f64 - 2.0).min(cc_doc::math::floor(c));
		(i as usize, c - i)
	};
	for x in 0..mx {
		for y in 0..my {
			for z in 0..mz {
				let q = apply(&mi, [lo[0] + x as f64 * step, lo[1] + y as f64 * step, lo[2] + z as f64 * step]);
				let (i, u) = cell((q[0] - g.min[0]) / step, nx);
				let (j, v) = cell((q[1] - g.min[1]) / step, ny);
				let (m, w) = cell((q[2] - g.min[2]) / step, nz);
				let c00 = at(i, j, m) * (1.0 - u) + at(i + 1, j, m) * u;
				let c01 = at(i, j, m + 1) * (1.0 - u) + at(i + 1, j, m + 1) * u;
				let c10 = at(i, j + 1, m) * (1.0 - u) + at(i + 1, j + 1, m) * u;
				let c11 = at(i, j + 1, m + 1) * (1.0 - u) + at(i + 1, j + 1, m + 1) * u;
				let d = ((c00 * (1.0 - v) + c10 * v) * (1.0 - w) + (c01 * (1.0 - v) + c11 * v) * w) * k;
				// an Int8Array stores NaN as 0
				let r = cc_doc::math::round(d);
				data[(x * my + y) * mz + z] = if r.is_nan() { 0 } else { MAX.min(r).max(-MAX) as i8 };
			}
		}
	}
	Grid { min: lo, dims, data }
}

/// A fit file (x-bot-tpose-body.json's shape) read into a BodyFit, its grids decoded.
pub fn fit_of(file: &Value) -> BodyFit {
	BodyFit {
		model: file.get("model").and_then(Value::as_str).unwrap_or_default().to_string(),
		step: file.get("step").and_then(Value::as_f64).unwrap_or(f64::NAN),
		unit: file.get("unit").cloned().unwrap_or(Value::Null),
		grids: fields(file.get("grids"))
			.iter()
			.map(|(name, g)| {
				let d = nums(g.get("dims"));
				(name.clone(), Grid { min: vec3(g.get("min")).unwrap_or([f64::NAN; 3]), dims: [0, 1, 2].map(|i| d.get(i).copied().unwrap_or(0.0) as usize), data: g.get("data").map(decode).unwrap_or_default() })
			})
			.collect(),
		radii: fields(file.get("radii"))
			.iter()
			.map(|(name, prof)| (name.clone(), prof.as_arr().unwrap_or(&[]).iter().map(|tr| { let v = nums(Some(tr)); [v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN)] }).collect()))
			.collect(),
	}
}

/// `refitBody(sk, ref, fit)`: the fit of skeleton sk, made from the X Bot's skeleton `rf` and its fit (see the head of
/// this file).
pub fn refit_body(sk: &Skeleton, rf: &Skeleton, fit: &BodyFit) -> BodyFit {
	let p = |s: &Skeleton, n: &str| s.idx(n).map(|i| s.rest_world_pos[i]).unwrap_or([f64::NAN; 3]);
	let ratio = |a: &str, b: &str| dist(p(sk, a), p(sk, b)) / dist(p(rf, a), p(rf, b));
	let girth = p(sk, "HeadTop_End")[1] / p(rf, "HeadTop_End")[1];
	let hips = ratio("LeftUpLeg", "RightUpLeg");
	let chest = ratio("LeftArm", "RightArm");
	let mut grids = Vec::new();
	for (name, g) in &fit.grids {
		let Some(b) = rf.idx(name) else { continue };
		let Some(c) = axis_of(rf, b) else { continue };
		let cn = &rf.names[c];
		let rt = tr(&rf.rest_world_rot[b]);
		let u = norm(apply(&rt, sub(rf.rest_world_pos[c], rf.rest_world_pos[b])));
		let a = ratio(name, cn);
		let side = apply(&rt, [1.0, 0.0, 0.0]);
		let across = sub(side, scale(u, dot(side, u)));
		let w = if name == "Hips" || name == "Spine" {
			hips
		} else if name == "Spine1" || name == "Spine2" {
			chest
		} else {
			girth
		};
		let l = if (trunk(name) || name == "Hips") && len(across) > 1e-6 { Some(norm(across)) } else { None };
		let head = name == "Head";
		let mm = if head { stretch(u, a, a, None, a) } else { stretch(u, a, girth, l, w) };
		let k = if head { a } else { girth.min(if l.is_some() { w } else { girth }) };
		grids.push((name.clone(), resample(g, fit.step, &mm, k)));
	}
	let radii = fit.radii.iter().map(|(name, prof)| (name.clone(), prof.iter().map(|[t, r]| [*t, r * girth]).collect())).collect();
	BodyFit { model: sk.model.clone(), step: fit.step, unit: fit.unit.clone(), grids, radii }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stretch_and_inverse() {
		let m = stretch([0.0, 1.0, 0.0], 2.0, 1.0, Some([1.0, 0.0, 0.0]), 3.0);
		assert_eq!(m, [[3.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]]);
		let i = inverse(&m);
		assert_eq!(i, [[1.0 / 3.0, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 1.0]]);
		assert!(trunk("Spine2") && trunk("Neck") && !trunk("Spine12") && !trunk("Hips"));
	}

	#[test]
	fn an_identity_resample_keeps_the_grid() {
		let g = Grid { min: [0.0; 3], dims: [2, 2, 2], data: vec![1, 2, 3, 4, 5, 6, 7, 8] };
		let out = resample(&g, 0.5, &stretch([0.0, 1.0, 0.0], 1.0, 1.0, None, 1.0), 1.0);
		assert_eq!(out, g);
		assert_eq!(resample(&g, 0.5, &stretch([0.0, 1.0, 0.0], 1.0, 1.0, None, 1.0), 100.0).data, vec![100, 127, 127, 127, 127, 127, 127, 127]);
	}
}
