//! Port of `src/commands/motion.js` (96 lines at 7ce50923), lane pose-domain: the motion and IK commands over the
//! motion domain (one per-character authored-intent owner). Their declarations are text a model reads: built here
//! as the JS builds them, byte for byte (the test below holds them to the JS's JSON).
#![allow(clippy::all)]
use super::domains_motion::{fail, js, Lanes, Motion, PResult, ProtocolError};
use crate::trace::{self, Call, Res, TVal};
use cc_doc::json::Value;
use std::sync::Arc;

/// An action's handler: the arguments in, { affectedIds, summary, output? } out.
pub type Run = Arc<dyn Fn(&mut Motion, &TVal) -> PResult<TVal> + Send + Sync>;
/// An action's availability: Ok, or the reason it is not available (refused as the bus refuses it).
pub type Available = Arc<dyn Fn(&Motion) -> PResult<()> + Send + Sync>;

/// One registered action.
#[derive(Clone)]
pub struct Entry {
	pub declaration: Value,
	pub available: Available,
	pub run: Run,
}

/// The actions this module (and what it registers for others: the timing edits) put on the bus.
#[derive(Clone, Default)]
pub struct Registry {
	pub entries: Vec<(String, Entry)>,
}

impl Registry {
	pub fn register(&mut self, declaration: Value, available: Available, run: Run) {
		let id = declaration.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		self.entries.retain(|(k, _)| *k != id);
		self.entries.push((id, Entry { declaration, available, run }));
	}
	pub fn get(&self, id: &str) -> Option<&Entry> {
		self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e)
	}
}

// ---- the declarations ----

