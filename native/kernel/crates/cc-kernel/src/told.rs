//! What a motion ask is answered with, inside the kernel (crate cc-told, the port of the motion tool's answer text, and
//! crate cc-motion, the motion engine; native/kernel/PORT-told.md): the motion writer's tool (`compile.*`, one tool per
//! writer session, its answers the writer reads) and the answer of a human project's motion ask (`answer`: the writer's
//! scene and request, the install, the fit, the contact gaps on the meshes the shape maker builds, the facts, and the
//! kernel's own `fulfil`). The host keeps only the writer's model session: it runs the session with the request this
//! file gives it, its tool calls answered by `compile.call`, and hands its record back.
//!
//!   compile.open { options }        -> { tool, clipFile, outDir, state }   createCompileTool(options) of the JS tool
//!   compile.call { tool, args }     -> { answer, state }                   one call of the tool (its answer, images
//!                                                                           as { data, mimeType })
//!   compile.prepare { tool }        -> { state }                           the kept motion's baseline, ahead
//!   compile.shapes { tool, shapes } -> { state }                           setShapes(shapes)
//!   compile.close { tool }          -> { closed }
//!   (a tool that throws answers { thrown: <its words> })
//!   answer { words, figure, env?, memoryKey?, writer? } (on a session)
//!       -> { answered: [{ ask, answer, run }], writer?: { ask, name, args }, error? }
//!     The motion asks the session holds as asked, oldest first, as the JS fulfilAsks answered them: each answered with
//!     the kernel's `fulfil`. An ask whose writer has not run ends the call with `writer`: the arguments the host runs
//!     the writer's session with (pi/harness.mjs runScene). The host then calls `answer` again with `writer { ask, name,
//!     result }` (result: what runScene answered; a clip named by its file is read here), and that ask is answered
//!     (its steps before the writer are made again on the same document, and give the same request). `error`: what
//!     stopped the asks after the answered ones (they stay asked). `withFulfil: true` adds to each answered row the
//!     `fulfil` the kernel wrote (ask, ops, result), for a measure.
//!
//! Values cross as cc-motion's JS values (`cc_motion::js`), written in the forms of native/kernel/tools/oracle/
//! js-value.mjs where JSON has no word for them.
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_motion::js::{self, JsVal};
use cc_motion::types::Thrown;
use cc_shape::group::{try_build_sculpt_group_flat_with, GroupMesh, GroupSteps};
use cc_told::agent::human_kernel_motion::{fulfil_asks_v, Kernel as AskKernel, WRITER_PENDING};
use cc_told::agent::motion_run::name_next;
use cc_told::pi::compile_tool::CompileTool;
use cc_told::studio::first_hit::{apply_m4, compose, decompose, invert, mul, IDENTITY, M4};
use cc_told::studio::scene::jsx::{truthy, JsErr};
use cc_told::types::{Drawn, Writer};

use crate::Session;

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}
/// A JSON value as a JS value.
pub fn to_js(v: &Value) -> JsVal {
	js::from_json(v, &|_, _, _| Vec::new())
}
/// A JS value as JSON (js-value.mjs forms where JSON has no word).
pub fn to_value(v: &JsVal) -> Value {
	js::to_json(v)
}
fn thrown_text(t: Thrown) -> String {
	match t {
		Thrown::Refusal(m) | Thrown::Other(m) => m,
	}
}
fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
	p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_else(|| "a panic".into())
}

// ---- the writer's motion tool ----

/// The writer sessions' tools by name.
#[derive(Default)]
pub struct Tools {
	tools: BTreeMap<String, CompileTool>,
	next: u64,
}

/// A tool that threw: answered `{ thrown }` with its words (the JS tool's throw, which the host's harness tells as its
/// own error), not as a kernel error.
fn tool_error(message: String) -> Value {
	Value::obj(vec![("thrown", Value::str(message))])
}

