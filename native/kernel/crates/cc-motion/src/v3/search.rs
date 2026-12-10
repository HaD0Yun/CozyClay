//! Port of `src/motion3/search.js` (140 lines). Open parameters: any number in a spec may be written as
//! { range: [lo, hi] } (or { search: [lo, hi] }, + int: true). motion.compile then searches the values
//! deterministically: the midpoint first, a grid (one parameter) or a Halton set (several), then a shrinking pattern
//! search around the best, at most spec.search.budget (default 32, max 64) compiles, stopping at the first value with
//! QA 0. Each trial compiles only the frames the parameters can change.
use super::edit_lanes::{Ctx, Lanes};
use super::edit_vals::{entries, get, obj};
use cc_doc::json::Value;
use std::collections::HashMap;

const INT_FIELDS: [&str; 9] = ["f", "f0", "steps", "period", "swing", "until", "reach", "hold", "release"];

/// A path step: an object key or an array index.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
	Key(String),
	Index(usize),
}

/// An open parameter: { path, lo, hi, int }.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
	pub path: Vec<Step>,
	pub lo: f64,
	pub hi: f64,
	pub int: bool,
}

fn is_open(v: &Value) -> bool {
	matches!(v, Value::Obj(_)) && (!get(v, "range").is_null() || !get(v, "search").is_null()) && entries(v).iter().all(|(k, _)| ["range", "search", "int"].contains(&k.as_str()))
}

/// `pathText(path)`: keys joined with ".", indexes as [i].
pub fn path_text(path: &[Step]) -> String {
	path.iter().fold(String::new(), |s, p| match p {
		Step::Index(i) => format!("{s}[{i}]"),
		Step::Key(k) if !s.is_empty() => format!("{s}.{k}"),
		Step::Key(k) => k.clone(),
	})
}

/// `findParams(spec)`: every { range } in the spec. Err: the refusal of a range that is not [lo, hi] with lo < hi.
pub fn find_params(spec: &Value) -> Result<Vec<Param>, String> {
	fn walk(v: &Value, path: Vec<Step>, out: &mut Vec<Param>) -> Result<(), String> {
		if is_open(v) {
			let r = match get(v, "range") {
				Value::Null => get(v, "search"),
				r => r,
			};
			let ok = match r {
				Value::Arr(a) if a.len() == 2 => {
					let (x, y) = (super::edit_vals::finite(&a[0]), super::edit_vals::finite(&a[1]));
					matches!((x, y), (Some(x), Some(y)) if x < y)
				}
				_ => false,
			};
			if !ok {
				return Err(format!("MOTION_SPEC_INVALID: {} range must be [lo, hi] with lo < hi, got {}", path_text(&path), r.to_json()));
			}
			let a = r.as_arr().unwrap();
			let last = match path.last() {
				Some(Step::Key(k)) => INT_FIELDS.contains(&k.as_str()),
				_ => false,
			};
			let int = match get(v, "int") {
				Value::Null => last,
				i => super::edit_vals::truthy(i),
			};
			out.push(Param { path, lo: a[0].as_f64().unwrap(), hi: a[1].as_f64().unwrap(), int });
			return Ok(());
		}
		match v {
			Value::Arr(a) => {
				for (i, x) in a.iter().enumerate() {
					let mut p = path.clone();
					p.push(Step::Index(i));
					walk(x, p, out)?;
				}
			}
			Value::Obj(f) => {
				for (k, x) in f {
					let mut p = path.clone();
					p.push(Step::Key(k.clone()));
					walk(x, p, out)?;
				}
			}
			_ => {}
		}
		Ok(())
	}
	let mut out = Vec::new();
	for (k, v) in entries(spec) {
		if !["schema", "fps", "frames", "search"].contains(&k.as_str()) {
			walk(v, vec![Step::Key(k.clone())], &mut out)?;
		}
	}
	Ok(out)
}

fn snap(p: &Param, x: f64) -> f64 {
	let v = crate::math::min(p.hi, crate::math::max(p.lo, x));
	if p.int {
		crate::math::round(v)
	} else {
		crate::math::round(v * 1e4) / 1e4
	}
}