fn o(fields: Vec<(&str, Value)>) -> Value {
	Value::obj(fields)
}
fn s(text: &str) -> Value {
	Value::str(text)
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn strs(list: &[&str]) -> Value {
	Value::Arr(list.iter().map(|x| s(x)).collect())
}
fn id_schema() -> Value {
	o(vec![("type", s("string")), ("minLength", n(1.0))])
}
fn frame_schema() -> Value {
	o(vec![("type", s("integer")), ("minimum", n(0.0))])
}
/// input(properties, required = Object.keys(properties)).
fn input(properties: Vec<(&str, Value)>, required: Option<&[&str]>) -> Value {
	let keys: Vec<&str> = properties.iter().map(|(k, _)| *k).collect();
	let required = required.map(|r| r.to_vec()).unwrap_or(keys);
	o(vec![("type", s("object")), ("properties", o(properties)), ("required", strs(&required)), ("additionalProperties", Value::Bool(false))])
}
/// mutation(id, label, properties, required).
fn mutation(id: &str, label: &str, properties: Vec<(&str, Value)>, required: Option<&[&str]>) -> Value {
	o(vec![("id", s(id)), ("label", s(label)), ("description", s(label)), ("kind", s("mutation")), ("undoDomain", s("motion")), ("input", input(properties, required))])
}
fn vector3() -> Value {
	o(vec![("type", s("array")), ("items", o(vec![("type", s("number"))])), ("minItems", n(3.0)), ("maxItems", n(3.0))])
}
fn range_pin_schema() -> Value {
	let mut pin_id = id_schema();
	pin_id.set("maxLength", n(64.0));
	input(
		vec![
			("id", pin_id),
			("track", o(vec![("type", s("string")), ("enum", strs(&["leftHand", "rightHand", "leftFoot", "rightFoot"]))])),
			("startFrame", frame_schema()),
			("endFrame", frame_schema()),
			("blend", o(vec![("type", s("integer")), ("minimum", n(1.0)), ("maximum", n(240.0))])),
			("reach", o(vec![("type", s("string")), ("enum", strs(&["limb", "body"]))])),
			(
				"target",
				o(vec![(
					"oneOf",
					Value::Arr(vec![
						input(vec![("space", o(vec![("const", s("world"))])), ("position", vector3())], None),
						input(vec![("space", o(vec![("const", s("object"))])), ("objectId", id_schema()), ("local", vector3())], None),
					]),
				)]),
			),
		],
		Some(&["id", "track", "startFrame", "endFrame", "blend", "target"]),
	)
}
fn range_pin_declarations() -> Vec<Value> {
	vec![
		mutation("motion.rangePin.apply", "Apply range pin", vec![("characterId", id_schema()), ("pin", range_pin_schema()), ("replaceExisting", o(vec![("type", s("boolean")), ("default", Value::Bool(false))]))], Some(&["characterId", "pin"])),
		mutation("motion.rangePin.remove", "Remove range pin", vec![("characterId", id_schema()), ("pinId", id_schema())], None),
	]
}
fn tool_declarations() -> Vec<Value> {
	let bones = o(vec![("type", s("object")), ("properties", o(vec![])), ("required", Value::Arr(vec![])), ("additionalProperties", Value::Bool(true))]);
	let pose = o(vec![("type", s("object")), ("properties", o(vec![("bones", bones), ("rootY", o(vec![("type", s("number"))]))])), ("required", strs(&["bones"])), ("additionalProperties", Value::Bool(true))]);
	vec![mutation("ik.applyPose", "Key full-body pose", vec![("characterId", id_schema()), ("frame", frame_schema()), ("pose", pose)], None)]
}
/// motion.set over elementSetSchema('motion'): a collection transaction has no single character target, so every
/// variant's characterId is the null sentinel.
fn edit_declaration(set_input: &Value) -> Value {
	let mut set_input = set_input.clone();
	if let Some(Value::Arr(variants)) = set_input.get_mut("oneOf") {
		for variant in variants.iter_mut() {
			if let Some(props) = variant.get_mut("properties") {
				props.set("characterId", o(vec![("type", s("null")), ("default", Value::Null)]));
			}
		}
	}
	let mut d = mutation("motion.set", "Set take fields", vec![], None);
	d.set("input", set_input);
	d
}
fn move_ik_declaration() -> Value {
	let mut d = mutation("ik.moveKey", "Move IK key", vec![("characterId", id_schema()), ("from", frame_schema()), ("to", frame_schema())], None);
	d.set("exposure", s("ui-only"));
	d
}
fn clear_declaration() -> Value {
	o(vec![
		("id", s("motion.clear")),
		("label", s("Clear motion")),
		("description", s("Clear the character's compiled take and its IK corrections.")),
		("kind", s("mutation")),
		("undoDomain", s("motion")),
		("input", o(vec![("type", s("object")), ("properties", o(vec![("characterId", o(vec![("type", s("string"))]))])), ("required", strs(&["characterId"])), ("additionalProperties", Value::Bool(false))])),
	])
}
const LEGACY_IK: [&str; 3] = ["character.setIkKey", "character.removeIkKey", "character.clearIkKeys"];
const IK: [&str; 3] = ["ik.setKey", "ik.removeKey", "ik.clearKeys"];

/// The legacy IK declarations (studio-actions.js) and their ik.* copies.
fn ik_declarations(studio_action: &dyn Fn(&str) -> Value) -> (Vec<Value>, Vec<Value>) {
	let legacy: Vec<Value> = LEGACY_IK.iter().map(|id| studio_action(id)).collect();
	let ik = legacy.iter().zip(IK).map(|(d, id)| {
		let mut d = d.clone();
		d.set("id", s(id));
		d
	}).collect();
	(legacy, ik)
}

/// `declarations`: [...tools, ...rangePins, ...edits, ...timingDeclarations, ...legacyIk, ...ik, moveIk, clear].
/// The parts other modules own come in: elementSetSchema('motion') (commands/elements.js), the timing declarations
/// (commands/motion-timing.js) and studioActionDeclaration (studio-actions.js).
pub fn declarations(set_input: &Value, timing: &[Value], studio_action: &dyn Fn(&str) -> Value) -> Vec<Value> {
	let (legacy, ik) = ik_declarations(studio_action);
	let mut out = tool_declarations();
	out.extend(range_pin_declarations());
	out.push(edit_declaration(set_input));
	out.extend(timing.iter().cloned());
	out.extend(legacy);
	out.extend(ik);
	out.push(move_ik_declaration());
	out.push(clear_declaration());
	out
}

// ---- the handlers ----

/// characterOf(ports, id) (commands/shared.js): the character's row of the studio state, or STALE_TARGET.
pub fn character_of(m: &Motion, id: &TVal) -> PResult<TVal> {
	let state = m.domain.host.read_studio_state();
	let text = match id {
		TVal::Str(t) => t.clone(),
		TVal::Num(x) => js::num_text(*x),
		TVal::Null => "null".to_string(),
		_ => "undefined".to_string(),
	};
	js::arr(state.get("characters")).iter().find(|c| c.get("id") == id).cloned().ok_or_else(|| ProtocolError::new("STALE_TARGET", format!("Character {text} is not in this scene.")))
}

fn frame_count(m: &Motion) -> f64 {
	m.domain.host.read_studio_state().get("frameCount").num()
}

/// checkPoseBones(bones) (commands/shared.js): a bone outside POSE_BONES is refused by name.
fn check_pose_bones(m: &Motion, bones: &TVal) -> PResult<()> {
	let ids = m.domain.lanes.pose_bone_ids();
	let unknown: Vec<&str> = match bones {
		TVal::Obj(f) => f.iter().map(|(k, _)| k.as_str()).filter(|k| !ids.iter().any(|i| i == k)).collect(),
		_ => Vec::new(),
	};
	if !unknown.is_empty() {
		return fail("INVALID_ARGUMENT", format!("Unknown pose bone {}. Use one of: {}.", unknown.join(", "), ids.join(", ")));
	}
	Ok(())
}

fn done(id: &TVal, summary: &str) -> TVal {
	js::obj(vec![("affectedIds", TVal::Arr(vec![id.clone()])), ("summary", js::s(summary))])
}

fn label_of(d: &Value) -> String {
	d.get("label").and_then(Value::as_str).unwrap_or("").to_string()
}

/// The chain tracks of a key (studio-actions.js STUDIO_IK_CHAIN_TRACKS).
pub const STUDIO_IK_CHAIN_TRACKS: [&str; 4] = ["leftHand", "rightHand", "leftFoot", "rightFoot"];

/// character.setIkKey's checks of its tracks.
fn check_ik_tracks(frame: f64, frame_count: f64, tracks: &TVal) -> PResult<()> {
	if frame >= frame_count {
		return fail("INVALID_RANGE", "IK frame is outside the timeline.");
	}
	let names: Vec<&(String, TVal)> = match tracks {
		TVal::Obj(f) => f.iter().collect(),
		_ => Vec::new(),
	};
	if names.is_empty() {
		return fail("INVALID_ARGUMENT", "Name at least one track.");
	}
	for (track, key) in names {
		let chain = STUDIO_IK_CHAIN_TRACKS.contains(&track.as_str());
		let bones = if chain { 3 } else { 1 };
		if !key.get("q").truthy() && !key.get("p").truthy() {
			return fail("INVALID_ARGUMENT", format!("tracks.{track} needs q or p."));
		}
		if key.get("chainP").truthy() && !chain {
			return fail("INVALID_ARGUMENT", format!("tracks.{track}.chainP is for chain tracks only."));
		}
		for field in ["q", "baseQ", "chainP"] {
			let v = key.get(field);
			if v.truthy() && js::arr(v).len() != bones {
				return fail("INVALID_ARGUMENT", format!("tracks.{track}.{field} needs {bones} entries."));
			}
		}
		let quats = js::arr(key.get("q")).iter().chain(js::arr(key.get("baseQ")));
		for q in quats {
			let h = [q.get("x").num(), q.get("y").num(), q.get("z").num(), q.get("w").num()].iter().fold(0f64, |a, x| a.hypot(*x));
			if h < 1e-6 {
				return fail("INVALID_ARGUMENT", format!("tracks.{track} has a zero-length quaternion."));
			}
		}
	}
	Ok(())
}

/// register(registry, ports): the motion and IK commands over the motion domain (the domain is always mounted here:
/// useMotion made it). The timing edits register through their own module.
pub fn register(registry: &mut Registry, lanes: &dyn Lanes, studio_action: &dyn Fn(&str) -> Value) {
	let mounted: Available = Arc::new(|_| Ok(()));
	for declaration in tool_declarations() {
		let label = label_of(&declaration);
		registry.register(declaration, mounted.clone(), Arc::new(move |m, args| {
			character_of(m, args.get("characterId"))?;
			if args.get("frame").num() >= frame_count(m) {
				return fail("INVALID_RANGE", "IK frame is outside the timeline.");
			}
			let bones = args.get("pose").get("bones");
			check_pose_bones(m, bones)?;
			if let TVal::Obj(f) = bones {
				for (_, angles) in f {
					let ok = matches!(angles, TVal::Arr(a) if a.len() == 3 && a.iter().all(|x| matches!(x, TVal::Num(v) if v.is_finite())));
					if !ok {
						return fail("INVALID_ARGUMENT", "Pose bones require three finite rotation angles.");
					}
				}
			}
			m.domain.key_pose(args.get("characterId").str(), args.get("frame").num(), args.get("pose"))?;
			Ok(done(args.get("characterId"), &label))
		}));
	}
	for declaration in range_pin_declarations() {
		let label = label_of(&declaration);
		let apply = declaration.get("id").and_then(Value::as_str) == Some("motion.rangePin.apply");
		registry.register(declaration, mounted.clone(), Arc::new(move |m, args| {
			character_of(m, args.get("characterId"))?;
			let id = args.get("characterId").str().to_string();
			let output = if apply { Some(m.domain.bake_range_pin(&id, args.get("pin"), args.get("replaceExisting").truthy(), false)?) } else {
				m.domain.remove_pin(&id, args.get("pinId").str())?;
				None
			};
			let mut out = done(args.get("characterId"), &label);
			if let Some(o) = output.filter(|o| o.truthy()) {
				js::set(&mut out, "output", o);
			}
			Ok(out)
		}));
	}
	lanes.register_timing(registry);
	let (legacy, ik) = ik_declarations(studio_action);
	for (index, declaration) in legacy.into_iter().chain(ik).enumerate() {
		let label = label_of(&declaration);
		let kind = index % 3;
		let available: Available = Arc::new(|m: &Motion| {
			let state = m.domain.host.read_studio_state();
			if js::arr(state.get("characters")).is_empty() {
				return fail("TARGET_NOT_READY", "There are no characters in this scene.");
			}
			Ok(())
		});
		registry.register(declaration, available, Arc::new(move |m, args| {
			let character = character_of(m, args.get("characterId"))?;
			let id = args.get("characterId").str().to_string();
			match kind {
				0 => {
					check_ik_tracks(args.get("frame").num(), frame_count(m), args.get("tracks"))?;
					m.set_character_ik_key(&id, args.get("frame").num(), args.get("tracks"))?;
				}
				1 => m.remove_character_ik_key(&id, args.get("frame").num())?,
				_ => {
					m.clear_character_ik_keys(&id)?;
				}
			}
			Ok(done(character.get("id"), &label))
		}));
	}
	let move_ik = move_ik_declaration();
	let move_label = label_of(&move_ik);
	registry.register(move_ik, mounted.clone(), Arc::new(move |m, args| {
		character_of(m, args.get("characterId"))?;
		if args.get("to").num() >= frame_count(m) {
			return fail("INVALID_RANGE", "IK frame is outside the timeline.");
		}
		m.domain.move_key(args.get("characterId").str(), args.get("from").num(), args.get("to").num())?;
		Ok(done(args.get("characterId"), &move_label))
	}));
	registry.register(clear_declaration(), mounted, Arc::new(|m, args| {
		character_of(m, args.get("characterId"))?;
		m.domain.clear(args.get("characterId").str())?;
		Ok(js::obj(vec![("affectedIds", TVal::Arr(vec![args.get("characterId").clone()])), ("summary", js::s("Cleared motion."))]))
	}));
}

/// register(registry, ports) on a recorded call: the actions registered (the JS answers undefined).
pub fn register_traced(_registry: &TVal, _ports: &TVal) -> TVal {
	let mut registry = Registry::default();
	// studioActionDeclaration is the page's (studio-actions.js): its declarations are not part of the trace
	register(&mut registry, &super::domains_motion::CrateLanes, &|id| o(vec![("id", s(id))]));
	// registerElementSet (commands/elements.js, motion.set) is the page's: answered from the recording
	let _ = trace::answer("commands/elements.js#registerElementSet");
	TVal::Undef
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("register", |c: &mut Call| -> Res<TVal> { Ok(register_traced(c.arg(0), c.arg(1))) })];
