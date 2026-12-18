//! Port of `src/motion3/thin.js` (82 lines). Key thinning: an installing compile removes authored keys of the free
//! spans one frame at a time, recompiling each time, and keeps a removal only when the QA groups and problems do not go
//! up. Never removed: the first and last keyed frame, the first and last key of each free span, both keys of a hold (a
//! key equal to a neighbour within the pause tolerance), the move-onset key, the frames the agent patched this round,
//! the keys while a prop carries an object, fast keys under 14 frames apart and hinge keys. Fill keys stay. Candidates go
//! lowest motion contribution first: the RMS over the take of 10 joints between the compile with and without the key.
//! LIMIT_MS at most.
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{arr, entries, finite, get, list, obj, truthy};
use super::pipeline::CompileResult;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use std::collections::BTreeSet;

const LIMIT_MS: f64 = 10000.0;
const POS: f64 = 0.01;
const POLE: f64 = 0.05;
const ANGLE: f64 = 1.0;
const SNAP: f64 = 14.0;
const SNAP_SPEED: f64 = 1.5;
const TARGETS: [&str; 5] = ["root", "foot_l", "foot_r", "hand_l", "hand_r"];
const BONES: [&str; 10] = ["Hips", "Head", "LeftHand", "RightHand", "LeftFoot", "RightFoot", "LeftLeg", "RightLeg", "LeftForeArm", "RightForeArm"];

fn dist(a: &[Value], b: &[Value]) -> f64 {
	crate::math::hypot(&a.iter().enumerate().map(|(i, v)| v.as_f64().unwrap_or(f64::NAN) - b.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN)).collect::<Vec<_>>())
}

/// Two keys' sets read as the same pose (within the pause tolerance: 1 cm, 5 cm on a pole, 1 deg).
fn same_pose(a: &Value, b: &Value) -> bool {
	let (sa, sb) = (get(a, "set"), get(b, "set"));
	let chs: Vec<&String> = entries(sa).iter().map(|(k, _)| k).filter(|ch| sb.get(ch).is_some()).collect();
	!chs.is_empty()
		&& chs.iter().all(|ch| {
			let (x, y) = (get(sa, ch), get(sb, ch));
			if let (Value::Arr(x), Value::Arr(y)) = (x, y) {
				let pole = ch.starts_with("knee_") || ch.starts_with("elbow_");
				return dist(x, y) <= if pole { POLE } else { POS };
			}
			match (finite(x), finite(y)) {
				(Some(x), Some(y)) => (x - y).abs() <= ANGLE,
				_ => x.to_json() == y.to_json(),
			}
		})
}

/// RMS distance (m) of the BONES between two compiles, frame by frame.
fn rms<O: CompiledOut>(sk: &Skeleton, a: &O, b: &O) -> f64 {
	let ix: Vec<usize> = BONES.iter().filter_map(|n| sk.idx(n)).collect();
	let n = a.frames_len().min(b.frames_len());
	let (mut sum, mut count) = (0.0, 0usize);
	for f in 0..n {
		for &i in &ix {
			let p = a.state(f).and_then(|s| s.p.get(i).copied().flatten()).unwrap_or([f64::NAN; 3]);
			let q = b.state(f).and_then(|s| s.p.get(i).copied().flatten()).unwrap_or([f64::NAN; 3]);
			sum += (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2);
			count += 1;
		}
	}
	crate::math::sqrt(sum / crate::math::max(1.0, count as f64))
}

fn worse<L: Lanes>(l: &L, r: &Value, best: &Value) -> bool {
	arr(get(r, "groups")).len() > arr(get(best, "groups")).len() || l.qa_problems(r) > l.qa_problems(best)
}

/// `thinSpec`'s answer: the spec, its compile and { removed, kept, before, after, ms }.
pub struct Thinned<O> {
	pub spec: Value,
	pub result: CompileResult<O>,
	pub thinned: Value,
}

