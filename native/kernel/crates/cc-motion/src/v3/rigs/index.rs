//! Port of `src/motion3/rigs/index.js`. Bind skeletons of the bodies a take can be compiled for, and rigs registered at
//! run time (an adapted skeleton: adapt.rs adapt_rig). The rig table itself (skeletonFor, sizedRig, registerRig) is
//! cc-pose's port (motion3_rigs_index.rs), shared with the page's pose editing; this file adds what registerRig does
//! besides: the collision body of a registered rig, the X Bot's fitted body refitted to its bones (adapt_body.rs), made
//! when it is first asked for (body.js registerBody's maker).
use super::adapt::reference;
use super::adapt_body::{fit_of, refit_body, BodyFit};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use cc_pose::m::motion3_rigs_index as table;
use cc_pose::trace::TVal;
use std::sync::{Arc, Mutex, OnceLock};

pub use cc_pose::m::motion3_rigs_index::{rig_json, sized_rig_typed as sized_rig, skeleton_for_typed as skeleton_for};

const X_BOT_BODY: &str = include_str!("../../../../../../../src/motion3/rigs/x-bot-tpose-body.json");

/// The X Bot's fit file, read once.
fn x_bot_fit() -> &'static BodyFit {
	static FIT: OnceLock<BodyFit> = OnceLock::new();
	FIT.get_or_init(|| fit_of(&cc_doc::json::parse(X_BOT_BODY).expect("x-bot-tpose-body.json")))
}

/// Registered rigs' bodies: model -> (the skeleton it was made for, its body once made).
fn bodies() -> &'static Mutex<Vec<(String, Arc<Skeleton>, Option<Arc<BodyFit>>)>> {
	static B: OnceLock<Mutex<Vec<(String, Arc<Skeleton>, Option<Arc<BodyFit>>)>>> = OnceLock::new();
	B.get_or_init(|| Mutex::new(Vec::new()))
}

/// `registerRig(id, rig)`: makes rig JSON `rig` (x-bot-tpose.json's shape, e.g. adapt_rig's rig) character model `id`:
/// skeleton_for(id) answers its skeleton from now on, and its collision body is the X Bot's fitted body refitted to its
/// bones. Registering an id again replaces the rig, its skeleton and its body; a shipped rig's id is refused. A rig
/// without toe, finger and head-top joints (sk.markers: a lowvis rig) gets no collision body: the X Bot's fit is a grid
/// per X Bot bone, and the refit needs every one of them.
pub fn register_rig(id: &str, rig: &TVal) -> Result<Arc<Skeleton>, String> {
	let sk = table::register_rig_typed(id, rig)?;
	let mut list = bodies().lock().unwrap();
	list.retain(|(model, _, _)| model != id);
	if sk.markers == 0 {
		list.push((id.to_string(), sk.clone(), None));
	}
	Ok(sk)
}

/// The collision body registerRig gave skeleton `sk` (body.js bodyFor's `made`), made on first ask; None for a shipped
/// rig (its fit is its own file), a rig with markers, or a skeleton a later register_rig retired.
pub fn registered_body(sk: &Skeleton) -> Option<Arc<BodyFit>> {
	let mut list = bodies().lock().unwrap();
	let entry = list.iter_mut().find(|(model, s, _)| *model == sk.model && **s == *sk)?;
	if entry.2.is_none() {
		entry.2 = Some(Arc::new(refit_body(&entry.1, &reference(), x_bot_fit())));
	}
	entry.2.clone()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_registered_rig_gets_a_refitted_body() {
		let (id, rig) = sized_rig("x-bot-tpose", 1.1).unwrap();
		let sk = register_rig(&id, &rig).unwrap();
		let body = registered_body(&sk).unwrap();
		assert_eq!(body.model, id);
		assert_eq!(body.grids.len(), x_bot_fit().grids.len());
		// a uniform 1.1 keeps the X Bot's radii times its girth
		let (name, prof) = &x_bot_fit().radii[0];
		let mine = &body.radii.iter().find(|(n, _)| n == name).unwrap().1;
		assert!((mine[0][1] - prof[0][1] * 1.1).abs() < 1e-9);
		assert!(registered_body(&skeleton_for("x-bot-tpose").unwrap()).is_none());
	}
}
