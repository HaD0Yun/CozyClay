//! Port of `src/proxy-figure.jsx` (45 lines at 251d40bb), lane screen-scene: the box person, a group at the
//! placement turned by proxyYaw and scaled, holding buildProxyFigure's root and its one unit box posed for the
//! posture.

use super::proxy_figure_parts::{pose, proxy_yaw};
use super::stage_characters::View;
use super::three_geometry::box_geometry;
use super::three_object::{Graph, Mat, Node};
use cc_doc::json::Value;

pub fn proxy_figure(graph: &mut Graph, parent: usize, view: &View) {
	let mut group = Node::group().at(view.position).rot([0.0, proxy_yaw(view.rot), 0.0]);
	group.scale = [view.scale; 3];
	group.user.push(("characterPick".into(), Value::str(view.pick_id.clone())));
	let group = graph.add(parent, group);
	let root = graph.add(group, Node::group());
	let posture = view.posture.as_str().unwrap_or("stand");
	let (scale, position) = pose(posture);
	let geometry = graph.geometry(box_geometry(1.0, 1.0, 1.0));
	let material = Mat::new("MeshStandardMaterial", "src/proxy-figure.jsx#ProxyFigure", vec![("color", view.tint.clone()), ("roughness", Value::Num(1.0)), ("metalness", Value::Num(0.0)), ("envMapIntensity", Value::Num(0.0))]);
	let mut body = Node::item("Mesh", geometry, vec![material]).shadows(true, true);
	body.scale = scale;
	body.position = position;
	graph.add(root, body);
}
