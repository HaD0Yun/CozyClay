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

/// The furniture the pickers ray-cast, added to the document's draw (the JS pickers cast the whole scene, the gizmo
/// layer included: the gizmos' pick proxies, the key-light sun). Items go after the document's, on the gizmo layer,
/// with their owner marks, so `raycast::pick_object` finds the sun as `__keylight__` as the JS `pickObject` does.
/// JOIN NOTE (bind-input, page/session.rs `scene_draw`): call this on the draw the handles pick in.
pub fn with_furniture(s: &crate::page::session::Studio, draw: &mut crate::scene::SceneDraw) {
	use crate::furniture::{gizmo, key_light_puck};
	use cc_doc::json::Value;
	let mut built = gizmo::build_gizmos(s);
	built.extend(key_light_puck::build_puck(s));
	let (m0, a0) = (draw.list.meshes.len() as u32, draw.list.materials.len() as u32);
	draw.list.meshes.extend(built.fragment.meshes);
	draw.list.materials.extend(built.fragment.materials);
	for (mut it, v) in built.fragment.items.into_iter().zip(built.items) {
		it.mesh = cc_gpu::frame::MeshId(it.mesh.0 + m0);
		it.materials = it.materials.iter().map(|m| cc_gpu::frame::MaterialId(m.0 + a0)).collect();
		let world: Vec<f64> = v.get("world").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect();
		let mut w = [0.0; 16];
		w.copy_from_slice(&world[..16]);
		draw.info.push(crate::scene::ItemInfo {
			kind: v.get("kind").and_then(Value::as_str).unwrap_or("Mesh").to_string(),
			name: String::new(),
			layers: v.get("layers").and_then(Value::as_f64).unwrap_or(0.0) as u32,
			owner: v.get("owner").cloned().unwrap_or(Value::Null),
			material_types: v.get("materials").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|m| m.get("type").and_then(Value::as_str).unwrap_or("").to_string()).collect(),
			world: w,
			geometry: v.get("geometry").cloned().unwrap_or(Value::Null),
			instances: None,
			part: "gizmo",
		});
		draw.list.items.push(it);
	}
}
