//! Port of `src/stage-characters.jsx` (144 lines at 251d40bb), lane screen-scene, with the cast's part of the
//! App.jsx Canvas: `characterViews` (App.jsx 2518), the LowvisSkin primitives (App.jsx 4568) and the characters'
//! group of ObjectCarrier > PlaybackCharacter > Character (App.jsx 4569-4597), and the rig posing the App's effects
//! do at the playhead (poseMemberAtFrame: a take's frame, or the pose of a character without a take).
//! The body scale is figure.js `bodyScale`: the scale times the launched look's body (cube: 0.943) for a rig
//! character (figure.rs).
//!
//! Imported actors use their own file skeleton (character_rig). cc-pose binds saved IK keys to the pose layer.

use super::character_rig;
use super::character_playback::{apply_take_frame, shared_take, Take};
use super::proxy_figure;
use super::rig_model::{build_rig_model, default_pose, POSE_BONES};
use super::root_path::placement_at;
use super::skin::{lowvis_skin, lowvis_skin_look};
use super::three_object::{self as t, Graph, Node, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// One cast member as the App draws it.
pub struct View {
	pub index: usize,
	pub entry: Value,
	pub clip: Option<std::rc::Rc<Take>>,
	pub model: String,
	pub imported: Option<character_rig::Frame>,
	pub position: [f64; 3],
	pub rot: f64,
	pub posture: Value,
	pub pose: Option<Value>,
	pub scale: f64,
	pub tint: Value,
	pub pick_id: String,
	pub parent: Value,
}

/// figure.js `bodyScale(character)` in the launched look (figure.rs).
pub fn body_scale(entry: &Value) -> f64 {
	super::figure::body_scale(entry)
}

/// stage-startup-defaults.js `defaultCharacterColour(entry, index)`: one of CAST_COLOURS for a block figure after
/// the first, else none.
pub fn default_character_colour(entry: &Value, index: usize) -> Option<String> {
	const CAST: [&str; 4] = ["#8fa8c2", "#a9bf98", "#c79aa6", "#c9b7a4"];
	(entry.get("model").and_then(Value::as_str) == Some("x-bot-tpose") && index > 0).then(|| CAST[(index - 1) % CAST.len()].to_string())
}

/// stage-startup-defaults.js `defaultCharacterTint(entry, index)`.
pub fn default_character_tint(entry: &Value, index: usize) -> String {
	const BOX_PERSON: [&str; 6] = ["#c4161c", "#1f4fb4", "#e0b21a", "#2e8b57", "#7b3fa6", "#e07020"];
	const CAST: [&str; 4] = ["#8fa8c2", "#a9bf98", "#c79aa6", "#c9b7a4"];
	let model = entry.get("model").and_then(Value::as_str);
	if model == Some("proxy-figure") {
		return BOX_PERSON[index % BOX_PERSON.len()].to_string();
	}
	if model == Some("x-bot-tpose") && index > 0 {
		return CAST[(index - 1) % CAST.len()].to_string();
	}
	"#ffffff".to_string()
}

/// App.jsx `characterViews` at `frame`: the shown cast members with their clip, place and pose.
pub fn character_views(characters: &[Value], frame: f64) -> Vec<View> {
	let mut out = Vec::new();
	for (index, entry) in characters.iter().enumerate() {
		if entry.get("hidden").and_then(Value::as_bool) == Some(true) {
			continue;
		}
		// A reopened spec needs its adapted skeleton on this rendering thread before compilation.
		let actor = character_rig::prepare(entry);
		let clip = entry.get("motionTake").filter(|m| !m.is_null()).and_then(shared_take);
		// takeRoot: sampleAt of a take v3 has no root channel (sample-at.js rootAt needs motion.rootPos): null
		let placement = placement_at(entry, frame);
		let y = placement.y.filter(|y| y.is_finite()).unwrap_or_else(|| super::js::num_or(entry.get("y"), 0.0));
		let pose = if clip.is_some() { None } else { Some(if placement.pose.is_null() { default_pose() } else { placement.pose.clone() }) };
		let imported = actor.and_then(|a| character_rig::Frame::new(entry, a.as_ref(), clip.as_deref(), frame));
		out.push(View {
			index, imported,
			model: entry.get("model").and_then(Value::as_str).unwrap_or("").to_string(),
			position: [placement.x, y, placement.z],
			rot: placement.rot,
			posture: placement.posture.clone(),
			pose,
			scale: body_scale(entry),
			tint: entry.get("tint").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| Value::str(default_character_tint(entry, index))),
			pick_id: entry.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
			parent: entry.get("parent").cloned().unwrap_or(Value::Null),
			clip,
			entry: entry.clone(),
		});
	}
	out
}