impl Tools {
	pub fn handle(&mut self, method: &str, params: &Value) -> KernelResult<Value> {
		if method == "compile.open" {
			let options = params.get("options").filter(|v| matches!(v, Value::Obj(_))).ok_or_else(|| invalid("\"options\" are the tool's options (name, outDir, variant, off, bodies, figure, kept, shapes, partsSaid)", "$.params.options"))?;
			let opts = to_js(options);
			let tool = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| CompileTool::new(&opts))) {
				Ok(Ok(t)) => t,
				Ok(Err(e)) => return Ok(tool_error(thrown_text(e))),
				Err(p) => return Ok(tool_error(panic_text(p))),
			};
			self.next += 1;
			let name = match params.get("tool").and_then(Value::as_str) {
				Some(n) => n.to_string(),
				None => format!("tool-{}", self.next),
			};
			let out = Value::obj(vec![("tool", Value::str(name.clone())), ("clipFile", Value::str(tool.clip_file.to_string_lossy().to_string())), ("outDir", Value::str(tool.out_dir.to_string_lossy().to_string())), ("state", to_value(&tool.state()))]);
			self.tools.insert(name, tool);
			return Ok(out);
		}
		let name = params.get("tool").and_then(Value::as_str).ok_or_else(|| invalid("\"tool\" names the tool compile.open made", "$.params.tool"))?.to_string();
		if method == "compile.close" {
			return self.tools.remove(&name).map(|_| Value::obj(vec![("closed", Value::str(name.clone()))])).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no tool {name}")));
		}
		let tool = self.tools.get_mut(&name).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no tool {name}")))?;
		match method {
			"compile.call" => {
				let args = to_js(params.get("args").unwrap_or(&Value::Obj(vec![])));
				let answer = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tool.call(&args))) {
					Ok(Ok(r)) => r,
					Ok(Err(e)) => return Ok(tool_error(thrown_text(e))),
					Err(p) => return Ok(tool_error(panic_text(p))),
				};
				Ok(Value::obj(vec![("answer", to_value(&answer)), ("state", to_value(&tool.state()))]))
			}
			"compile.prepare" => {
				match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tool.prepare())) {
					Ok(Ok(())) => {}
					Ok(Err(e)) => return Ok(tool_error(thrown_text(e))),
					Err(p) => return Ok(tool_error(panic_text(p))),
				}
				Ok(Value::obj(vec![("state", to_value(&tool.state()))]))
			}
			"compile.shapes" => {
				tool.set_shapes(&to_js(params.get("shapes").unwrap_or(&Value::Null)));
				Ok(Value::obj(vec![("state", to_value(&tool.state()))]))
			}
			_ => Err(invalid(&format!("unknown method {method}"), "$.method")),
		}
	}
}

// ---- what the Studio draws of an object: the shape maker's meshes ----

/// The material the install's measures give a sculpt (a plain material: nothing transmits light).
fn no_transmission(_: &Value) -> f64 {
	0.0
}

thread_local! {
	/// The sculpt groups built, by recipe text (the install measures the same objects at every describe).
	static GROUPS: RefCell<HashMap<String, Option<std::rc::Rc<Vec<GroupMesh>>>>> = RefCell::new(HashMap::new());
	/// The drawn parts measured, by recipe and scale (human-kernel-install.mjs `measured`).
	static PARTS: RefCell<HashMap<String, Option<JsVal>>> = RefCell::new(HashMap::new());
}

/// buildSculptGroup(recipe, { materialFor }) of the install's measures (a flat material), or None where it throws.
fn sculpt_group(recipe: &JsVal) -> Option<std::rc::Rc<Vec<GroupMesh>>> {
	let recipe = to_value(recipe);
	let key = recipe.to_json();
	if let Some(g) = GROUPS.with(|c| c.borrow().get(&key).cloned()) {
		return g;
	}
	let parts = cc_shape::recipe::expand_sculpt_parts(&recipe);
	let steps = GroupSteps::crate_steps(&no_transmission);
	let mut warn = Vec::new();
	let built = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| try_build_sculpt_group_flat_with(&parts, &steps, &mut warn))) {
		Ok(Ok(meshes)) => Some(std::rc::Rc::new(meshes)),
		_ => None,
	};
	GROUPS.with(|c| {
		let mut c = c.borrow_mut();
		if c.len() >= 512 {
			c.clear();
		}
		c.insert(key, built.clone());
	});
	built
}

