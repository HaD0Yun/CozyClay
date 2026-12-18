//! Port of `src/motion/ik-pick.js` (24 lines at 7ce50923), lane pose-ghosts: which IK control a viewport press grabs.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};

/// What the rank of a hit reads of its pick: whether its control is hidden behind the body (`ikExposed === false`
/// on the control's handle) and its part name (`hit-` parts are an arrow's invisible forgiving volume).
#[derive(Clone, Debug, PartialEq)]
pub struct PickFacts {
	pub hidden: bool,
	pub part: Option<String>,
}

/// The rank of one hit: no pick is never taken; an exposed control beats a hidden one, a visible part beats a
/// forgiving volume.
pub fn pick_rank(pick: Option<&PickFacts>) -> f64 {
	let Some(p) = pick else { return f64::INFINITY };
	(if p.hidden { 2.0 } else { 0.0 }) + (if p.part.as_deref().unwrap_or("").starts_with("hit-") { 1.0 } else { 0.0 })
}

/// `pickIkHit` typed: `hits` sorted near to far, each the index of its pick (None for a hit on no pick); the pick
/// of the first hit of the lowest rank (distance breaks ties: the first one wins), or None.
pub fn pick_ik_hit_of(hits: &[Option<usize>], picks: &[PickFacts]) -> Option<usize> {
	let mut best: Option<usize> = None;
	let mut best_rank = f64::INFINITY;
	for hit in hits {
		let value = pick_rank(hit.map(|i| &picks[i]));
		if value < best_rank {
			best = *hit;
			best_rank = value;
		}
	}
	best
}

fn node_id(v: &TVal) -> Option<i64> {
	match v {
		TVal::Node(n) => Some(n.id),
		_ => None,
	}
}

/// `pickIkHit` (motion/ik-pick.js) on traced values: `hits` (three.js intersections, near to far), `picks`
/// (`{ mesh, track, part, ... }`), `handles` (track id to its control's root). A pick's mesh is matched to a hit's
/// object by identity (the trace's node id).
pub fn pick_ik_hit(hits: &TVal, picks: &TVal, handles: &TVal) -> TVal {
	let TVal::Arr(pick_list) = picks else { return TVal::Null };
	let facts: Vec<PickFacts> = pick_list
		.iter()
		.map(|p| {
			let handle = handles.get(p.get("track").get("id").str());
			let hidden = match handle {
				TVal::Node(n) => n.user_data.get("ikExposed") == &TVal::Bool(false),
				_ => false,
			};
			let part = match p.get("part") {
				TVal::Str(s) => Some(s.clone()),
				_ => None,
			};
			PickFacts { hidden, part }
		})
		.collect();
	let hit_picks: Vec<Option<usize>> = match hits {
		TVal::Arr(h) => h
			.iter()
			.map(|hit| {
				// `p.mesh === hit.object`: the same node, or both left out (undefined === undefined)
				let object = hit.get("object");
				pick_list.iter().position(|p| {
					let mesh = p.get("mesh");
					match (node_id(object), node_id(mesh)) {
						(Some(a), Some(b)) => a == b,
						_ => matches!((object, mesh), (TVal::Undef, TVal::Undef)),
					}
				})
			})
			.collect(),
		_ => Vec::new(),
	};
	match pick_ik_hit_of(&hit_picks, &facts) {
		Some(i) => pick_list[i].clone(),
		None => TVal::Null,
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("pickIkHit", |c: &mut Call| -> Res<TVal> { Ok(pick_ik_hit(c.arg(0), c.arg(1), c.arg(2))) })];

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn exposed_beats_hidden_and_visible_beats_forgiving() {
		let picks = vec![
			PickFacts { hidden: true, part: None },
			PickFacts { hidden: false, part: Some("hit-arrow".into()) },
			PickFacts { hidden: false, part: Some("ring".into()) },
		];
		assert_eq!(pick_ik_hit_of(&[Some(0), Some(1), Some(2)], &picks), Some(2));
		assert_eq!(pick_ik_hit_of(&[Some(0), Some(1)], &picks), Some(1));
		assert_eq!(pick_ik_hit_of(&[None, Some(0)], &picks), Some(0));
		assert_eq!(pick_ik_hit_of(&[None], &picks), None);
		// `p.mesh === hit.object` with both left out matches (undefined === undefined)
		let pick = TVal::Obj(vec![("track".into(), TVal::Obj(vec![("id".into(), TVal::Str("a".into()))]))]);
		let hits = TVal::Arr(vec![TVal::Obj(vec![("distance".into(), TVal::Num(1.0))])]);
		assert_eq!(pick_ik_hit(&hits, &TVal::Arr(vec![pick.clone()]), &TVal::Obj(Vec::new())), pick);
	}
}
