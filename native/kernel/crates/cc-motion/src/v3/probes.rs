//! Port of `src/motion3/probes.js` (91 lines). C5. Probes: measurements the agent asks for on this compile
//! (motion.compile { probes }), whether or not it installs. At most 16 probes; each is checked first (schema/fields.js
//! PROBE_FIELDS, refs.rs check_ref with the full grammar) and every problem is refused at once as MOTION_SPEC_INVALID,
//! one per line. Bone names may be loose; they are turned into the rig's names before measuring. Answers per name (a
//! probe without a name is "probes[i]"):
//!   distance [a, b]  { min, minAt, max, maxAt, mean, first, last }   (metres to 6 decimals; every `every` frames)
//!   position ref     { at: [{ f, p: [x,y,z] }] }                      (metres to 4 decimals; at most 16 rows)
//! frames: [f0, f1] absolute and inclusive, or one frame (default the whole take); a window partly past the take is cut
//! to it. Both fixes leave a note (lenient.js; output.adjusted).
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{entries, get, has, integer, nums, obj, text};
use super::refs::{check_ref, ref_distance, ref_point};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const MAX_PROBES: usize = 16;
const MAX_ROWS: f64 = 16.0;
const MAX_ERRORS: usize = 12;
const SHAPE: &str = "{ name, distance: [refA, refB] | position: ref, frames: [f0, f1], every }";
fn r6(v: f64) -> f64 {
	crate::math::round(v * 1e6) / 1e6
}
fn r4(v: f64) -> f64 {
	crate::math::round(v * 1e4) / 1e4
}

/// joint:/bone: refs with the rig's own bone name ("joint:hips" -> "joint:Hips").
fn exact_ref<L: Lanes>(l: &L, sk: &Skeleton, r: &str) -> String {
	for kind in ["joint", "bone"] {
		if let Some(name) = r.strip_prefix(kind).and_then(|x| x.strip_prefix(':')) {
			if !name.is_empty() {
				return format!("{kind}:{}", l.resolve_bone(sk, name).0.unwrap_or_else(|| name.to_string()));
			}
		}
	}
	r.to_string()
}

/// A checked probe.
struct Probe {
	name: String,
	distance: bool,
	refs: Vec<String>,
	range: [f64; 2],
	every: f64,
}

/// `checkProbes`: the checked probes; Err (MOTION_SPEC_INVALID) listing every problem.
fn check_probes<L: Lanes>(l: &L, out: &L::Out, probes: &Value, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>) -> Result<Vec<Probe>, String> {
	let mut errors: Vec<String> = Vec::new();
	let last = out.frame_count() as f64 - 1.0;
	let mut list = Vec::new();
	let mut names: Vec<(String, String)> = Vec::new();
	let fields = l.probe_fields();
	let kinds = l.ref_kinds();
	{
		let mut err = |m: String| {
			if errors.len() < MAX_ERRORS {
				errors.push(m);
			}
		};
		match probes {
			Value::Arr(ps) if ps.len() > MAX_PROBES => err(format!("probes has {} entries; at most {MAX_PROBES} per compile", ps.len())),
			Value::Arr(ps) => {
				for (i, p) in ps.iter().enumerate() {
					let at = format!("probes[{i}]");
					if !matches!(p, Value::Obj(_)) {
						err(format!("{at} must be {SHAPE}"));
						continue;
					}
					for (k, _) in entries(p) {
						if !fields.contains(k) {
							err(format!("{at} has unknown field \"{k}\"{}; a probe is {SHAPE}", l.did_you_mean(k, &fields)));
						}
					}
					let name = match p.get("name") {
						None | Some(Value::Null) => Value::Str(at.clone()),
						Some(n) => n.clone(),
					};
					match &name {
						Value::Str(n) if !n.is_empty() => {
							if let Some((_, by)) = names.iter().find(|(k, _)| k == n) {
								err(format!("{at}.name \"{n}\" is already used by {by}; probe names must differ"));
							} else {
								names.push((n.clone(), at.clone()));
							}
						}
						_ => err(format!("{at}.name must be a non-empty string, got {}", l.fmt(p.get("name")))),
					}
					if has(p, "distance") == has(p, "position") {
						err(format!("{at} needs exactly one of distance: [refA, refB] or position: ref"));
						continue;
					}
					let distance = has(p, "distance");
					let refs: Vec<String> = if distance {
						match get(p, "distance") {
							Value::Arr(a) if a.len() == 2 && a.iter().all(|r| matches!(r, Value::Str(_))) => a.iter().map(text).collect(),
							_ => {
								err(format!("{at}.distance must be [refA, refB], two point refs, got {}", l.fmt(p.get("distance"))));
								continue;
							}
						}
					} else {
						match get(p, "position") {
							Value::Str(r) => vec![r.clone()],
							_ => {
								err(format!("{at}.position must be a point ref, got {}", l.fmt(p.get("position"))));
								continue;
							}
						}
					};
					let good = refs.iter().enumerate().map(|(j, r)| check_ref(l, spec, &mut err, Some(sk), scene, &if distance { format!("{at}.distance[{j}]") } else { format!("{at}.position") }, r, &kinds)).fold(true, |a, b| a && b);
					// rangeOf
					let range = match p.get("frames") {
						None => Some([0.0, last]),
						Some(f) => l.clamp_probe(f, last, &at, notes),
					};
					if range.is_none() {
						err(format!("{at}.frames must be [f0, f1], integer frames within 0..{} with f0 <= f1, got {}", crate::math::num_str(last), l.fmt(p.get("frames"))));
					}
					if has(p, "every") && !integer(get(p, "every")).is_some_and(|e| e >= 1.0) {
						err(format!("{at}.every must be a positive integer, got {}", l.fmt(p.get("every"))));
						continue;
					}
					let (true, Some(range)) = (good, range) else { continue };
					let span = range[1] - range[0] + 1.0;
					let asked = match get(p, "every") {
						Value::Null => {
							if distance {
								1.0
							} else {
								crate::math::ceil(span / MAX_ROWS)
							}
						}
						e => e.as_f64().unwrap_or(f64::NAN),
					};
					let every = if distance { asked } else { l.fit_every(asked, span, MAX_ROWS, &at, notes) };
					if let Value::Str(n) = name {
						list.push(Probe { name: n, distance, refs: refs.iter().map(|r| exact_ref(l, sk, r)).collect(), range, every });
					}
				}
			}
			_ => err(format!("probes must be an array of {SHAPE}")),
		}
	}
	if !errors.is_empty() {
		let more = if errors.len() >= MAX_ERRORS { "\n(more problems not listed)" } else { "" };
		return Err(format!("MOTION_SPEC_INVALID: {}{more}", errors.join("\n")));
	}
	Ok(list)
}