fn scale_of(row: &JsVal) -> [f64; 3] {
	let k = |name: &str| row.get(name).num().unwrap_or(1.0);
	[k("scaleX"), k("scaleY"), k("scaleZ")]
}
fn nums(v: &[f64]) -> JsVal {
	JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect())
}
fn obj(fields: Vec<(&str, JsVal)>) -> JsVal {
	JsVal::object(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// One mesh of the group as tops.js reads it (studio/tops.rs node form).
fn mesh_node(m: &GroupMesh) -> JsVal {
	let g = &m.geometry;
	let position = g.attribute("position").map(|a| nums(&a.array.iter().map(|x| *x as f64).collect::<Vec<_>>())).unwrap_or(JsVal::Null);
	let index = g.index.as_ref().map(|i| nums(&i.iter().map(|x| *x as f64).collect::<Vec<_>>())).unwrap_or(JsVal::Null);
	let groups = JsVal::array(g.groups.iter().map(|gr| obj(vec![("start", JsVal::Num(gr.start as f64)), ("count", JsVal::Num(gr.count as f64)), ("materialIndex", JsVal::Num(gr.material_index as f64))])).collect());
	let range = obj(vec![("start", JsVal::Num(g.draw_range.0 as f64)), ("count", g.draw_range.1.map(|c| JsVal::Num(c as f64)).unwrap_or(JsVal::Null))]);
	obj(vec![
		("isMesh", JsVal::Bool(true)),
		("isInstancedMesh", JsVal::Bool(m.instanced)),
		("visible", JsVal::Bool(true)),
		("layers", JsVal::Num(1.0)),
		("position", nums(&m.position)),
		("quaternion", nums(&m.quaternion)),
		("scale", nums(&m.scale)),
		("name", JsVal::Str(m.name.clone())),
		("sculptPart", JsVal::Str(m.name.clone())),
		("children", JsVal::array(vec![])),
		("geometry", obj(vec![("position", position), ("index", index), ("drawRange", range), ("groups", groups), ("boundingBox", JsVal::Null), ("boundingSphere", JsVal::Null)])),
		("material", JsVal::Num(0.0)),
	])
}
/// The object's group as tops.js reads it: the root scaled as the object is, holding the sculpt group.
fn object_tree(meshes: &[GroupMesh], scale: [f64; 3]) -> JsVal {
	let group = obj(vec![("visible", JsVal::Bool(true)), ("position", nums(&[0.0; 3])), ("quaternion", nums(&[0.0, 0.0, 0.0, 1.0])), ("scale", nums(&[1.0; 3])), ("children", JsVal::array(meshes.iter().map(mesh_node).collect()))]);
	obj(vec![("visible", JsVal::Bool(true)), ("position", nums(&[0.0; 3])), ("quaternion", nums(&[0.0, 0.0, 0.0, 1.0])), ("scale", nums(&scale)), ("children", JsVal::array(vec![group]))])
}

/// The Drawn seam of crate cc-told answered by the shape maker (crate cc-shape): the meshes the Studio builds of a
/// sculpt's recipe, as bin/agent/human-kernel-install.mjs built them with the Studio's three.js functions.
pub struct ShapeDrawn;

impl Drawn for ShapeDrawn {
	/// drawnParts(row): tops.js objectParts over the group of the row's recipe under its scale.
	fn parts(&self, row: &JsVal) -> Option<JsVal> {
		let recipe = row.get("recipe");
		let scale = scale_of(row);
		let key = format!("{}{:?}", to_value(recipe).to_json(), scale);
		if let Some(p) = PARTS.with(|c| c.borrow().get(&key).cloned()) {
			return p;
		}
		let parts = sculpt_group(recipe).and_then(|meshes| {
			let tree = object_tree(&meshes, scale);
			match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cc_told::studio::tops::object_parts(&tree, &JsVal::Undef))) {
				Ok(Ok(p)) if p.arr().is_some_and(|l| !l.is_empty()) => Some(p),
				_ => None,
			}
		});
		PARTS.with(|c| {
			let mut c = c.borrow_mut();
			if c.len() >= 512 {
				c.clear();
			}
			c.insert(key, parts.clone());
		});
		parts
	}
	/// gaps.js partsOf over drawnGroups: each drawn mesh of a shown sculpt (and each instance of an instanced one), its
	/// triangles in the object's own frame (its place and turn left out, its scale kept), as float32.
	fn soups(&self, objects: &JsVal) -> Vec<(String, Vec<Vec<f32>>)> {
		let mut out = Vec::new();
		for row in objects.arr().unwrap_or(&[]) {
			let Some(id) = row.get("id").str().filter(|x| !x.is_empty()) else { continue };
			if row.get("renderer").str() != Some("sculpt") || truthy(row.get("hidden")) {
				continue;
			}
			if !row.get("recipe").get("parts").arr().is_some_and(|l| !l.is_empty()) {
				continue;
			}
			let Some(meshes) = sculpt_group(row.get("recipe")) else { continue };
			// updateWorldMatrix of the object's group inside drawnGroups' root (both composed as three.js composes)
			let outer = compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
			let world = mul(&outer, &compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], scale_of(row)));
			let (place, turn, _) = decompose(&world);
			let to_own = invert(&compose(place, turn, [1.0, 1.0, 1.0]));
			let sculpt = mul(&world, &compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]));
			let mut soups = Vec::new();
			for m in meshes.iter() {
				let Some(pos) = m.geometry.attribute("position") else { continue };
				let mesh_world = mul(&sculpt, &compose(m.position, m.quaternion, m.scale));
				let base = mul(&to_own, &mesh_world);
				let tri: Vec<[f64; 3]> = match &m.geometry.index {
					Some(index) => index.iter().map(|&i| { let k = i as usize * pos.size; [pos.array[k] as f64, pos.array[k + 1] as f64, pos.array[k + 2] as f64] }).collect(),
					None => pos.array.chunks_exact(pos.size).map(|c| [c[0] as f64, c[1] as f64, c[2] as f64]).collect(),
				};
				let mut one = |mm: &M4| {
					let mut soup = Vec::with_capacity(tri.len() * 3);
					for p in &tri {
						let q = apply_m4(*p, mm);
						soup.extend([q[0] as f32, q[1] as f32, q[2] as f32]);
					}
					soups.push(soup);
				};
				match (&m.instances, m.instanced) {
					(Some(inst), true) => {
						for k in 0..inst.count {
							let mut im = IDENTITY;
							for (j, v) in inst.matrix[k * 16..k * 16 + 16].iter().enumerate() {
								im[j] = *v as f64;
							}
							one(&mul(&base, &im));
						}
					}
					_ => one(&base),
				}
			}
			out.push((id.to_string(), soups));
		}
		out
	}
}