/// A correction over a rig posed by its take or pose (crate cc-viewport binds cc-pose's: Pose mode's live rig): the
/// cast row, the frame, the rig; it may set the bones' local poses.
pub type PoseLayer = fn(&Value, f64, &mut super::rig_model::RigModel);

thread_local! {
	static POSE_LAYER: std::cell::Cell<Option<PoseLayer>> = const { std::cell::Cell::new(None) };
}

/// Gives (or takes away) the pose layer for every later posed rig on this thread.
pub fn set_pose_layer(layer: Option<PoseLayer>) {
	POSE_LAYER.with(|f| f.set(layer));
}

/// A posed rig character: its bones' world matrices under the character's group.
pub struct PosedRig {
	pub rig: super::rig_model::RigModel,
	pub worlds: Vec<M4>,
	/// The character's group (the rig's parent) in the world.
	pub group_world: M4,
}

/// RiggedCharacter's model posed at `frame` (the take's frame, or the pose), placed by its group in `carrier`.
pub fn posed_rig(view: &View, frame: f64, carrier: &M4) -> Option<PosedRig> {
	let mut rig = build_rig_model(&view.model)?;
	if let Some(clip) = &view.clip {
		// sample-at.js: motionFrame of the clip at this frame
		let max_frame = (math::round(clip.frame_count as f64) - 1.0).max(0.0);
		let sampled = frame.max(0.0).min(max_frame);
		let motion_frame = math::round(sampled).max(0.0).min(clip.frame_count as f64 - 1.0);
		apply_take_frame(&mut rig, clip, motion_frame);
	} else if let Some(pose) = &view.pose {
		// RiggedCharacter: applyPose(model, { ...REST_BONES, ...pose.bones }), applyHipsOffset(model, pose.rootY ?? 0)
		let mut bones: Vec<(String, Value)> = POSE_BONES.iter().map(|(id, _)| (id.to_string(), Value::Arr(vec![Value::Num(0.0); 3]))).collect();
		if let Some(Value::Obj(given)) = pose.get("bones") {
			for (k, v) in given {
				match bones.iter_mut().find(|(id, _)| id == k) {
					Some(slot) => slot.1 = v.clone(),
					None => bones.push((k.clone(), v.clone())),
				}
			}
		}
		rig.apply_pose(&Value::Obj(bones));
		rig.apply_hips_offset(super::js::nullish(pose.get("rootY")).map_or(0.0, super::js::to_number));
	}
	if let Some(layer) = POSE_LAYER.with(|f| f.get()) {
		layer(&view.entry, frame, &mut rig);
	}
	let group = t::compose(view.position, t::q_from_euler([0.0, (view.rot * math::PI) / 180.0, 0.0], t::Order::Xyz), [1.0; 3]);
	let model = t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * view.scale; 3]);
	let group_world = t::mul(carrier, &group);
	let model_world = t::mul(&group_world, &model);
	let worlds = rig.worlds(&model_world);
	Some(PosedRig { rig, worlds, group_world })
}

/// The rigs of the cast posed at `frame` (the App's playback effects run before the frame is drawn).
pub fn pose_cast(views: &[View], frame: f64) -> Vec<Option<PosedRig>> {
	pose_cast_carried(views, frame, &vec![t::IDENTITY; views.len()])
}

