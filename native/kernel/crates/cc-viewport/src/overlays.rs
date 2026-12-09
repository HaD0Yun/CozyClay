//! The page's overlays of the active character's motion and its figure look (lane page-overlays): what cc-view's
//! overlay modules need from crates it cannot depend on, handed over here.
//!
//! - The ghosts' skin (cc-view page/view_ghosts_draw.rs `set_skin_source`): rig-model.js buildRigModel's two skinned
//!   meshes, cc-pose's port (`m::rig_model::build_rig_model_rig`), built once per model and look.
//! - The launch look (figure.js `LAUNCHED` and the page's `FIGURE`): `view.launch` hands the page's launch values to
//!   cc-view's figure.rs (`set_launch_value`, `set_page_figure`), so the kernel view draws rig characters in the look
//!   the page was started with, at that look's body.
use cc_doc::json::Value;
use cc_pose::types::NodeKind;
use cc_view::page::view_ghosts_draw::{set_skin_source, Skin, SkinMesh};
use std::sync::{Arc, Mutex};

/// Gives cc-view the ghosts' skin (once per thread).
pub fn bind() {
	set_skin_source(Some(skin));
	cc_view::page::physics_overlay_draw::set_physics_source(Some(physics));
}

/// physics_view.rs over a take and the records, kept for the last few takes (physicsView caches per take in the JS).
fn physics(take: &cc_view::scene::character_playback::Take, source: &Value, objects: &[Value], fps: f64, frame: f64, settings: cc_view::page::physics_overlay::OverlaySettings) -> Option<(cc_view::page::physics_overlay::OverlayFrame, Value)> {
	use std::hash::{Hash, Hasher};
	thread_local! {
		static VIEWS: std::cell::RefCell<Vec<(u64, Option<Arc<crate::physics_view::PhysicsView>>)>> = const { std::cell::RefCell::new(Vec::new()) };
	}
	let mut h = std::collections::hash_map::DefaultHasher::new();
	source.to_json().hash(&mut h);
	Value::Arr(objects.to_vec()).to_json().hash(&mut h);
	fps.to_bits().hash(&mut h);
	let key = h.finish();
	let view = VIEWS.with(|v| v.borrow().iter().find(|(k, _)| *k == key).map(|(_, view)| view.clone()));
	let view = match view {
		Some(v) => v,
		None => {
			let made = crate::physics_view::physics_view(take, source, objects, fps).map(Arc::new);
			VIEWS.with(|v| {
				let mut v = v.borrow_mut();
				v.push((key, made.clone()));
				if v.len() > 4 {
					v.remove(0);
				}
			});
			made
		}
	}?;
	Some(view.frame(frame, settings))
}

fn skin(model: &str, look: &str) -> Option<Arc<Skin>> {
	static MADE: Mutex<Vec<(String, String, Arc<Skin>)>> = Mutex::new(Vec::new());
	if let Ok(made) = MADE.lock() {
		if let Some((_, _, s)) = made.iter().find(|(m, l, _)| m == model && l == look) {
			return Some(s.clone());
		}
	}
	let rig = cc_pose::m::rig_model::build_rig_model_rig(model, Some(look)).ok()?;
	let mut inverses = Vec::new();
	let mut meshes = Vec::new();
	for node in &rig.nodes {
		if node.kind != NodeKind::SkinnedMesh {
			continue;
		}
		let Some(mesh) = &node.mesh else { continue };
		if inverses.is_empty() {
			inverses = mesh.bone_inverses.clone();
		}
		let position = mesh.position.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
		let bone = mesh.skin_index.chunks(4).map(|c| c[0] as u16).collect();
		meshes.push(SkinMesh { name: node.name.clone(), position, bone });
	}
	let skin = Arc::new(Skin { meshes, inverses });
	if let Ok(mut made) = MADE.lock() {
		made.push((model.to_string(), look.to_string(), skin.clone()));
	}
	Some(skin)
}

/// `view.launch` `{ figure, motionEngine, page }`: the launch values the page was handed (figure.js: the server's
/// `window.__COZYCLAY_FIGURE__` and `__COZYCLAY_MOTION_ENGINE__`, or a dev server's baked value as `figure`) and the
/// look `?figure=` names in the page's address (`page`, null when none). Answers the look the view now draws rig
/// characters in and that look's body.
pub fn launch(params: &Value) -> Result<Value, String> {
	let text = |k: &str| params.get(k).and_then(Value::as_str).map(str::to_string);
	let figure = text("figure").unwrap_or_default();
	let engine = text("motionEngine").unwrap_or_default();
	cc_view::scene::figure::set_launch_value(Some((&figure, &engine)));
	cc_view::scene::figure::set_page_figure(text("page").filter(|p| !p.is_empty()));
	let drawn = cc_view::scene::figure::drawn_look(&Value::Null);
	let launched = cc_view::scene::figure::launched();
	Ok(Value::obj(vec![
		("figure", Value::str(drawn)),
		("launched", launched.clone().map_or(Value::Null, Value::str)),
		("body", Value::Num(cc_view::scene::figure::look_body(launched.as_deref()))),
	]))
}
