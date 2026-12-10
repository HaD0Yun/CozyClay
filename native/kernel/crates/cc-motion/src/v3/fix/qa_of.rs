//! fix/qa-of.js: QA of a take inside the fix pass, as pipeline.js reads it: the fixes that keep a change only where QA
//! is no worse (index.rs applyFixes, self_repair.rs) measure with it.

use cc_doc::Value;

use super::ext::Host;
use super::take::Out;
use crate::math as jm;

/// qaOf(out): QA of out with the frame-range checks following the time map, unexplained.
pub fn qa_of<H: Host>(out: &Out<H::X>, host: &H) -> H::Qa {
	let spec = out.spec();
	let mut c = spec.get("checks").cloned().unwrap_or(Value::Obj(vec![]));
	let w = |r: &Value| -> Value {
		match (&out.time_map, r.as_arr()) {
			(Some(map), Some(a)) => {
				let at = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
				Value::Arr(vec![Value::Num(jm::round(map.at(at(0)))), Value::Num(jm::round(map.at(at(1))))])
			}
			_ => r.clone(),
		}
	};
	for (name, field) in [("contacts", "when"), ("orient", "when"), ("below", "when"), ("clearance", "frames")] {
		if let Some(Value::Arr(entries)) = c.get_mut(name) {
			for k in entries.iter_mut() {
				// `k.when = w(k.when)`: an entry without it gets the field (undefined, which JSON leaves out)
				if let Some(v) = k.get(field) {
					let mapped = w(v);
					k.set(field, mapped);
				}
			}
		}
	}
	let mut spec2 = spec.clone();
	spec2.set("checks", c);
	host.run_motion_qa(out, &spec2)
}