/// `ObjectCarrier` (props.jsx, App.jsx 4519) of each view: the matrix a character grouped under a scene object
/// (`parent`) rides at `frame` (`sceneObjectCarryMatrixAt` over the scene's authored records and the take's object
/// tracks), the identity where it has no parent or the parent gives none (an attached or unknown record). Lane
/// page-math: the stage had every carrier at the identity, so a character grouped under a routed object stood still.
pub fn carriers_at(scene: &Value, views: &[View], frame: f64) -> Vec<M4> {
	use super::object_travel::{scene_object_carry_matrix_at, Tracks};
	let authored = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let characters = scene.get("stage").and_then(|s| s.get("characters")).and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = scene.get("shotDocument").and_then(|d| d.get("frameCount")).and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(0.0);
	let mut tracks_owned = None;
	views
		.iter()
		.map(|view| {
			let Some(id) = view.parent.as_str().filter(|id| !id.is_empty()) else { return t::IDENTITY };
			let tracks = tracks_owned.get_or_insert_with(|| super::props::cast_tracks(characters));
			scene_object_carry_matrix_at(authored, id, frame, &Tracks(tracks), frame_count).unwrap_or(t::IDENTITY)
		})
		.collect()
}

/// The rigs of the cast posed at `frame`, each placed in its carrier (`carriers_at`): the bones' worlds start at
/// the scene root through the characters' group (identity) and the carrier.
pub fn pose_cast_carried(views: &[View], frame: f64, carriers: &[M4]) -> Vec<Option<PosedRig>> {
	views
		.iter()
		.zip(carriers)
		.map(|(view, carrier)| if view.model != "proxy-figure" && super::rig_model::rig_data(&view.model).is_some() { posed_rig(view, frame, carrier) } else { None })
		.collect()
}

/// The cast's part of the Canvas: one LowvisSkin per rig character (scene root), then the characters' group.
pub fn add_cast(graph: &mut Graph, views: &[View], posed: &[Option<PosedRig>]) {
	add_cast_carried(graph, views, posed, &vec![t::IDENTITY; views.len()])
}

/// `add_cast` with each character's ObjectCarrier placed (`carriers_at`); the skins are drawn from the bones' worlds,
/// which `pose_cast_carried` already carried.
pub fn add_cast_carried(graph: &mut Graph, views: &[View], posed: &[Option<PosedRig>], carriers: &[M4]) {
	let root = Graph::ROOT;
	for (view, p) in views.iter().zip(posed) {
		// Both built-in rigs supply joint transforms only. Older projects use
		// Y Bot, which also needs a skin to be visible and pickable.
		let Some(p) = p else { continue };
		let look = super::figure::drawn_look(&view.entry);
		let colour = view.entry.get("tint").filter(|v| !v.is_null()).and_then(Value::as_str).map(String::from).or_else(|| default_character_colour(&view.entry, view.index));
		lowvis_skin_look(graph, root, &p.rig, &p.worlds, view.scale, Some(&view.pick_id), &look, view.tint.as_str(), colour.as_deref());
	}
	let group = graph.add(root, Node::group());
	for ((view, p), matrix) in views.iter().zip(posed).zip(carriers) {
		// ObjectCarrier: carried.decompose(group.position, group.quaternion, group.scale), else the identity
		let mut node = Node::group();
		let (position, quaternion, scale) = t::decompose(matrix);
		node.position = position;
		node.quaternion = quaternion;
		node.scale = scale;
		let carrier = graph.add(group, node);
		if p.is_some() {
			// RiggedCharacter: the group and the model, whose meshes the skin hides; bones draw nothing
			let mut g = Node::group().at(view.position).rot([0.0, (view.rot * math::PI) / 180.0, 0.0]);
			g.user.push(("characterPick".into(), Value::str(view.pick_id.clone())));
			graph.add(carrier, g);
		} else if let Some(actor) = &view.imported {
			actor.add(graph, carrier, view);
		} else {
			proxy_figure::proxy_figure(graph, carrier, view);
		}
	}
}

#[cfg(test)]
mod carrier_tests {
	use super::*;