// ---- the answer of a motion ask ----

/// The cc-told Kernel over the session in hand: asks, doc and fulfil answered by the session itself. Records each
/// fulfil's result (whether it installed, the run's name, why not).
struct Here<'a> {
	session: &'a mut Session,
	results: Vec<JsVal>,
}
impl AskKernel for Here<'_> {
	fn call(&mut self, method: &str, _session: &str, params: &JsVal) -> Result<JsVal, JsErr> {
		let value = to_value(params);
		match self.session.call(method, &value) {
			Ok(v) => {
				if method == "fulfil" {
					self.results.push(params.clone());
				}
				Ok(to_js(&v))
			}
			Err(e) => Err(JsErr { code: Some(e.code.as_str().to_string()), message: e.message.clone() }),
		}
	}
}

/// The writer of one ask: the record the host's session answered, or, when none was handed, the arguments it is to
/// run with (the ask then ends with WRITER_PENDING).
struct HostWriter {
	result: Option<JsVal>,
	asked: Option<JsVal>,
}
/// A clip named by its file (the tool's clip file) read as the JS readClip reads it.
fn clip_at(v: &JsVal) -> Result<JsVal, Thrown> {
	match v.str() {
		Some(path) => {
			let text = std::fs::read_to_string(path).map_err(|e| Thrown::Other(format!("cannot read the clip {path}: {e}")))?;
			js::parse(&text).map_err(Thrown::Other)
		}
		None => Ok(v.clone()),
	}
}
fn set(v: &mut JsVal, key: &str, value: JsVal) {
	if let JsVal::Obj(fields) = v {
		let mut list: Vec<(String, JsVal)> = fields.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
		match list.iter_mut().find(|(k, _)| k == key) {
			Some(e) => e.1 = value,
			None => list.push((key.to_string(), value)),
		}
		*v = JsVal::object(list);
	}
}
impl Writer for HostWriter {
	fn run(&mut self, args: &JsVal) -> cc_motion::types::Res<JsVal> {
		let Some(mut r) = self.result.take() else {
			self.asked = Some(args.clone());
			return Err(Thrown::Other(WRITER_PENDING.to_string()));
		};
		if let Some(m) = r.get("error").get("message").str() {
			return Err(Thrown::Other(m.to_string()));
		}
		let fin = r.get("final").clone();
		if matches!(fin, JsVal::Obj(_)) {
			let mut f = fin.clone();
			set(&mut f, "clip", clip_at(fin.get("clip"))?);
			set(&mut r, "final", f);
		}
		if let Some(list) = r.get("compiled").arr() {
			let mut out = Vec::with_capacity(list.len());
			for c in list {
				let mut c2 = c.clone();
				if c.get("clip").str().is_some() && !truthy(c.get("placed")) {
					set(&mut c2, "clip", clip_at(c.get("clip"))?);
				}
				out.push(c2);
			}
			set(&mut r, "compiled", JsVal::array(out));
		}
		Ok(r)
	}
}

