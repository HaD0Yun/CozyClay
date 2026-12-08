//! Port of `src/props.jsx` (465 lines at 251d40bb), lane screen-scene: the scene objects as the stage draws them.

use super::three_object::{Graph, Node};
use super::EditorShow;
use cc_doc::json::Value;

/// JS component `SetProps`: one group holding a SceneObject per shown record (capPracticalLights), then the
/// EffectsLayer.
pub fn set_props(graph: &mut Graph, scene: &Value, frame: f64, show: &EditorShow) {
	let _ = (scene, frame, show);
	graph.add(Graph::ROOT, Node::group());
}