	#[test]
	fn a_grouped_character_rides_its_routed_object() {
		let scene = cc_doc::json::parse(
			r#"{"objects":[{"id":"cart","renderer":"cube","x":0,"y":0,"z":0,"rot":0,"path":{"points":[{"x":0,"z":0},{"x":0,"z":4}]}}],
			"stage":{"characters":[]},"shotDocument":{"frameCount":25}}"#,
		)
		.unwrap();
		let riders = cc_doc::json::parse(r#"[{"id":"c1","model":"proxy-figure","x":0,"z":0,"parent":"cart"},{"id":"c2","model":"proxy-figure","x":1,"z":0,"parent":null}]"#).unwrap();
		let riders = riders.as_arr().unwrap();
		let end = carriers_at(&scene, &character_views(riders, 24.0), 24.0);
		assert!((end[0][14] - 4.0).abs() < 1e-9, "the rider is carried to the route's end: {:?}", end[0]);
		assert_eq!(end[1], t::IDENTITY);
		let start = carriers_at(&scene, &character_views(riders, 0.0), 0.0);
		assert!(start[0][12].abs() < 1e-9 && start[0][14].abs() < 1e-9);
		let mut graph = Graph::new();
		let views = character_views(riders, 24.0);
		let posed = pose_cast_carried(&views, 24.0, &end);
		add_cast_carried(&mut graph, &views, &posed, &end);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::{diff, read_json};
	use crate::scene::three_object::Draws;

	#[test]
	fn proxy_preserves_posture_and_pick_id_without_a_rig() {
		let entries = cc_doc::json::parse(r#"[{"id":"proxy","model":"proxy-figure","posture":"sit"},{"id":"rig","model":"y-bot-tpose"}]"#).unwrap();
		let views = character_views(entries.as_arr().unwrap(), 0.0);
		assert_eq!(views[0].posture, Value::str("sit"));
		assert_eq!(views[0].pick_id, "proxy");
		assert_eq!(views[1].pick_id, "rig");
		let posed = pose_cast(&views, 0.0);
		assert!(posed[0].is_none());
		assert!(posed[1].is_some());
	}

	#[test]
	fn block_colours_follow_cast_order_without_mutating_entries() {
		let mut entries: Vec<_> = (0..4).map(|i| Value::obj(vec![("id", Value::str(i.to_string())), ("model", Value::str("x-bot-tpose"))])).collect();
		entries[3].set("tint", Value::str("#123456"));
		let original = entries.clone();
		let views = character_views(&entries, 0.0);
		assert_eq!(default_character_colour(&entries[0], 0), None);
		let tints: Vec<_> = views.iter().map(|v| v.tint.as_str().unwrap()).collect();
		assert_eq!(tints, ["#ffffff", "#8fa8c2", "#a9bf98", "#123456"]);
		assert_eq!(entries, original);
		entries[3].set("tint", Value::Null);
		assert_eq!(character_views(&entries, 0.0)[3].tint, Value::str("#c79aa6"));
	}

	/// Seeded raw takes played and drawn in the cube look against the JS (tools/take-ref.mjs in the lane notes):
	/// the screen corpus's documents carry their tracks stripped, so take playback is checked here.
	#[test]
	fn takes_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_TAKE_REF") else { return };
		let cases = read_json(std::path::Path::new(&path));
		let (mut n, mut same) = (0, 0);
		for c in cases.as_arr().unwrap() {
			let entry = c.get("entry").unwrap().clone();
			for d in c.get("draws").and_then(Value::as_arr).unwrap() {
				let frame = d.get("frame").and_then(Value::as_f64).unwrap();
				let views = character_views(std::slice::from_ref(&entry), frame);
				assert!(views[0].clip.is_some(), "the take decodes");
				let posed = pose_cast(&views, frame);
				let mut graph = Graph::new();
				let p = posed[0].as_ref().unwrap();
				lowvis_skin(&mut graph, Graph::ROOT, &p.rig, &p.worlds, views[0].scale, Some("x"));
				let items: Vec<Value> = graph.traverse().into_iter().filter(|&id| matches!(graph.nodes[id].draws, Draws::Item { .. }) && graph.shown(id)).map(|id| Value::Arr(graph.world(id).iter().map(|v| Value::Num(*v)).collect())).collect();
				n += 1;
				match diff(d.get("items").unwrap(), &Value::Arr(items), "items", 1e-5) {
					None => same += 1,
					Some(e) => println!("{} frame {frame}: {e:?}", entry.get("id").and_then(Value::as_str).unwrap()),
				}
			}
		}
		println!("takes: {same} of {n} posed draws the same");
		assert_eq!(same, n);
	}
}