/// `answer { words, figure, env?, memoryKey?, writer? }` on `session` (named `name`).
pub fn answer(session: &mut Session, name: &str, params: &Value) -> KernelResult<Value> {
	let words = to_js(params.get("words").unwrap_or(&Value::Null));
	let figure = to_js(params.get("figure").unwrap_or(&Value::Null));
	let env = match params.get("env") {
		None | Some(Value::Null) => JsVal::object(vec![]),
		Some(v @ Value::Obj(_)) => to_js(v),
		Some(_) => return Err(invalid("\"env\" is an object of the environment's COZYCLAY_ and LOWVIS_ switches", "$.params.env")),
	};
	let with_fulfil = params.get("withFulfil").and_then(Value::as_bool) == Some(true);
	let memory_key = params.get("memoryKey").and_then(Value::as_str).map(String::from);
	let waiting: Vec<String> = match session.call("asks", &Value::obj(vec![("status", Value::str("asked"))]))?.get("asks") {
		Some(Value::Arr(list)) => list.iter().filter_map(|a| a.get("id").and_then(Value::as_str).map(String::from)).collect(),
		_ => vec![],
	};
	let mut writer = HostWriter { result: None, asked: None };
	match params.get("writer") {
		None | Some(Value::Null) => {}
		Some(w) => {
			let ask = w.get("ask").and_then(Value::as_str).ok_or_else(|| invalid("\"writer.ask\" names the ask the writer ran for", "$.params.writer.ask"))?;
			if waiting.first().map(String::as_str) != Some(ask) {
				return Err(invalid(&format!("the writer ran for {ask}, but the oldest ask waiting is {}", waiting.first().map(String::as_str).unwrap_or("none")), "$.params.writer.ask"));
			}
			let result = w.get("result").filter(|v| matches!(v, Value::Obj(_))).ok_or_else(|| invalid("\"writer.result\" is what the writer's session answered", "$.params.writer.result"))?;
			writer.result = Some(to_js(result));
			name_next(w.get("name").and_then(Value::as_str).map(String::from));
		}
	}
	let mut here = Here { session, results: Vec::new() };
	let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fulfil_asks_v(&mut here, name, &words, &figure, &env, &mut writer, memory_key.as_deref(), &ShapeDrawn, &|_| {})));
	name_next(None);
	let (answered, stop) = match run {
		Ok(Ok(list)) => (list, None),
		Ok(Err((e, list))) => (list, Some(e)),
		Err(p) => (vec![], Some(JsErr::coded("INTERNAL", panic_text(p)))),
	};
	let rows: Vec<Value> = answered
		.iter()
		.enumerate()
		.map(|(i, (ask, ans))| {
			let sent = here.results.get(i).cloned().unwrap_or(JsVal::Null);
			let r = sent.get("result").clone();
			let mut run = vec![("installed", Value::Bool(r.get("installed").bool() == Some(true)))];
			if let Some(n) = r.get("name").str() {
				run.push(("name", Value::str(n)));
			}
			if let Some(t) = r.get("notInstalled").str() {
				run.push(("notInstalled", Value::str(t)));
			}
			let mut row = vec![("ask", to_value(ask)), ("answer", to_value(ans)), ("run", Value::obj(run))];
			if with_fulfil {
				row.push(("fulfil", to_value(&sent)));
			}
			Value::obj(row)
		})
		.collect();
	let mut out = vec![("answered", Value::Arr(rows))];
	match stop {
		Some(e) if e.message == WRITER_PENDING => {
			let ask = waiting.get(answered.len()).cloned().unwrap_or_default();
			let args = writer.asked.unwrap_or(JsVal::Null);
			out.push(("writer", Value::obj(vec![("ask", Value::str(ask)), ("name", to_value(args.get("name"))), ("args", to_value(&args))])));
		}
		Some(e) => out.push(("error", Value::obj(vec![("code", e.code.map(Value::str).unwrap_or(Value::Null)), ("message", Value::str(e.message))]))),
		None => {}
	}
	Ok(Value::obj(out))
}

// ---- the motion writer's plain reads, no session (`told.*`) ----
//
// What the Studio's motion run (bin/agent/motion-run.mjs, motion-refit.mjs, motion-engine.mjs, motion-left.mjs) asks
// of the motion tool's code outside a tool: each the cc-told port of the JS function it names, its answer in the shape
// the JS returned.
//   told.off {}                     -> { off: [names] }    OFF of src/lowvis/pi/prompt.mjs: the engine steps a run can switch off
//   told.hasMissingLine { text }    -> { has: bool }       hasMissingLine of placed.mjs: the text has a line "Missing: ..."
//   told.sceneShapes { scene }      -> { shapes }          sceneShapes of shapes.mjs: the shapes a compiled scene's props carry
// What the motion writer's session (src/lowvis/pi/harness.mjs) reads to build its prompt and its record:
//   told.variants {}                -> { variants: [names] }                       VARIANTS of prompt.mjs
//   told.prompt { variant, off, body, look, assist }
//                                   -> { text, sections, features }                systemPrompt, sectionsOf and features of
//                                      prompt.mjs (assist: the balance assist is on, LOWVIS_BALANCE_ASSIST=1, as the engine reads it)
//   told.manualParts { scene, spec, bodies, variant, off }
//                                   -> { names, lines }                            partsUsed (with the variant's features)
//                                      and partLines of manual-parts.mjs: the manual's parts a scene and spec have, and their told lines
//   told.manualPart { name, variant, off } -> { text }                           manualPart of prompt.mjs: one part's detail, or null
//   told.fieldsOf { words, reported, text } -> the fields                         fieldsOf of placed.mjs
//   told.shapedIds { shapes }       -> { ids }                                     shapedIds of shapes.mjs
// What the Studio agent's motion door reads of a compiled clip (bin/agent/motion-facts.mjs, motion-sides.mjs; values in
// the kernel's tagged JSON, typed arrays as { "$": "f32", v }):
//   told.factsOf { clip, spec, told?, ids? } -> the facts                         cc-told agent/motion_facts.rs factsOf
//   told.sidesOf { clip, prop, rows } -> { sides }                                agent/motion_sides.rs sidesOf
//   told.sideLine { label, sides }  -> { line }                                    sideLine
//   told.travelsOf { clip }         -> { travels }                                 travelsOf
// For hosts and tests that need a clip without a writer's tool:
//   told.clip { spec, scene }       -> { clip }                                    the engine's clip of a spec in a scene
//                                      (spec.demo its name), as the motion tool writes it (serializeClip); the engine's words thrown