/// `thinSpec(spec, result, compile, { protect, limitMs })`: spec (the compiled one), result (its compile),
/// compile(spec) -> result; protect: frames the agent patched. None when no key went.
pub fn thin_spec<L: Lanes>(l: &L, spec: &Value, result: CompileResult<L::Out>, compile: &mut dyn FnMut(&Value) -> Result<CompileResult<L::Out>, String>, protect: &[f64], limit_ms: Option<f64>) -> Result<Thinned<L::Out>, CompileResult<L::Out>> {
	let limit = limit_ms.unwrap_or(LIMIT_MS);
	let t0 = l.now_ms();
	let keys = arr(get(spec, "keys")).to_vec();
	let Some(baked) = result.out.baked_value() else { return Err(result) };
	let mut authored: Vec<f64> = Vec::new();
	for k in keys.iter().filter(|k| !l.is_fill_key(k)) {
		let f = get(k, "f").as_f64().unwrap_or(f64::NAN);
		if !authored.iter().any(|x| *x == f || (x.is_nan() && f.is_nan())) {
			authored.push(f);
		}
	}
	authored.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	if authored.len() < 4 {
		return Err(result);
	}
	let frames = result.out.frame_count();
	let (kind, spans) = l.classify_spans(spec, &baked, frames);
	let carries: Vec<[f64; 2]> = entries(get(spec, "objects")).iter().filter(|(_, o)| truthy(get(o, "prop"))).map(|(_, o)| [finite(get(o, "grab")).unwrap_or(0.0), finite(get(o, "release")).unwrap_or(frames as f64 - 1.0)]).collect();
	let carried = |f: f64| carries.iter().any(|[a, b]| f >= *a && f <= *b);
	let mut kept: BTreeSet<u64> = BTreeSet::new();
	let mut keep = |f: f64| {
		kept.insert(f.to_bits());
	};
	keep(authored[0]);
	keep(*authored.last().unwrap());
	for p in protect {
		keep(*p);
	}
	for (f0, f1, k) in &spans {
		if k != "free" {
			continue;
		}
		let inside: Vec<f64> = authored.iter().copied().filter(|f| f >= f0 && f <= f1).collect();
		if let (Some(a), Some(b)) = (inside.first(), inside.last()) {
			keep(*a);
			keep(*b);
		}
	}
	let at = |f: f64| -> Vec<&Value> { keys.iter().filter(|k| get(k, "f").as_f64() == Some(f) && !l.is_fill_key(k)).collect() };
	let same = |f: f64, g: f64| at(f).iter().any(|a| at(g).iter().any(|b| same_pose(a, b)));
	for (i, f) in authored.iter().enumerate() {
		let nb = [if i > 0 { authored.get(i - 1) } else { None }, authored.get(i + 1)];
		if nb.iter().flatten().any(|g| same(*f, **g)) {
			keep(*f);
		}
	}
	// a fast move is the author's timing: two keys closer than the fill's shortest gap whose foot, hand or root target
	// moves over SNAP_SPEED, and keys that drive a hinge, stay
	let hinges: Vec<String> = entries(get(spec, "objects")).iter().filter_map(|(_, o)| match get(o, "channel") {
		v if truthy(v) => Some(super::edit_vals::text(v)),
		_ => None,
	}).collect();
	let target = |f: f64, ch: &str| at(f).iter().map(|k| get(get(k, "set"), ch)).find(|v| matches!(v, Value::Arr(_))).cloned();
	let fast = |f: f64, g: Option<f64>| {
		let Some(g) = g else { return false };
		g - f < SNAP
			&& TARGETS.iter().any(|ch| match (target(f, ch), target(g, ch)) {
				(Some(Value::Arr(a)), Some(Value::Arr(b))) => dist(&a, &b) / (g - f) * 24.0 > SNAP_SPEED,
				_ => false,
			})
	};
	for (i, f) in authored.iter().enumerate() {
		let next = authored.get(i + 1).copied();
		if fast(*f, next) {
			keep(*f);
			keep(next.unwrap());
		}
		if at(*f).iter().any(|k| hinges.iter().any(|ch| get(k, "set").get(ch).is_some())) {
			keep(*f);
		}
	}
	let onset = authored.iter().copied().find(|f| *f != authored[0] && !same(*f, authored[0]));
	if let Some(o) = onset {
		keep(o);
	}
	// each candidate's contribution: the compile without it against this one
	let sk = result.out.sk().clone();
	let kind_at = |f: f64| kind.get(f as usize).map(String::as_str);
	let mut without: Vec<(f64, Value, CompileResult<L::Out>, f64)> = Vec::new();
	let last_i = authored.len() - 1;
	for (i, f) in authored.iter().copied().enumerate() {
		if !(kind_at(f) == Some("free") && !carried(f) && !kept.contains(&f.to_bits()) && i > 0 && i < last_i) {
			continue;
		}
		if l.now_ms() - t0 > limit {
			break;
		}
		let trial = super::edit_vals::with(spec, "keys", list(keys.iter().filter(|k| get(k, "f").as_f64() != Some(f) || l.is_fill_key(k)).cloned().collect()));
		// a removal that does not compile stays
		if let Ok(r) = compile(&trial) {
			let cost = rms(&sk, &result.out, &r.out);
			without.push((f, trial, r, cost));
		}
	}
	without.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
	let mut current = spec.clone();
	let mut best = result;
	let mut removed: Vec<f64> = Vec::new();
	for (f, trial0, r0, _) in without {
		if l.now_ms() - t0 > limit {
			break;
		}
		let (trial, r) = if removed.is_empty() {
			(trial0, r0)
		} else {
			let trial = super::edit_vals::with(&current, "keys", list(arr(get(&current, "keys")).iter().filter(|k| get(k, "f").as_f64() != Some(f) || l.is_fill_key(k)).cloned().collect()));
			match compile(&trial) {
				Ok(r) => (trial, r),
				Err(_) => continue,
			}
		};
		if worse(l, &r.qa, &best.qa) {
			continue;
		}
		current = trial;
		best = r;
		removed.push(f);
	}
	if removed.is_empty() {
		return Err(best);
	}
	removed.sort_by(|a, b| a.partial_cmp(b).unwrap());
	let n = authored.len() as f64;
	let thinned = obj(vec![
		("removed", super::edit_vals::nums(&removed)),
		("kept", Value::Num(n - removed.len() as f64)),
		("before", Value::Num(n)),
		("after", Value::Num(n - removed.len() as f64)),
		("ms", Value::Num(crate::math::round(l.now_ms() - t0))),
	]);
	Ok(Thinned { spec: current, result: best, thinned })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn same_pose_tolerances() {
		let a = parse(r#"{"set":{"root":[0,1,0],"knee_l":[0,0,1],"yaw":10}}"#).unwrap();
		let b = parse(r#"{"set":{"root":[0.005,1,0],"knee_l":[0.04,0,1],"yaw":10.5}}"#).unwrap();
		let c = parse(r#"{"set":{"root":[0.02,1,0]}}"#).unwrap();
		let d = parse(r#"{"set":{"pitch":3}}"#).unwrap();
		assert!(same_pose(&a, &b));
		assert!(!same_pose(&a, &c));
		assert!(!same_pose(&a, &d));
	}
}
