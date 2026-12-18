//! One imported character instance. The compiler owns skeleton adaptation and
//! forward kinematics. Drawing only needs the file's joints in their local spaces.
use super::character_playback::Take;
use super::sh_assets::{geometry_of, loaded_model, Shared, MESH_PROGRAM};
use super::stage_characters::View;
use super::three_object::{self as t, Graph, Mat, Node, M4, Q, V3};
use cc_doc::{math, Value};
use cc_shape::sh_assets::{Kind, Model};
use std::{cell::Cell, collections::HashMap, rc::Rc};

pub struct Pose {
	pub top: usize,
	pub canonical: M4,
	pub joints: Vec<(String, V3, Q)>,
}

pub trait Player {
	fn sample(&self, clip: Option<&Take>, frame: f64) -> Pose;
}

type Prepare = fn(&Value) -> Option<Rc<dyn Player>>;
type Names = fn(&str) -> Option<Vec<String>>;
thread_local! {
	static NAMES: Cell<Option<Names>> = const { Cell::new(None) };
	static PREPARE: Cell<Option<Prepare>> = const { Cell::new(None) };
}

pub(super) fn names(model: &str) -> Option<Vec<String>> {
	NAMES.with(Cell::get)?(model)
}

pub fn bind(prepare: Prepare, names: Names) {
	NAMES.with(|slot| slot.set(Some(names)));
	PREPARE.with(|slot| slot.set(Some(prepare)));
}

pub(super) fn prepare(entry: &Value) -> Option<Rc<dyn Player>> {
	entry.get("rigImport")?;
	PREPARE.with(Cell::get)?(entry)
}

pub struct Frame {
	model: Shared<Model>,
	worlds: Vec<M4>,
	joints: Vec<(usize, Q)>,
}

fn placement(view: &View) -> M4 {
	let q = t::q_from_euler([0.0, view.rot * math::PI / 180.0, 0.0], t::Order::Xyz);
	t::compose(view.position, q, [view.scale; 3])
}

impl Frame {
	pub(super) fn new(entry: &Value, player: &dyn Player, clip: Option<&Take>, frame: f64) -> Option<Self> {
		let model = loaded_model(entry.get("rigImport")?.get("assetId")?.as_str()?)?;
		let pose = player.sample(clip, frame);
		let order = model.traverse();
		let mut first = HashMap::new();
		for &i in &order {
			first.entry(model.nodes[i].name.as_str()).or_insert(i);
		}
		// Map the top joint's parent space to metres. An armature may itself
		// sit under transformed parents, so cancel their *bind* transforms.
		let top = *first.get(pose.joints.get(pose.top)?.0.as_str())?;
		let parent = model.nodes[top].parent?;
		let mut worlds = model.worlds(&model.nodes[0].local);
		let root = t::mul(&pose.canonical, &t::invert(&worlds[parent]));
		let mut locals: Vec<_> = model.nodes.iter().map(|n| n.local).collect();
		let mut joints = Vec::new();
		for (name, pos, q) in pose.joints {
			let Some(&i) = first.get(name.as_str()) else { continue };
			// Keep a file's local scaling when replacing its rotation and offset.
			let (_, _, scale) = t::decompose(&locals[i]);
			locals[i] = t::compose(pos, q, scale);
			joints.push((i, q));
		}
		for i in order {
			let above = model.nodes[i].parent.map_or(&root, |p| &worlds[p]);
			worlds[i] = t::mul(above, &locals[i]);
		}
		Some(Self { model, worlds, joints })
	}

	pub(super) fn bones(&self, view: &View, carrier: &M4) -> Value {
		let group = t::mul(carrier, &placement(view));
		let numbers = |n: &[f64]| Value::Arr(n.iter().copied().map(Value::Num).collect());
		Value::Obj(self.joints.iter().map(|(i, q)| {
			let world = t::mul(&group, &self.worlds[*i]);
			let name = self.model.nodes[*i].name.clone();
			(name, Value::obj(vec![("position", numbers(&world[12..15])), ("quaternion", numbers(q))]))
		}).collect())
	}

	pub(super) fn add(&self, graph: &mut Graph, carrier: usize, view: &View) {
		let mut group = Node::group();
		group.matrix = Some(placement(view));
		group.user.push(("characterPick".into(), Value::str(view.pick_id.clone())));
		let root = graph.add(carrier, group);
		let tint = view.tint.as_str().and_then(t::color_style).unwrap_or([1.0; 3]);
		let color = Value::Arr(tint.map(|v| Value::Num(v * 0.9)).into());
		for i in self.model.traverse() {
			let n = &self.model.nodes[i];
			if !matches!(n.kind, Kind::Mesh | Kind::SkinnedMesh) || n.geometry.is_none() { continue; }
			let mut geometry = geometry_of(&self.model, i, Some(&self.worlds));
			// All primitives of this character wear one clay tint, including
			// material groups with different indices in the original file.
			geometry.groups.clear();
			let clay = Mat::new("MeshStandardMaterial", MESH_PROGRAM, vec![
				("color", color.clone()), ("roughness", Value::Num(0.66)), ("metalness", Value::Num(0.0)),
				("envMapIntensity", Value::Num(0.35)), ("flatShading", Value::Bool(geometry.normal.is_empty())),
			]);
			let mut node = Node::item(n.kind.draw_name().unwrap(), graph.geometry(geometry), vec![clay]).shadows(true, true);
			node.name = n.name.clone();
			node.matrix = Some(self.worlds[i]);
			graph.add(root, node);
		}
	}
}
