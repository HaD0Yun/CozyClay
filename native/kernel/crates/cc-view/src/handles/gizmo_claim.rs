//! Port of `src/gizmo-claim.js` (51 lines at 251d40bb), lane screen-handles: which GIZMO_LAYER surfaces own the press
//! under them. A surface that handles its own press carries one of the claim marks; everything else on the layer is
//! furniture. The JS is the specification (PORT-screen.md).

/// `HANDLE_PROXY_FLAG`: ObjectGizmo's own pick proxies.
pub const HANDLE_PROXY_FLAG: &str = "gizmoHandleProxy";

/// `CLAIM_KEYS`: marks whose owner handles the press itself (`shotCameraPick` is deliberately absent).
pub const CLAIM_KEYS: [&str; 9] = [HANDLE_PROXY_FLAG, "keyLightPick", "pathAxis", "pathIndex", "pathRing", "pathLine", "craneAxis", "craneIndex", "craneRing"];

/// `isPressClaimer(object3d)`: whether a hit surface, or an ancestor, carries a claim mark. `marks` are the marks of
/// the surface and its ancestors.
pub fn is_press_claimer(marks: &[&str]) -> bool {
	marks.iter().any(|m| CLAIM_KEYS.contains(m))
}

/// `claimsPress(hits)`: whether any hit lands on a press-claimer (`hits` given as each hit's marks).
pub fn claims_press<'a>(hits: impl IntoIterator<Item = &'a [&'a str]>) -> bool {
	hits.into_iter().any(is_press_claimer)
}
