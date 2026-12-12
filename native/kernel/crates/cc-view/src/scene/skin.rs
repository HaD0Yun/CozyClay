//! Port of `src/lowvis/studio/skin.jsx` (38 lines at 251d40bb), lanes screen-scene and view-looks, with what it runs of
//! `src/lowvis/studio/skin-pose.js` (jointBones, fingerBones, handsClosed, followBones): the figure look drawn over a
//! rig character. The look's object3D hangs in the scene root (a `<primitive>` child of the Canvas) with the
//! character's pick id; at every matrix update it takes its joints from the rig's bones (world place / scale,
//! world turn x the joint's inverse source rest turn), stored as Float32 as the JS arrays store them. The rig's own
//! meshes are hidden (they are not built here: rig_model.rs).

use super::looks::{self, rig17};
use super::rig_model::RigModel;
use super::three_object::{self as t, Graph, Node, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// rig17 joint -> the rig's control bone (skin-pose.js jointBones).
pub fn joint_bones(rig: &RigModel) -> Vec<Option<usize>> {
	rig17().joints.iter().map(|j| rig.find(j)).collect()
}

/// skin-pose.js handsClosed: per side 1 where the middle finger's first bone is curled past 37.5 degrees from its
/// bind turn (MIDDLE_BIND: the X Bot's local quaternion of that bone).
pub fn hands_closed(rig: &RigModel) -> [bool; 2] {
	let closed = 37.5 * math::PI / 180.0;
	let xbot = super::rig_model::rig_data("x-bot-tpose").unwrap();
	let mut out = [false; 2];
	for (k, side) in ["Left", "Right"].iter().enumerate() {
		let target = super::rig_model::normalize_bone_name(&format!("{side}HandMiddle1"));
		let Some(bone) = rig.order.iter().copied().find(|&i| super::rig_model::normalize_bone_name(&rig.bone_names[i]).ends_with(&target)) else { continue };
		let q = rig.quaternion[bone];
		let b = xbot.local_quat[xbot.names.iter().position(|n| n == &format!("{side}HandMiddle1")).unwrap()];
		let d = (q[0] * b[0] + q[1] * b[1] + q[2] * b[2] + q[3] * b[3]).abs().min(1.0);
		// Math.acos
		let acos = math::atan2(math::sqrt((1.0 - d) * (1.0 + d)), d);
		out[k] = 2.0 * acos > closed;
	}
	out
}

/// LowvisSkin of a rig character in the look `look` (`(LOOKS[look] ?? LOOKS.block)({ tint, colour })`): the cube
/// look by this file's own port (cc-view `looks.rs`), every other look by the picture group's (cc-gpu `looks`,
/// `skin_pose::posed_look`, measured against the JS's looks), its posed object graph taken node for node.
#[allow(clippy::too_many_arguments)]
pub fn lowvis_skin_look(graph: &mut Graph, parent: usize, rig: &RigModel, worlds: &[M4], scale: f64, pick_id: Option<&str>, look: &str, tint: Option<&str>, colour: Option<&str>) {
	if look == "cube" {
		return lowvis_skin(graph, parent, rig, worlds, scale, pick_id);
	}
	let bones = joint_bones(rig);
	if bones.iter().any(Option::is_none) {
		return;
	}
	let bone_worlds: Vec<Option<cc_gpu::looks::M4>> = bones.iter().map(|b| Some(worlds[b.unwrap()])).collect();
	let Some(body) = cc_gpu::skin_pose::posed_look(look, tint, colour, &bone_worlds, scale, hands_closed(rig)) else { return };
	let program = format!("src/lowvis/looks/index.js#LOOKS.{}", if cc_gpu::looks::NAMES.contains(&look) { look } else { "block" });
	let g = &body.graph;
	let mut geometry_of: Vec<Option<usize>> = vec![None; g.geometries.len()];
	let mut node_of: Vec<Option<usize>> = vec![None; g.nodes.len()];
	for i in g.traverse(body.root) {
		let n = &g.nodes[i];
		let mut node = match (n.geometry, n.material) {
			(Some(gi), Some(mi)) if n.kind != cc_gpu::looks::Kind::Group => {
				let gid = *geometry_of[gi].get_or_insert_with(|| graph.geometry(geometry_from_look(&g.geometries[gi])));
				Node::item(n.kind.name(), gid, vec![material_from_look(&g.materials[mi], &program)])
			}
			_ => Node::group(),
		};
		node.position = n.position;
		node.quaternion = n.quaternion;
		node.scale = n.scale;
		node.visible = n.visible;
		node.cast_shadow = n.cast_shadow;
		node.receive_shadow = n.receive_shadow;
		if i == body.root {
			node.user.push(("characterPick".to_string(), pick_id.map_or(Value::Null, Value::str)));
		}
		let at = match n.parent {
			Some(p) if i != body.root => node_of[p].expect("a parent before its children"),
			_ => parent,
		};
		node_of[i] = Some(graph.add(at, node));
	}
}

/// A look's geometry (cc-gpu, Float32 as three stores it) as this crate's.
fn geometry_from_look(g: &cc_gpu::looks::Geometry) -> super::three_geometry::Geometry {
	let v3 = |v: &Vec<f32>| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
	super::three_geometry::Geometry {
		kind: g.kind,
		position: v3(&g.position),
		normal: g.normal.as_ref().map(v3).unwrap_or_default(),
		uv: g.uv.as_ref().map(|v| v.chunks(2).map(|c| [c[0], c[1]]).collect()).unwrap_or_default(),
		color: g.color.as_ref().map(v3).unwrap_or_default(),
		extra: Vec::new(),
		index: g.index.clone(),
		groups: g.groups.clone(),
		draw_range: (0, None),
		pending: None,
	}
}

/// A look's material as the JS parameters the list binds (cc-viewport list.rs reads color, roughness, metalness,
/// emissive, envMapIntensity, vertexColors and the polygon offset); colours as the linear numbers three holds.
fn material_from_look(m: &cc_gpu::looks::Mat, program: &str) -> super::three_object::Mat {
	let rgb = |c: [f64; 3]| Value::Arr(c.iter().map(|&x| Value::Num(x)).collect());
	let mut params: Vec<(&str, Value)> = vec![("color", rgb(m.color))];
	if m.kind == cc_gpu::looks::MatKind::Standard {
		params.push(("roughness", Value::Num(m.roughness)));
		params.push(("metalness", Value::Num(m.metalness)));
		params.push(("envMapIntensity", Value::Num(m.env_map_intensity)));
		params.push(("emissive", rgb(m.emissive)));
		params.push(("emissiveIntensity", Value::Num(m.emissive_intensity)));
	}
	if m.kind != cc_gpu::looks::MatKind::Line {
		params.push(("vertexColors", Value::Bool(m.vertex_colors)));
		if m.polygon_offset {
			params.push(("polygonOffset", Value::Bool(true)));
			params.push(("polygonOffsetFactor", Value::Num(m.polygon_offset_factor)));
			params.push(("polygonOffsetUnits", Value::Num(m.polygon_offset_units)));
		}
	}
	super::three_object::Mat::new(m.type_name(), program, params)
}

/// LowvisSkin of a rig character: the cube look posed from `worlds` (the rig's bone world matrices), drawn `scale`
/// large, with `pick_id` as its characterPick. Answers nothing when a joint has no bone (skin.jsx draws nothing).
pub fn lowvis_skin(graph: &mut Graph, parent: usize, rig: &RigModel, worlds: &[M4], scale: f64, pick_id: Option<&str>) {
	let bones = joint_bones(rig);
	if bones.iter().any(Option::is_none) {
		return;
	}
	let rig17 = rig17();
	let closed = hands_closed(rig);
	let mut root = Node::group();
	root.scale = [scale; 3];
	root.user.push(("characterPick".to_string(), pick_id.map_or(Value::Null, Value::str)));
	let root = graph.add(parent, root);
	// followBones: the joints from the bones, Float32 as the look's arrays hold them
	let mut joints = Vec::with_capacity(bones.len());
	for (j, bone) in bones.iter().enumerate() {
		let w = &worlds[bone.unwrap()];
		let p = [w[12], w[13], w[14]];
		let p = t::div(p, scale).map(|v| v as f32 as f64);
		let (_, q, _) = t::decompose(w);
		let r = rig17.source_rest_quat[j];
		let from_rest = t::q_invert([r[0], r[1], r[2], r[3]]);
		let q = t::q_mul(q, from_rest).map(|v| v as f32 as f64);
		let mut g = Node::group();
		g.position = p;
		g.quaternion = q;
		joints.push(graph.add(root, g));
	}
	for item in looks::cube_items() {
		let mut node = Node::item(item.kind, 0, vec![looks::cube_material(item.material)]);
		node.position = item.position;
		node.cast_shadow = item.cast_shadow;
		node.receive_shadow = item.receive_shadow;
		if let Some((side, shape)) = &item.hand {
			let is_closed = closed[if side == "Left" { 0 } else { 1 }];
			node.visible = if *shape == "fist" { is_closed } else { !is_closed };
		}
		let gid = graph.geometry(item.geometry.clone());
		if let super::three_object::Draws::Item { geometry, .. } = &mut node.draws {
			*geometry = gid;
		}
		graph.add(joints[item.joint], node);
	}
}