/// One `told.*` read (above).
pub fn plain(method: &str, params: &Value) -> KernelResult<Value> {
	let thrown = |e: Thrown| KernelError::new(ErrorCode::InvalidArgument, thrown_text(e));
	match method {
		"told.off" => Ok(Value::obj(vec![("off", Value::Arr(cc_told::pi::prompt::OFF.iter().map(|k| Value::str(*k)).collect()))])),
		"told.hasMissingLine" => {
			let text = to_js(params.get("text").unwrap_or(&Value::Null));
			let has = cc_told::pi::placed::has_missing_line(&text).map_err(thrown)?;
			Ok(Value::obj(vec![("has", Value::Bool(matches!(has, JsVal::Bool(true))))]))
		}
		"told.sceneShapes" => {
			let scene = to_js(params.get("scene").unwrap_or(&Value::Null));
			Ok(Value::obj(vec![("shapes", to_value(&cc_told::pi::shapes::scene_shapes(&scene).map_err(thrown)?))]))
		}
		"told.variants" => Ok(Value::obj(vec![("variants", Value::Arr(cc_told::pi::prompt::variants().iter().map(|k| Value::str(*k)).collect()))])),
		"told.prompt" => {
			let arg = |k: &str| to_js(params.get(k).unwrap_or(&Value::Null));
			let undef = |k: &str| match params.get(k) { None | Some(Value::Null) => JsVal::Undef, Some(v) => to_js(v) };
			let (variant, off) = (undef("variant"), undef("off"));
			let assist = matches!(params.get("assist"), Some(Value::Bool(true)));
			let features = cc_told::pi::prompt::features(&variant, &off).map_err(thrown)?;
			let text = cc_told::pi::prompt::system_prompt(&variant, &off, &undef("body"), &arg("look"), assist).map_err(thrown)?;
			let sections = Value::obj(cc_told::pi::prompt::sections_of(&text).into_iter().map(|(k, n)| (k, Value::Num(n as f64))).collect());
			Ok(Value::obj(vec![("text", Value::str(text)), ("sections", sections), ("features", to_value(&features))]))
		}
		"told.manualParts" => {
			let arg = |k: &str| to_js(params.get(k).unwrap_or(&Value::Null));
			let undef = |k: &str| match params.get(k) { None | Some(Value::Null) => JsVal::Undef, Some(v) => to_js(v) };
			let (variant, off) = (undef("variant"), undef("off"));
			let feature = cc_told::pi::prompt::features(&variant, &off).map_err(thrown)?;
			let bodies = match params.get("bodies") { None | Some(Value::Null) => JsVal::object(vec![]), Some(v) => to_js(v) };
			let names = cc_told::pi::manual_parts::parts_used_r(&arg("scene"), &arg("spec"), &bodies, &feature);
			let lines = cc_told::pi::manual_parts::part_lines_r(&names, &variant, &off).map_err(thrown)?;
			Ok(Value::obj(vec![("names", Value::Arr(names.into_iter().map(Value::str).collect())), ("lines", Value::Arr(lines.into_iter().map(Value::str).collect()))]))
		}
		"told.manualPart" => {
			let undef = |k: &str| match params.get(k) { None | Some(Value::Null) => JsVal::Undef, Some(v) => to_js(v) };
			let text = cc_told::pi::prompt::manual_part(&to_js(params.get("name").unwrap_or(&Value::Null)), &undef("variant"), &undef("off")).map_err(thrown)?;
			Ok(Value::obj(vec![("text", to_value(&text))]))
		}
		"told.fieldsOf" => {
			let arg = |k: &str| to_js(params.get(k).unwrap_or(&Value::Null));
			Ok(to_value(&cc_told::pi::placed::fields_of(&arg("words"), &arg("reported"), &arg("text")).map_err(thrown)?))
		}
		"told.shapedIds" => {
			let shapes = to_js(params.get("shapes").unwrap_or(&Value::Null));
			Ok(Value::obj(vec![("ids", Value::Arr(cc_told::pi::shapes::shaped_ids_r(&shapes).into_iter().map(Value::str).collect()))]))
		}
		"told.factsOf" => Ok(to_value(&cc_told::agent::motion_facts::facts_of(&to_js(params)).map_err(thrown)?)),
		"told.sidesOf" => {
			let arg = |k: &str| to_js(params.get(k).unwrap_or(&Value::Null));
			Ok(Value::obj(vec![("sides", to_value(&cc_told::agent::motion_sides::sides_of(&arg("clip"), &arg("prop"), &arg("rows")).map_err(thrown)?))]))
		}
		"told.sideLine" => {
			let arg = |k: &str| to_js(params.get(k).unwrap_or(&Value::Null));
			Ok(Value::obj(vec![("line", to_value(&cc_told::agent::motion_sides::side_line(&arg("label"), &arg("sides")).map_err(thrown)?))]))
		}
		"told.travelsOf" => {
			let clip = to_js(params.get("clip").unwrap_or(&Value::Null));
			Ok(Value::obj(vec![("travels", to_value(&cc_told::agent::motion_sides::travels_of(&clip).map_err(thrown)?))]))
		}
		"told.clip" => {
			use cc_motion::js::FromJs;
			// the engine's build alone (no clock: the WASM module has none), its clip written as the motion tool writes it
			let mut spec = to_js(params.get("spec").unwrap_or(&Value::Null));
			let scene = to_js(params.get("scene").unwrap_or(&Value::Null));
			if let JsVal::Obj(fields) = &mut spec {
				if !fields.iter().any(|(k, v)| k == "demo" && matches!(v, JsVal::Str(_))) {
					fields.retain(|(k, _)| k != "demo");
					fields.push(("demo".into(), JsVal::Str("x".into())));
				}
			}
			let built = std::panic::catch_unwind(|| cc_motion::m::engine::build_clip(&cc_motion::types::Spec::from_js(&spec), &cc_motion::types::Def::from_js(&scene)));
			match built {
				Ok(Ok(b)) => Ok(Value::obj(vec![("clip", cc_doc::json::parse(&cc_told::pi::offender::serialize_clip(&b.clip, &b.clip.stats))?)])),
				Ok(Err(e)) => Err(KernelError::new(ErrorCode::InvalidArgument, thrown_text(e))),
				Err(p) => Err(KernelError::new(ErrorCode::InvalidArgument, panic_text(p))),
			}
		}
		_ => Err(invalid(&format!("unknown method {method}"), "$.method")),
	}
}

