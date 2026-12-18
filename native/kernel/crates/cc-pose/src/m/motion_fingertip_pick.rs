//! Port of `src/motion/fingertip-pick.js` (21 lines at 7ce50923), lane pose-ghosts: the fingertip a press grabs.
//! In-range tips are tried nearest first and the first one the exposure test accepts wins, so a tip the body hides is
//! skipped for the next visible one; none when no exposed tip is in range (the press is left for the IK handles).
#![allow(clippy::all)]
use crate::trace::{self, TVal};

/// A fingertip under a press: its id, the press's pixel distance to the tip's projected centre (`gap`) and how far
/// the tip reaches on screen (`reach`).
#[derive(Clone, Debug, PartialEq)]
pub struct TipCandidate<T> {
	pub id: String,
	pub gap: f64,
	pub reach: f64,
	/// What the caller carries along (the tip's handle).
	pub data: T,
}

/// `pickFingertip(candidates, isExposed)`.
pub fn pick_fingertip_of<'a, T>(candidates: &'a [TipCandidate<T>], mut is_exposed: impl FnMut(&TipCandidate<T>) -> bool) -> Option<&'a TipCandidate<T>> {
	let mut in_range: Vec<&TipCandidate<T>> = candidates.iter().filter(|c| c.gap <= c.reach).collect();
	// Array.prototype.sort with (a, b) => a.gap - b.gap: stable
	in_range.sort_by(|a, b| (a.gap - b.gap).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	in_range.into_iter().find(|c| is_exposed(c))
}

/// `claimFingertip(event, candidates, isExposed)`: the pick, and whether the press is claimed (the page stops the
/// event's propagation and default action only then).
pub fn claim_fingertip_of<'a, T>(candidates: &'a [TipCandidate<T>], is_exposed: impl FnMut(&TipCandidate<T>) -> bool) -> (Option<&'a TipCandidate<T>>, bool) {
	let picked = pick_fingertip_of(candidates, is_exposed);
	let claimed = picked.is_some();
	(picked, claimed)
}

/// `pickFingertip` (motion/fingertip-pick.js) takes a function; the port is `pick_fingertip_of`.
pub fn pick_fingertip(_candidates: &TVal, _is_exposed: &TVal) -> TVal {
	TVal::Null
}

/// `claimFingertip` (motion/fingertip-pick.js) takes an event and a function; the port is `claim_fingertip_of`.
pub fn claim_fingertip(_event: &TVal, _candidates: &TVal, _is_exposed: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;
	fn tips(rows: &[(&str, f64)]) -> Vec<TipCandidate<()>> {
		rows.iter().map(|(id, gap)| TipCandidate { id: id.to_string(), gap: *gap, reach: 10.0, data: () }).collect()
	}
	// The cases of test/verify-fingertip-pick.mjs, ported.
	#[test]
	fn a_hidden_tip_is_skipped_for_the_next_visible_in_range() {
		let list = tips(&[("middle", 6.0), ("index", 2.0), ("ring", 9.0), ("pinky", 30.0)]);
		assert_eq!(pick_fingertip_of(&list, |t| t.id != "index").unwrap().id, "middle");
	}
	#[test]
	fn no_exposed_tip_in_range_claims_nothing() {
		let list = tips(&[("index", 2.0), ("middle", 5.0), ("thumb", 40.0)]);
		let (picked, claimed) = claim_fingertip_of(&list, |t| t.id == "thumb");
		assert!(picked.is_none() && !claimed);
		let empty = tips(&[]);
		let (picked, claimed) = claim_fingertip_of(&empty, |_| true);
		assert!(picked.is_none() && !claimed);
	}
	#[test]
	fn exposed_tips_keep_nearest_first_order_and_a_pick_claims() {
		let list = tips(&[("ring", 8.0), ("thumb", 3.0), ("index", 5.0)]);
		let mut asked = Vec::new();
		let (picked, claimed) = claim_fingertip_of(&list, |t| {
			asked.push(t.id.clone());
			true
		});
		assert_eq!(picked.unwrap().id, "thumb");
		assert!(claimed);
		assert_eq!(asked, vec!["thumb"]);
		let mut order = Vec::new();
		pick_fingertip_of(&list, |t| {
			order.push(t.id.clone());
			false
		});
		assert_eq!(order, vec!["thumb", "index", "ring"]);
	}
}