/// The spec with each parameter's value written in.
pub fn resolve_params(spec: &Value, params: &[Param], values: &[f64]) -> Value {
	let mut s = spec.clone();
	for (i, p) in params.iter().enumerate() {
		let mut o = &mut s;
		for step in &p.path[..p.path.len() - 1] {
			o = match step {
				Step::Key(k) => o.get_mut(k).unwrap(),
				Step::Index(j) => &mut o.as_arr_mut().unwrap()[*j],
			};
		}
		match p.path.last().unwrap() {
			Step::Key(k) => o.set(k, Value::Num(values[i])),
			Step::Index(j) => o.as_arr_mut().unwrap()[*j] = Value::Num(values[i]),
		}
	}
	s
}

/// QA groups -> one number: the sum of their severities (qa/severity.js weightOf, unrounded).
fn cost_of<L: Lanes>(l: &L, qa: &Value) -> f64 {
	super::edit_vals::arr(get(qa, "groups")).iter().map(|g| l.weight_of(g)).sum()
}

/// Frames a parameter can change (baked channels differ between its ends), or None for all.
fn dirty_window<L: Lanes>(l: &L, spec: &Value, params: &[Param], mid: &[f64], prepare: &mut dyn FnMut(&Value) -> Result<Value, String>, ctx: &Ctx) -> Result<Option<[f64; 2]>, String> {
	let base = prepare(&resolve_params(spec, params, mid))?;
	let parts = |s: &Value| {
		let mut x = s.clone();
		x.remove("keys");
		x.remove("generators");
		x.to_json()
	};
	let bake = |s: &Value| -> Result<Value, String> {
		let frames = get(s, "frames").as_f64().unwrap_or(f64::NAN);
		let keys = l.expand_generators(s, ctx.sk)?;
		Ok(l.bake_channels(&keys, frames, &l.flow_options(get(s, "flow"))))
	};
	let b0 = bake(&base)?;
	let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
	let frames = get(spec, "frames").as_f64().unwrap_or(0.0);
	for (i, p) in params.iter().enumerate() {
		for end in [p.lo, p.hi] {
			let values: Vec<f64> = mid.iter().enumerate().map(|(j, v)| if j == i { snap(p, end) } else { *v }).collect();
			let s = prepare(&resolve_params(spec, params, &values))?;
			if parts(&s) != parts(&base) {
				return Ok(None);
			}
			let b1 = bake(&s)?;
			let mut chs: Vec<&String> = entries(&b0).iter().map(|(k, _)| k).collect();
			for (k, _) in entries(&b1) {
				if !chs.contains(&k) {
					chs.push(k);
				}
			}
			for ch in chs {
				let (x, y) = (get(&b0, ch), get(&b1, ch));
				let mut f = 0.0;
				while f < frames {
					let at = |v: &Value| super::edit_vals::at(v, f as usize).to_json();
					if at(x) != at(y) {
						a = crate::math::min(a, f);
						b = crate::math::max(b, f);
					}
					f += 1.0;
				}
			}
		}
	}
	Ok(if a > b { None } else { Some([crate::math::max(0.0, a - 8.0), crate::math::min(frames - 1.0, b + 8.0)]) })
}

/// The window widened to hold, 8 frames past each end, every air run of MIN_FLIGHT frames or more it reaches (the
/// runs the flight fixes act on), read on the middle spec's first solve.
fn hold_flights<L: Lanes>(l: &L, window: Option<[f64; 2]>, exp: &Value, ctx: &mut Ctx) -> Result<Option<[f64; 2]>, String> {
	let Some([mut a, mut b]) = window else { return Ok(None) };
	let full = super::edit_vals::spread(&obj(vec![("fps", Value::Num(24.0))]), exp);
	let out = l.compile_motion(&full, ctx, &obj(vec![("fixes", Value::Bool(false))]))?;
	let supports = get(get(exp, "checks"), "supports");
	let runs: Vec<[f64; 2]> = l.air_runs(&out, supports).into_iter().filter(|[p, q]| q - p + 1.0 >= l.min_flight()).collect();
	let frames = get(exp, "frames").as_f64().unwrap_or(f64::NAN);
	let mut grew = true;
	while grew {
		grew = false;
		for [p, q] in &runs {
			let na = crate::math::max(0.0, crate::math::min(a, p - 8.0));
			let nb = crate::math::min(frames - 1.0, crate::math::max(b, q + 8.0));
			if *p <= b && *q >= a && (na != a || nb != b) {
				a = na;
				b = nb;
				grew = true;
			}
		}
	}
	Ok(Some([a, b]))
}