fn frame_list(range: [f64; 2], every: f64) -> Vec<f64> {
	let mut out = Vec::new();
	let mut f = range[0];
	while f <= range[1] {
		out.push(f);
		f += every;
	}
	out
}

fn distance_of<L: Lanes>(l: &L, out: &L::Out, p: &Probe) -> Value {
	let vals: Vec<(f64, f64)> = frame_list(p.range, p.every).into_iter().filter_map(|f| ref_distance(l, out, f as i64, &p.refs[0], &p.refs[1]).filter(|v| v.is_finite()).map(|v| (f, v))).collect();
	if vals.is_empty() {
		return obj(["min", "minAt", "max", "maxAt", "mean", "first", "last"].iter().map(|k| (*k, Value::Null)).collect());
	}
	let (mut lo, mut hi, mut sum) = (vals[0], vals[0], 0.0);
	for fv in &vals {
		if fv.1 < lo.1 {
			lo = *fv;
		}
		if fv.1 > hi.1 {
			hi = *fv;
		}
		sum += fv.1;
	}
	let n = Value::Num;
	obj(vec![("min", n(r6(lo.1))), ("minAt", n(lo.0)), ("max", n(r6(hi.1))), ("maxAt", n(hi.0)), ("mean", n(r6(sum / vals.len() as f64))), ("first", n(r6(vals[0].1))), ("last", n(r6(vals[vals.len() - 1].1)))])
}

fn position_of<L: Lanes>(l: &L, out: &L::Out, p: &Probe) -> Value {
	let rows = frame_list(p.range, p.every)
		.into_iter()
		.map(|f| {
			let q = ref_point(l, out, f as i64, &p.refs[0]);
			obj(vec![("f", Value::Num(f)), ("p", q.map(|q| nums(&q.map(r4))).unwrap_or(Value::Null))])
		})
		.collect();
	obj(vec![("at", Value::Arr(rows))])
}

/// `runProbes(out, probes, { spec, sk, scene, notes })` -> { [name]: result }. spec = the expanded spec; notes gets
/// the windows cut and every grown.
pub fn run_probes<L: Lanes>(l: &L, out: &L::Out, probes: &Value, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>) -> Result<Value, String> {
	let list = check_probes(l, out, probes, spec, sk, scene, notes)?;
	let mut fields: Vec<(String, Value)> = Vec::new();
	for p in list {
		let v = if p.distance { distance_of(l, out, &p) } else { position_of(l, out, &p) };
		match fields.iter_mut().find(|(k, _)| *k == p.name) {
			Some(slot) => slot.1 = v,
			None => fields.push((p.name, v)),
		}
	}
	Ok(Value::Obj(fields))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn frame_lists_step() {
		assert_eq!(frame_list([2.0, 10.0], 4.0), vec![2.0, 6.0, 10.0]);
		assert_eq!(frame_list([5.0, 5.0], 1.0), vec![5.0]);
	}
}