#[cfg(test)]
mod plain_tests {
	use super::*;

	fn json(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}

	#[test]
	fn off_names_the_steps() {
		assert_eq!(plain("told.off", &Value::Null).unwrap().to_json(), r#"{"off":["pace","turn","tops","body","balance","inside","kinds"]}"#);
	}

	#[test]
	fn missing_line_as_the_js_reads_it() {
		let has = |t: &str| plain("told.hasMissingLine", &json(t)).unwrap().to_json();
		assert_eq!(has(r#"{"text":"Done.\nMissing: the fingers"}"#), r#"{"has":true}"#);
		assert_eq!(has(r#"{"text":"  missing:  none"}"#), r#"{"has":true}"#);
		assert_eq!(has(r#"{"text":"Done. Missing: x"}"#), r#"{"has":false}"#);
		assert_eq!(has(r#"{"text":"Missing:   "}"#), r#"{"has":true}"#); // the JS pattern gives a space back to (.+)
		assert_eq!(has(r#"{"text":null}"#), r#"{"has":false}"#);
		assert_eq!(has(r#"{}"#), r#"{"has":false}"#);
	}

	#[test]
	fn scene_shapes_from_the_box_base() {
		// a prop 1 m tall with one part at its centre: told from the box's base, half the height up
		let out = plain("told.sceneShapes", &json(r#"{"scene":{"props":[{"id":"cart","shape":"box","size":[1,1,1],"parts":[{"shape":"box","size":[1,1,1],"at":[0,0,0]}]},{"id":"bare","size":[1,1,1]},{"id":"ball","shape":"sphere","size":[0.5],"parts":[]}]}}"#)).unwrap();
		let shapes = out.get("shapes").unwrap();
		assert!(shapes.get("bare").is_none() && shapes.get("ball").is_none(), "{}", out.to_json());
		let cart = shapes.get("cart").unwrap();
		assert_eq!(cart.get("h").unwrap().to_json(), "1");
		assert_eq!(cart.get("parts").unwrap().to_json(), r#"[{"shape":"box","size":[1,1,1],"at":[0,0.5,0]}]"#);
		assert_eq!(plain("told.sceneShapes", &json(r#"{"scene":null}"#)).unwrap().to_json(), r#"{"shapes":{}}"#);
	}
	#[test]
	fn prompt_of_a_variant() {
		let out = plain("told.prompt", &json(r#"{"variant":"studio","off":["tops"],"body":1,"look":"block"}"#)).unwrap();
		let text = out.get("text").and_then(Value::as_str).unwrap().to_string();
		assert!(text.starts_with("You block previs motion for a box figure with 17 joints."), "{text}");
		assert!(text.ends_with("3. Then send report, missing and install with your last call (the tool says what each is)."));
		assert!(!text.contains("A body's drawn parts"), "tops off: no drawn parts");
		assert!(text.contains("\n\nTHE REQUEST\n"));
		let sections = out.get("sections").unwrap();
		let total: f64 = ["role", "THE REQUEST", "CONVENTIONS", "SCENE", "SPEC", "THE TOOL", "THE NUMBERS", "HOW TO WORK"].iter().map(|k| sections.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}: {}", sections.to_json()))).sum();
		assert_eq!(total as usize, text.encode_utf16().count() + 1, "every line counted once, with its newline");
		assert_eq!(out.get("features").unwrap().get("tops"), None);
		assert_eq!(out.get("features").unwrap().get("words"), Some(&Value::Bool(true)));
		let base = plain("told.prompt", &json(r#"{}"#)).unwrap();
		let base = base.get("text").and_then(Value::as_str).unwrap();
		assert!(base.ends_with("Missing: <what the engine could not express, or none>"), "{base}");
		assert!(base.contains("It stands 1.66 m tall") || base.contains(" m tall, Hips joint "), "{base}");
		let err = plain("told.prompt", &json(r#"{"variant":"nope"}"#)).unwrap_err();
		assert_eq!(err.message, "variant: want one of base, lean, patch, reach, noassist, repeat, kept, tilt, studio, got nope");
		let err = plain("told.prompt", &json(r#"{"variant":"studio","off":["walk"]}"#)).unwrap_err();
		assert_eq!(err.message, "off: want any of pace, turn, tops, body, balance, inside, kinds, got walk");
	}

	#[test]
	fn assist_changes_the_balance_sentence() {
		let on = plain("told.prompt", &json(r#"{"variant":"lean","assist":true}"#)).unwrap();
		let off = plain("told.prompt", &json(r#"{"variant":"lean"}"#)).unwrap();
		let (on, off) = (on.get("text").and_then(Value::as_str).unwrap(), off.get("text").and_then(Value::as_str).unwrap());
		assert!(off.contains("only a held mass or the reach assist moves a body to keep its balance (where"));
		assert!(on.contains("has its pelvis moved toward over them") && !on.contains("only a held mass or the reach assist"));
	}

	#[test]
	fn manual_parts_of_a_scene() {
		let out = plain("told.manualParts", &json(r#"{"scene":{"characters":[{"id":"a","scale":1.2}],"props":[{"id":"box","size":[1,1,1],"mass":5}]},"spec":{"a":[[0,"launch",{}],[10,"pose",{"tilt":[10,0]}]]},"bodies":{},"variant":"studio","off":[]}"#)).unwrap();
		assert_eq!(out.get("names").unwrap().to_json(), r#"["launch","mass","tilt","body"]"#);
		let lines = out.get("lines").and_then(Value::as_arr).unwrap();
		assert_eq!(lines.len(), 4);
		assert!(lines[1].as_str().unwrap().starts_with("detail of mass (said once): mass: its kilograms. Held,"), "{}", lines[1].to_json());
		// base has neither tilt nor body: those parts are not told
		let base = plain("told.manualParts", &json(r#"{"scene":{"characters":[{"id":"a","scale":1.2}]},"spec":{"a":[[10,"pose",{"tilt":[10,0]}]]},"variant":"base"}"#)).unwrap();
		assert_eq!(base.get("names").unwrap().to_json(), "[]");
	}

	#[test]
	fn fields_and_shaped_ids() {
		let f = plain("told.fieldsOf", &json(r#"{"words":true,"reported":null,"text":"Done.\nMissing: fingers\nInstall: no"}"#)).unwrap();
		assert_eq!(f.to_json(), r#"{"missing":"fingers","install":false,"fields":{"via":"text","given":["missing","install"]}}"#);
		let f = plain("told.fieldsOf", &json(r#"{"words":false,"text":"Missing: none"}"#)).unwrap();
		assert_eq!(f.to_json(), r#"{"missing":"none"}"#);
		let ids = plain("told.shapedIds", &json(r#"{"shapes":{"a":{"h":1,"parts":[{}]},"b":null,"c":{"h":1,"parts":[]}}}"#)).unwrap();
		assert_eq!(ids.to_json(), r#"{"ids":["a"]}"#);
		assert_eq!(plain("told.variants", &Value::Null).unwrap().to_json(), r#"{"variants":["base","lean","patch","reach","noassist","repeat","kept","tilt","studio"]}"#);
	}
	#[test]
	fn clip_of_a_spec() {
		let out = plain("told.clip", &json(r#"{"spec":{"demo":"walk","a":[[0,"walk",{"to":[0,1]}]]},"scene":{"frames":24,"characters":[{"id":"a","at":[0,0],"heading":0}],"props":[]}}"#)).unwrap();
		let clip = out.get("clip").unwrap();
		assert_eq!(clip.get("demo").and_then(Value::as_str), Some("walk"));
		assert_eq!(clip.get("frameCount").and_then(Value::as_f64), Some(24.0));
		let pos = clip.get("characters").and_then(Value::as_arr).unwrap()[0].get("pos").and_then(Value::as_arr).unwrap();
		assert_eq!(pos.len(), 24 * 17 * 3);
		let err = plain("told.clip", &json(r#"{"spec":{"a":[[0,"fly",{}]]},"scene":{"frames":24,"characters":[{"id":"a","at":[0,0],"heading":0}]}}"#)).unwrap_err();
		assert_eq!(err.message, "engine-simple: unknown verb \"fly\"");
	}
	#[test]
	fn manual_part_alone() {
		let part = |p: &str| plain("told.manualPart", &json(p)).unwrap().to_json();
		assert_eq!(part(r#"{"name":"tilt","variant":"base"}"#), r#"{"text":null}"#);
		assert_eq!(part(r#"{"name":"body","variant":"studio","off":["body"]}"#), r#"{"text":null}"#);
		assert!(part(r#"{"name":"mass","variant":"base"}"#).starts_with(r#"{"text":"mass: its kilograms. Held,"#));
	}
}