const PRIMES: [u64; 10] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29];
/// Halton point i (1-based) in [0, 1]^k.
fn halton(i: u64, k: usize) -> Vec<f64> {
	(0..k)
		.map(|d| {
			let (mut f, mut r, mut n) = (1.0, 0.0, i);
			let p = PRIMES[d % PRIMES.len()];
			while n > 0 {
				f /= p as f64;
				r += f * (n % p) as f64;
				n /= p;
			}
			r
		})
		.collect()
}

/// `searchParams(spec, params, { sk, scene }, prepare)`: prepare(spec) -> expanded + validated plain spec
/// (pipeline.rs). -> (the spec with the chosen values, { values: { path: value }, evals, cost, window, ms }).
pub fn search_params<L: Lanes>(l: &L, spec: &Value, params: &[Param], ctx: &mut Ctx, prepare: &mut dyn FnMut(&Value) -> Result<Value, String>) -> Result<(Value, Value), String> {
	let t0 = l.now_ms();
	let budget_asked = get(get(spec, "search"), "budget").as_f64().unwrap_or(32.0);
	let budget = crate::math::max(1.0, crate::math::min(64.0, crate::math::round(budget_asked))) as usize;
	let mid: Vec<f64> = params.iter().map(|p| snap(p, (p.lo + p.hi) / 2.0)).collect();
	let dirty = dirty_window(l, spec, params, &mid, prepare, ctx)?;
	let mid_exp = prepare(&resolve_params(spec, params, &mid))?;
	let window = hold_flights(l, dirty, &mid_exp, ctx)?;
	let window_v = window.map(|w| super::edit_vals::nums(&w)).unwrap_or(Value::Null);
	let mut cache: HashMap<String, f64> = HashMap::new();
	let mut evals = 0usize;
	let mut best: Option<(Vec<f64>, f64)> = None;
	let key_of = |values: &[f64]| values.iter().map(|v| crate::math::num_str(*v)).collect::<Vec<_>>().join(",");
	let evaluate = |values: Vec<f64>, cache: &mut HashMap<String, f64>, evals: &mut usize, best: &mut Option<(Vec<f64>, f64)>, ctx: &mut Ctx, prepare: &mut dyn FnMut(&Value) -> Result<Value, String>| -> Result<f64, String> {
		let key = key_of(&values);
		if let Some(c) = cache.get(&key) {
			return Ok(*c);
		}
		if *evals >= budget {
			return Ok(f64::INFINITY);
		}
		*evals += 1;
		let trial = (|| -> Result<f64, String> {
			let exp = prepare(&resolve_params(spec, params, &values))?;
			let full = super::edit_vals::spread(&obj(vec![("fps", Value::Num(24.0))]), &exp);
			let out = l.compile_motion(&full, ctx, &obj(vec![("window", window_v.clone())]))?;
			Ok(cost_of(l, &l.run_motion_qa(ctx.sk, &out, &exp, &obj(vec![("explain", Value::Bool(false))]))?))
		})();
		let cost = match trial {
			Ok(c) => c,
			Err(e) if e.contains("MOTION_SPEC_INVALID") => 1e9,
			Err(e) => return Err(e),
		};
		cache.insert(key, cost);
		if best.as_ref().is_none_or(|b| cost < b.1) {
			*best = Some((values, cost));
		}
		Ok(cost)
	};
	let done = |best: &Option<(Vec<f64>, f64)>, evals: usize| best.as_ref().is_some_and(|b| b.1 == 0.0) || evals >= budget;
	let at = |u: &[f64]| params.iter().enumerate().map(|(d, p)| snap(p, p.lo + (p.hi - p.lo) * u[d])).collect::<Vec<f64>>();
	evaluate(mid.clone(), &mut cache, &mut evals, &mut best, ctx, prepare)?;
	// coarse pass: a 9-point grid from the middle outward (one parameter) or Halton points
	let coarse: Vec<Vec<f64>> = if params.len() == 1 {
		[4.0, 3.0, 5.0, 2.0, 6.0, 1.0, 7.0, 0.0, 8.0].iter().map(|i| vec![i / 8.0]).collect()
	} else {
		(0..(budget >> 1).min(8 * params.len())).map(|i| halton(i as u64 + 1, params.len())).collect()
	};
	for u in coarse {
		if done(&best, evals) {
			break;
		}
		evaluate(at(&u), &mut cache, &mut evals, &mut best, ctx, prepare)?;
	}
	// pattern search around the best, halving the step
	let mut step: Vec<f64> = params.iter().map(|p| (p.hi - p.lo) / 8.0).collect();
	while !done(&best, evals) && step.iter().enumerate().any(|(d, s)| *s > if params[d].int { 0.5 } else { (params[d].hi - params[d].lo) * 1e-3 }) {
		let mut moved = false;
		let mut d = 0;
		while d < params.len() && !done(&best, evals) {
			for sg in [-1.0, 1.0] {
				let mut v = best.as_ref().unwrap().0.clone();
				v[d] = snap(&params[d], v[d] + sg * step[d]);
				let before = best.as_ref().unwrap().1;
				evaluate(v, &mut cache, &mut evals, &mut best, ctx, prepare)?;
				if best.as_ref().unwrap().1 < before {
					moved = true;
				}
			}
			d += 1;
		}
		if !moved {
			step = step.iter().map(|s| s / 2.0).collect();
		}
	}
	let (values, cost) = best.unwrap();
	let report = obj(vec![
		("values", Value::Obj(params.iter().enumerate().map(|(i, p)| (path_text(&p.path), Value::Num(values[i]))).collect())),
		("evals", Value::Num(evals as f64)),
		("cost", Value::Num(crate::math::round(cost * 100.0) / 100.0)),
		("window", window_v),
		("ms", Value::Num(crate::math::round(l.now_ms() - t0))),
	]);
	Ok((resolve_params(spec, params, &values), report))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn open_numbers_are_found() {
		let spec = parse(r#"{"frames":{"range":[1,2]},"keys":[{"f":{"range":[10,20]},"set":{"root":[0,{"search":[0.5,1],"int":false},0]}}],"use":[{"args":{"steps":{"range":[4,8]}}}]}"#).unwrap();
		let p = find_params(&spec).unwrap();
		assert_eq!(p.len(), 3);
		assert_eq!(path_text(&p[0].path), "keys[0].f");
		assert!(p[0].int);
		assert_eq!(path_text(&p[1].path), "keys[0].set.root[1]");
		assert!(!p[1].int);
		assert_eq!(path_text(&p[2].path), "use[0].args.steps");
		let resolved = resolve_params(&spec, &p, &[12.0, 0.75, 6.0]);
		assert_eq!(get(super::super::edit_vals::at(get(&resolved, "keys"), 0), "f"), &Value::Num(12.0));
		let bad = parse(r#"{"keys":[{"f":{"range":[3,3]}}]}"#).unwrap();
		assert_eq!(find_params(&bad).unwrap_err(), "MOTION_SPEC_INVALID: keys[0].f range must be [lo, hi] with lo < hi, got [3,3]");
	}

	#[test]
	fn halton_points() {
		assert_eq!(halton(1, 2), vec![0.5, 1.0 / 3.0]);
		assert_eq!(halton(2, 2), vec![0.25, 2.0 / 3.0]);
		assert_eq!(halton(3, 1), vec![0.75]);
		assert_eq!(snap(&Param { path: vec![], lo: 0.0, hi: 1.0, int: false }, 0.123456), 0.1235);
	}
}
