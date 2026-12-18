//! Port of `src/motion3/skills/frames-auto.js`. frames: "auto". The spec's length becomes the latest of every skill end,
//! generator end and key f, plus 1. Open parameters ({ range: [lo, hi] }) count at their upper bound, so every value the
//! search tries fits. The answer is a copy with the number, so the stored spec (and a saved take) keeps it; the spec
//! store remembers the "auto" intent beside it (spec-store.js markFramesAuto).
use super::host::Host;
use super::index::{expand_use, Opts};
use super::info::walk_end;
use crate::v3::val::{finite, num};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const MAX_FRAMES: f64 = 20000.0;

/// `o[path...] = hi`, where every step of the path is there.
fn set_path(o: &mut Value, path: &[Value], hi: Value) {
	let Some((k, rest)) = path.split_first() else { return };
	let slot = match k {
		Value::Str(name) => {
			if rest.is_empty() {
				o.set(name, hi);
				return;
			}
			o.get_mut(name)
		}
		Value::Num(i) => o.as_arr_mut().and_then(|a| a.get_mut(*i as usize)),
		_ => None,
	};
	if let Some(slot) = slot {
		if rest.is_empty() {
			*slot = hi;
		} else {
			set_path(slot, rest, hi);
		}
	}
}

/// The spec with every open parameter at its upper bound.
fn at_upper_bound(host: &dyn Host, spec: &Value) -> Value {
	let mut s = spec.clone();
	for (path, hi) in host.find_params(spec) {
		set_path(&mut s, &path, hi);
	}
	s
}

/// `resolveFrames(spec, { sk, scene, lenient })` -> spec (a copy when frames was "auto", else spec itself).
pub fn resolve_frames(host: &dyn Host, spec: &Value, sk: &Skeleton, scene: &Value, lenient: bool) -> Result<Value, String> {
	if spec.get("frames").and_then(Value::as_str) != Some("auto") {
		return Ok(spec.clone());
	}
	let mut wide = at_upper_bound(host, spec);
	wide.set("frames", Value::Num(MAX_FRAMES));
	let (full, used) = expand_use(host, &wide, &Opts { sk, scene, lenient, auto: true, fit: None })?;
	let mut ends: Vec<f64> = Vec::new();
	if let Some(Value::Arr(keys)) = full.get("keys") {
		ends.extend(keys.iter().filter_map(|k| num(k.get("f"))));
	}
	ends.extend(used.iter().filter_map(|u| num(u.get("end"))));
	if let Some(Value::Arr(gens)) = full.get("generators") {
		ends.extend(gens.iter().filter(|g| crate::v3::val::truthy_ref(g) && finite(g.get("f0"))).map(walk_end));
	}
	let top = ends.into_iter().filter(|x| x.is_finite()).fold(0f64, f64::max);
	let mut out = spec.clone();
	out.set("frames", Value::Num(top + 1.0));
	Ok(out)
}
