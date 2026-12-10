//! Port of the plain predicates of `src/motion3/carried.js`: what kind of `spec.objects` entry an entry is (a carry, a
//! follow, a switch) and whether it moves its record. The rest of carried.js (carriedPose, hingePose, compose,
//! relative) is reached through the compiler's seam and is not here. A field the JS reads as `undefined` is a field the
//! JSON value does not have (`has`); a field written as null counts as written, as in the JS.
use super::edit_vals::{get, has, plain};
use cc_doc::json::Value;

const MOVERS: [&str; 7] = ["prop", "follow", "pivot", "axis", "channel", "keys", "fall"];

/// `isCarried(o)`: the entry names a prop (a string).
pub fn is_carried(o: &Value) -> bool {
	get(o, "prop").as_str().is_some()
}

/// `isFollow(o)`: not carried, and `follow` is written.
pub fn is_follow(o: &Value) -> bool {
	!is_carried(o) && has(o, "follow")
}

/// `isSwitch(o)`: a plain object with none of prop, follow, pivot, axis, channel, keys or fall.
pub fn is_switch(o: &Value) -> bool {
	plain(o) && MOVERS.iter().all(|k| !has(o, k))
}

/// `movesRecord(o)`: a plain object that is not a switch (a carry, a follow or a hinge).
pub fn moves_record(o: &Value) -> bool {
	plain(o) && !is_switch(o)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	/// The JS's answers for each kind of entry.
	#[test]
	fn kinds() {
		let carry = v(r#"{"prop":"hand","grab":3}"#);
		assert!(is_carried(&carry) && !is_follow(&carry) && !is_switch(&carry) && moves_record(&carry));
		let follow = v(r#"{"follow":"LeftHand"}"#);
		assert!(!is_carried(&follow) && is_follow(&follow) && !is_switch(&follow) && moves_record(&follow));
		let hinge = v(r#"{"pivot":[0,1,0],"axis":[0,1,0],"channel":"door"}"#);
		assert!(!is_carried(&hinge) && !is_follow(&hinge) && !is_switch(&hinge) && moves_record(&hinge));
		let switch = v(r#"{"visible":"lamp"}"#);
		assert!(is_switch(&switch) && !moves_record(&switch));
		// a prop that is no string is not a carry, but it is written: no switch
		let odd = v(r#"{"prop":3}"#);
		assert!(!is_carried(&odd) && !is_switch(&odd) && moves_record(&odd));
		// null counts as written (o.follow !== undefined)
		let null_follow = v(r#"{"follow":null}"#);
		assert!(is_follow(&null_follow) && moves_record(&null_follow));
		for x in [v("null"), v("[1]"), v("3")] {
			assert!(!is_switch(&x) && !moves_record(&x) && !is_carried(&x));
		}
	}
}
