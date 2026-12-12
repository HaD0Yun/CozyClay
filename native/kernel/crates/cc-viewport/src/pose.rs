//! Pose mode in the viewport (PORT-pose.md interface need 2): the IK handles of the active character routed and
//! drawn by the kernel. cc-view's session holds the document and the camera; this file holds Pose mode beside it:
//! cc-pose's editor (the motion domain in Pose mode on the document at the playhead, `bind::session::Editor`), the
//! handle model (posestudio.jsx IkHandles, `m::posestudio`) over the editor's live rig, and the drag in progress.
//!
//! A pointer press, move and release go to the handles; each `onSolve` they make runs on the editor at once (the
//! limb follows the pointer, the handles ride the solved bones) and is kept as the drag's solve list; the release
//! (`onDragEnd`) hands that list to the caller, who runs it on the document's owner as one transaction (the kernel's
//! `pose` method, gesture form) and opens Pose mode again on the document it answers. The handles are drawn as
//! cc-gpu overlay items with pick ids (`overlays`): no change of the draw list's types.
use cc_doc::json::Value;
use cc_gpu::frame::{Overlay, PickId, Rgba, Space, Vec3};
use cc_pose::bind::session::{ActiveRig, Editor, Payload, RunOptions, Solve};
use cc_pose::m::posestudio::{self as ps, DrawItem, HandleScene, IkHandles, JointState, Out, Pointer, Shape, View};
use cc_pose::types::{IkRig, Rig};

/// What the page asks of Pose mode: the active character, the playhead, Fix mode.
#[derive(Clone, Debug)]
pub struct PoseSetup {
	pub active: Option<String>,
	pub frame: f64,
	pub fix_mode: bool,
}

/// A drag the handles finished: its solves, for the document's owner to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Finished {
	pub track: String,
	pub solves: Vec<Solve>,
}

/// What one pointer event did in Pose mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
	/// The press was taken by a handle (the camera controls do not see it).
	pub consumed: bool,
	/// The focus changed to this (Some(None): released).
	pub focus: Option<Option<String>>,
	/// A drag ended: its solves.
	pub finished: Option<Finished>,
	/// The solves this event made (the drag in progress).
	pub solves: Vec<Solve>,
	/// A refusal of the editor (its receipt), when Pose mode could not open or a solve did not run.
	pub refused: Option<Value>,
}

/// Pose mode on one document.
pub struct PoseMode {
	setup: PoseSetup,
	root: Value,
	editor: Option<Editor>,
	refused: Option<Value>,
	pub handles: IkHandles,
	scene: HandleScene,
	rig: Option<(Rig, IkRig)>,
	drag: Vec<Solve>,
	/// The live IK state's chain targets (where the chain handles sit).
	targets: Vec<(String, [f64; 3])>,
}

fn solve_of(kind: ps::Kind, track: &str, payload: &ps::Payload, bypass: Option<bool>) -> Solve {
	let payload = match payload {
		ps::Payload::Target(t) => Payload::Point(*t),
		ps::Payload::Swing { axis, angle, start_quat, start_parent_quat } => Payload::Swing { axis: *axis, angle: *angle, start_quat: *start_quat, start_parent_quat: *start_parent_quat },
		ps::Payload::Translate { world_delta, start_local_pos } => Payload::Translate { world_delta: *world_delta, start_local_pos: *start_local_pos },
	};
	Solve { kind: kind.name().to_string(), track: track.to_string(), payload, bypass: bypass.unwrap_or(false) }
}

impl PoseMode {
	/// Pose mode on `root` (the project document) as `setup` says, the handles focused on `focus`.
	pub fn open(root: &Value, setup: PoseSetup, focus: Option<String>) -> PoseMode {
		PoseMode::open_with(root, setup, focus, Vec::new())
	}

	/// The same with the chain handles where a Pose mode already open on this frame held them (`targets`).
	pub fn open_with(root: &Value, setup: PoseSetup, focus: Option<String>, targets: Vec<(String, [f64; 3])>) -> PoseMode {
		let mut p = PoseMode { setup, root: root.clone(), editor: None, refused: None, handles: IkHandles::new(true, focus), scene: HandleScene::default(), rig: None, drag: Vec::new(), targets };
		p.reopen();
		p
	}

	/// The chain handles' targets (the live IK state's): what a drag starts from, carried while the playhead stays.
	pub fn targets(&self) -> &[(String, [f64; 3])] {
		&self.targets
	}

	/// The editor again on the document (after an edit the owner made, or a cancelled drag).
	fn reopen(&mut self) {
		self.editor = None;
		self.drag.clear();
		let opts = RunOptions { active: self.setup.active.clone(), frame: self.setup.frame };
		match Editor::open_with(&self.root, &opts, self.setup.fix_mode, &self.targets) {
			Ok(e) => {
				self.editor = Some(e);
				self.refused = None;
			}
			Err(receipt) => self.refused = Some(receipt),
		}
		self.rescene();
	}

	/// The handles on the editor's live rig: each control on its bone, a chain's handle on the IK state's target.
	fn rescene(&mut self) {
		let Some(editor) = self.editor.as_mut() else {
			self.scene = HandleScene::default();
			self.rig = None;
			return;
		};
		let Some(ActiveRig { rig, ik, fingers, targets }) = editor.active_rig() else {
			self.scene = HandleScene::default();
			self.rig = None;
			return;
		};
		// IkHandles' controls: the chains and the FK joints but the fingers (FingerHandles draws those)
		let chains: Vec<(String, [JointState; 3])> = ik.chains.iter().map(|c| (c.track.clone(), c.bones.map(|b| JointState::of_rig(&rig, b)))).collect();
		let fk: Vec<(String, JointState, bool)> = ik.fk_joints.iter().map(|j| (j.track.clone(), JointState::of_rig(&rig, j.bone), fingers.contains(&j.track))).collect();
		let mut scene = HandleScene::new(&chains, &fk);
		for c in scene.controls.iter_mut() {
			if c.kind == ps::Kind::Chain {
				if let Some((_, t)) = targets.iter().find(|(k, _)| *k == c.id) {
					c.joint.world_pos = *t;
				}
			}
		}
		self.scene = scene;
		self.rig = Some((rig, ik));
		self.targets = targets;
	}

	/// The document changed (the owner committed an edit, the page loaded another): Pose mode on it.
	pub fn set_document(&mut self, root: &Value, setup: PoseSetup) {
		// a target is seeded on its effector again only when the playhead moves (App.jsx's re-seat effect)
		if setup.frame != self.setup.frame || setup.active != self.setup.active {
			self.targets.clear();
		}
		self.root = root.clone();
		self.setup = setup;
		self.reopen();
	}

	pub fn document(&self) -> &Value {
		&self.root
	}

	pub fn setup(&self) -> &PoseSetup {
		&self.setup
	}

	/// The editor's refusal (Pose mode could not open: no rig, a capsule figure), if any.
	pub fn refused(&self) -> Option<&Value> {
		self.refused.as_ref()
	}

	/// The active character's live rig as Pose mode shows it (the drag's solves on it).
	pub fn rig(&self) -> Option<&(Rig, IkRig)> {
		self.rig.as_ref()
	}

	pub fn scene(&self) -> &HandleScene {
		&self.scene
	}

	fn run(&mut self, outs: Vec<Out>, answer: &mut Answer) {
		for o in outs {
			match o {
				Out::Focus(f) => answer.focus = Some(f),
				Out::Solve { kind, track, payload, bypass } => {
					let s = solve_of(kind, &track, &payload, bypass);
					if let Some(e) = self.editor.as_mut() {
						if let Err(receipt) = e.solve(&s) {
							answer.refused = Some(receipt);
						}
					}
					self.drag.push(s.clone());
					answer.solves.push(s);
				}
				Out::DragEnd(track) => answer.finished = Some(Finished { track, solves: std::mem::take(&mut self.drag) }),
				Out::PartPick(_) => {}
			}
		}
		self.rescene();
	}

	/// A pointer press on the canvas.
	pub fn press(&mut self, p: Pointer, view: &View) -> Answer {
		let mut answer = Answer::default();
		let r = self.handles.press(p, &self.scene, view);
		answer.consumed = r.consumed;
		self.run(r.out, &mut answer);
		answer
	}

	/// A pointer move (`buttons`: the buttons held).
	pub fn pointer_move(&mut self, p: Pointer, buttons: u32, view: &View) -> Answer {
		let mut answer = Answer::default();
		let outs = self.handles.pointer_move(p, buttons, &self.scene, view);
		self.run(outs, &mut answer);
		answer
	}

	/// The pointer went up. A drag that moved hands its solves out (`finished`); the editor goes on showing them
	/// until the owner's document comes back (`set_document`).
	pub fn release(&mut self) -> Answer {
		let mut answer = Answer::default();
		let outs = self.handles.release();
		self.run(outs, &mut answer);
		if answer.finished.is_none() && !self.drag.is_empty() {
			// a press that solved but never passed the click threshold: nothing to keep
			self.reopen();
		}
		answer
	}

	/// Escape: the focus goes; a drag in progress is dropped (its solves were never committed).
	pub fn escape(&mut self) -> Answer {
		let mut answer = Answer::default();
		let outs = self.handles.escape(false);
		self.run(outs, &mut answer);
		answer
	}

	/// The handles as drawn now (posestudio.jsx IkHandles' meshes): shapes with their world matrices, colours,
	/// opacity and pick indices.
	pub fn draw(&self, view: &View) -> Vec<DrawItem> {
		let target = self.handles.dragging_chain().and_then(|t| self.scene.control(t)).map(|c| c.joint.world_pos);
		self.handles.draw(&self.scene, view, target)
	}

	/// The handles as cc-gpu overlay items (no depth test; pick ids from `pick_base`; pick volumes of opacity 0 are
	/// left out of the picture).
	pub fn overlays(&self, view: &View, pick_base: u32) -> Vec<Overlay> {
		let mut items = self.draw(view);
		items.retain(|d| d.opacity > 0.0);
		items.sort_by_key(|d| d.render_order);
		items.iter().flat_map(|d| overlay_of(d, view, pick_base)).collect()
	}
}

/// A handle colour (sRGB hex, MeshBasicMaterial with no tone mapping) as an overlay's linear RGBA.
fn rgba(hex: &str, opacity: f64) -> Rgba {
	let c = cc_gpu::effects::linear_rgb(hex);
	[c[0] as f32, c[1] as f32, c[2] as f32, opacity as f32]
}

fn at(m: &[f64; 16], p: [f64; 3]) -> Vec3 {
	let w = cc_view::scene::three_object::apply_m4(p, m);
	[w[0] as f32, w[1] as f32, w[2] as f32]
}

/// A closed loop in the shape's local XY plane, as line pairs.
fn ring_lines(m: &[f64; 16], radius: f64, segments: u32) -> Vec<Vec3> {
	let n = segments.max(8);
	let p = |i: u32| {
		let a = (i as f64) * 2.0 * cc_doc::math::PI / n as f64;
		at(m, [radius * cc_doc::math::cos(a), radius * cc_doc::math::sin(a), 0.0])
	};
	(0..n).flat_map(|i| [p(i), p(i + 1)]).collect()
}

/// One handle mesh as cc-gpu's overlays (which carry lines, points and filled polygons, no meshes): a sphere as a
/// disc facing the camera, a halo ring and a rotation ring as line loops, an arrow shaft and tip as wide line
/// segments along their axis. No depth test, as the handles' materials (depthTest false).
fn overlay_of(d: &DrawItem, view: &View, pick_base: u32) -> Vec<Overlay> {
	let color = rgba(d.color, d.opacity);
	let pick = PickId(d.pick.map_or(0, |p| pick_base + p as u32));
	match d.shape {
		Shape::Sphere { radius, width, .. } => {
			let facing = cc_view::scene::three_object::mul(&d.world, &cc_view::scene::three_object::compose([0.0; 3], view.eye.quaternion, [1.0; 3]));
			let n = width.max(12);
			let points = (0..n)
				.map(|i| {
					let a = (i as f64) * 2.0 * cc_doc::math::PI / n as f64;
					at(&facing, [radius * cc_doc::math::cos(a), radius * cc_doc::math::sin(a), 0.0])
				})
				.collect();
			vec![Overlay::Fill { space: Space::World, points, color, depth_test: false, pick }]
		}
		Shape::Ring { inner, outer, segments } => vec![Overlay::Lines { space: Space::World, points: ring_lines(&d.world, (inner + outer) / 2.0, segments), color, width_px: 2.0, depth_test: false, pick }],
		Shape::Torus { radius, tube, tubular, .. } => vec![Overlay::Lines { space: Space::World, points: ring_lines(&d.world, radius, tubular), color, width_px: if tube > 0.006 { 3.0 } else { 1.5 }, depth_test: false, pick }],
		Shape::Cylinder { top, bottom, height, .. } => {
			let ends = vec![at(&d.world, [0.0, -height / 2.0, 0.0]), at(&d.world, [0.0, height / 2.0, 0.0])];
			vec![Overlay::Lines { space: Space::World, points: ends, color, width_px: if top.max(bottom) > 0.01 { 7.0 } else { 2.5 }, depth_test: false, pick }]
		}
		Shape::Line { from, to, width_px } => vec![Overlay::Lines { space: Space::World, points: vec![[from[0] as f32, from[1] as f32, from[2] as f32], [to[0] as f32, to[1] as f32, to[2] as f32]], color, width_px: width_px as f32, depth_test: false, pick }],
	}
}

// ------------------------------------------------------------------------------------------------- the page's surface

/// Pose mode of a viewport session (the page's `view` name), and whether a press it took is held.
mod ghosts;

struct ViewPose {
	mode: PoseMode,
	ghosts: ghosts::Ghosts,
	held: bool,
}

thread_local! {
	static POSES: std::cell::RefCell<Vec<(String, ViewPose)>> = const { std::cell::RefCell::new(Vec::new()) };
	static DRAWING: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The `pose.*` methods of the page's viewport module.
pub const METHODS: [&str; 6] = ["pose.ghosts", "pose.open", "pose.event", "pose.sync", "pose.state", "pose.close"];

/// cc-view's draw takes Pose mode's posed rig for the character Pose mode edits (the drag in progress shows).
pub fn bind() {
	cc_view::scene::stage_characters::set_pose_layer(Some(layer));
}

// The live editor belongs only to the viewport in which the drag is happening.
// Other sessions, offscreen exports and ghost frames always sample the saved keys.
pub(crate) fn drawing<T>(name: &str, draw: impl FnOnce() -> T) -> T {
	struct Restore(Option<String>);
	impl Drop for Restore {
		fn drop(&mut self) {
			DRAWING.with(|v| v.replace(self.0.take()));
		}
	}
	let _restore = Restore(DRAWING.with(|v| v.replace(Some(name.to_string()))));
	draw()
}

fn layer(entry: &Value, frame: f64, rig: &mut cc_view::scene::rig_model::RigModel) {
	if crate::fix_read::held(entry, rig) {
		return;
	}
	let live = DRAWING.with(|v| {
		let name = v.borrow();
		let name = name.as_deref()?;
		let id = entry.get("id")?.as_str()?;
		POSES.with(|poses| {
			let poses = poses.try_borrow().ok()?;
			let (_, pose) = poses.iter().find(|(k, _)| k == name)?;
			let setup = pose.mode.setup();
			if setup.active.as_deref() != Some(id) || setup.frame != frame {
				return None;
			}
			let (source, _) = pose.mode.rig()?;
			for (i, name) in rig.bone_names.iter().enumerate() {
				if let Some(bone) = source.nodes.iter().find(|n| n.kind == cc_pose::types::NodeKind::Bone && n.name == *name) {
					rig.position[i] = bone.position;
					rig.quaternion[i] = bone.quaternion;
				}
			}
			Some(())
		})
	});
	if live.is_none() {
		cc_pose::bind::playback::apply(entry, frame, rig);
	}
}

/// The project document Pose mode runs on: the session's scene as the only (active) scene.
pub(crate) fn root_of(doc: &Value) -> Value {
	let scene = doc.get("scene").cloned().unwrap_or(Value::Null);
	let id = doc.get("activeSceneId").cloned().unwrap_or_else(|| scene.get("id").cloned().unwrap_or(Value::Null));
	Value::obj(vec![("scenes", Value::obj(vec![("activeSceneId", id), ("scenes", Value::Arr(vec![scene]))]))])
}

/// The session's camera as the handles read it: the editor camera (the page's poser camera enters on it), over the
/// canvas's client rectangle.
fn view_of(s: &cc_view::page::session::Studio) -> View {
	let cam = if s.look_through_shot { s.shot_camera() } else { s.eye.cam.clone() };
	let [left, top, width, height] = s.setup.canvas;
	View::of(cam.world, cam.projection, cam.quaternion, ps::Rect { left, top, width, height })
}

fn setup_of(params: &Value, s: &cc_view::page::session::Studio) -> PoseSetup {
	PoseSetup {
		active: params.get("active").and_then(Value::as_str).map(str::to_string),
		frame: params.get("frame").and_then(Value::as_f64).unwrap_or(s.frame as f64),
		fix_mode: params.get("fixMode").and_then(Value::as_bool).unwrap_or(true),
	}
}

/// Screen geometry for inspecting the actual focused manipulator. Keep these samples out
/// of normal input replies, where only the control centres are needed.
fn focused_picks(mode: &PoseMode, view: &View) -> Value {
	let Some(focus) = mode.handles.focus.as_deref() else { return Value::Arr(Vec::new()) };
	let target = mode.handles.dragging_chain().and_then(|t| mode.scene().control(t)).map(|c| c.joint.world_pos);
	let picks = ps::picks(mode.scene(), Some(focus), target);
	Value::Arr(picks.iter().filter(|p| p.track == focus && !p.part.is_some_and(ps::Part::is_hit_volume)).map(|p| {
		let project = |point| view.screen(cc_view::scene::three_object::apply_m4(point, &p.mesh.world));
		let [x, y] = project([0.0; 3]);
		let mut pick = Value::obj(vec![
			("trackId", Value::str(&p.track)), ("kind", Value::str(p.kind.name())),
			("axis", p.axis.map(|i| Value::str(["x", "y", "z"][i])).unwrap_or(Value::Null)),
			("part", p.part.map(|part| Value::str(part.name())).unwrap_or(Value::Null)),
			("x", Value::Num(x)), ("y", Value::Num(y)),
		]);
		if p.part == Some(ps::Part::Ring) {
			pick.set("path", Value::Arr((0..96).map(|i| {
				let angle = cc_doc::math::PI * i as f64 / 48.0;
				let [x, y] = project([ps::SWING_RING_R * cc_doc::math::cos(angle), ps::SWING_RING_R * cc_doc::math::sin(angle), 0.0]);
				Value::Arr(vec![Value::Num(x), Value::Num(y)])
			}).collect()));
		}
		pick
	}).collect())
}

fn state(mode: &PoseMode, view: &View) -> Value {
	let controls = mode
		.scene()
		.controls
		.iter()
		.map(|c| {
			let at = view.screen(c.joint.world_pos);
			Value::obj(vec![("id", Value::str(&c.id)), ("kind", Value::str(c.kind.name())), ("world", Value::Arr(c.joint.world_pos.iter().map(|x| Value::Num(*x)).collect())), ("x", Value::Num(at[0])), ("y", Value::Num(at[1]))])
		})
		.collect();
	Value::obj(vec![
		("open", Value::Bool(true)),
		("active", mode.setup().active.clone().map(Value::Str).unwrap_or(Value::Null)),
		("frame", Value::Num(mode.setup().frame)),
		("focus", mode.handles.focus.clone().map(Value::Str).unwrap_or(Value::Null)),
		("dragging", Value::Bool(mode.handles.dragging())),
		("refused", mode.refused().cloned().unwrap_or(Value::Null)),
		("controls", Value::Arr(controls)),
		("targets", Value::Obj(mode.targets().iter().map(|(k, p)| (k.clone(), Value::Arr(p.iter().map(|x| Value::Num(*x)).collect()))).collect())),
		// the active character's fingers as the live rig stands (finger panel; motion/fingers.js fingersOf, fingerCurl)
		("fingers", fingers_value(mode.setup().active.as_deref())),
	])
}

/// The fingers of character `active`'s live rig: `[{ id, side, name, curl, trackIds }]` (none without a live rig).
fn fingers_value(active: Option<&str>) -> Value {
	let Some(id) = active else { return Value::Arr(Vec::new()) };
	Value::Arr(
		cc_pose::bind::rigs::finger_curls(id)
			.into_iter()
			.map(|f| {
				Value::obj(vec![
					("id", Value::Str(f.id)),
					("side", Value::Str(f.side)),
					("name", Value::Str(f.name)),
					("curl", Value::Num(f.curl)),
					("trackIds", Value::Arr(f.track_ids.iter().map(|t| Value::str(t)).collect())),
				])
			})
			.collect(),
	)
}

fn with_pose<T>(name: &str, f: impl FnOnce(&mut ViewPose) -> T) -> Result<T, String> {
	POSES.with(|p| p.borrow_mut().iter_mut().find(|(k, _)| k == name).map(|(_, v)| f(v))).ok_or_else(|| format!("Pose mode is not open on \"{name}\" (pose.open)"))
}

/// One `pose.*` request on the session `view` (cc-view's), answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	match method {
		// Pose mode on the session's document: { active, frame, fixMode, focus }
		"pose.open" => {
			let (root, setup, view) = cc_view::page::surface::with_view(&name, |s| (root_of(&s.doc), setup_of(params, s), view_of(s)))?;
			let focus = params.get("focus").and_then(Value::as_str).map(str::to_string);
			let mode = PoseMode::open(&root, setup, focus);
			let out = state(&mode, &view);
			POSES.with(|p| {
				let mut p = p.borrow_mut();
				p.retain(|(k, _)| *k != name);
				p.push((name.clone(), ViewPose { mode, held: false, ghosts: ghosts::Ghosts::new(params) }));
			});
			Ok(out)
		}
		// the session's document or the playhead changed (an edit committed, a scrub): Pose mode on it again
		"pose.sync" => {
			let (root, setup, view) = cc_view::page::surface::with_view(&name, |s| (root_of(&s.doc), setup_of(params, s), view_of(s)))?;
			with_pose(&name, |v| {
				if v.mode.setup().active != setup.active || v.mode.document() != &root {
					v.ghosts.clear();
				}
				v.mode.set_document(&root, setup);
				v.held = false;
				state(&v.mode, &view)
			})
		}
		// pointer events (view-events.js shape): { events } -> { consumed, held, focus?, solves, finished?, refused? }
		"pose.event" => {
			let view = cc_view::page::surface::with_view(&name, |s| view_of(s))?;
			let events = params.get("events").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
			with_pose(&name, |v| {
				let (mut consumed, mut focus, mut solves, mut finished, mut refused) = (false, None, Vec::new(), None, None);
				for e in &events {
					let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
					let num = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(0.0);
					let p = Pointer { x: num("x"), y: num("y"), button: if e.get("button").and_then(Value::as_str) == Some("left") { 0 } else { -1 }, alt: (num("modifiers") as u32) & 1 != 0 };
					let a = match ty {
						"mousePressed" => {
							let a = v.mode.press(p, &view);
							v.held = a.consumed;
							a
						}
						"mouseMoved" => v.mode.pointer_move(p, num("buttons") as u32, &view),
						"mouseReleased" => {
							v.held = false;
							v.mode.release()
						}
						"rawKeyDown" if e.get("code").and_then(Value::as_str) == Some("Escape") => v.mode.escape(),
						_ => continue,
					};
					consumed |= a.consumed;
					if a.focus.is_some() {
						focus = a.focus;
					}
					solves.extend(a.solves);
					if a.finished.is_some() {
						finished = a.finished;
					}
					if a.refused.is_some() {
						refused = a.refused;
					}
				}
				let mut out = vec![("consumed", Value::Bool(consumed)), ("held", Value::Bool(v.held || v.mode.handles.dragging())), ("solves", Value::Arr(solves.iter().map(Solve::to_value).collect()))];
				if let Some(f) = focus {
					out.push(("focus", f.map(Value::Str).unwrap_or(Value::Null)));
				}
				if let Some(f) = finished {
					out.push(("finished", Value::obj(vec![("track", Value::str(&f.track)), ("solves", Value::Arr(f.solves.iter().map(Solve::to_value).collect()))])));
				}
				if let Some(r) = refused {
					out.push(("refused", r));
				}
				out.push(("pose", state(&v.mode, &view)));
				Value::obj(out)
			})
		}
		"pose.ghosts" => with_pose(&name, |v| {
			v.ghosts.set(params);
			Value::Null
		}),
		"pose.state" => {
			let view = cc_view::page::surface::with_view(&name, |s| view_of(s))?;
			with_pose(&name, |v| {
				let mut result = state(&v.mode, &view);
				result.set("ghostFrames", v.ghosts.drawn());
				if params.get("picks").and_then(Value::as_bool) == Some(true) {
					result.set("picks", focused_picks(&v.mode, &view));
				}
				if params.get("skin").and_then(Value::as_bool) == Some(true) {
					if let Some([body, hands]) = v.mode.setup().active.as_deref().and_then(cc_pose::bind::rigs::skin_minima) {
						result.set("skin", Value::obj(vec![
							("body", body.map(Value::Num).unwrap_or(Value::Null)),
							("hands", hands.map(Value::Num).unwrap_or(Value::Null)),
						]));
					}
				}
				result
			}).or_else(|_| Ok(Value::obj(vec![("open", Value::Bool(false))])))
		}
		"pose.close" => {
			let closed = POSES.with(|p| {
				let mut p = p.borrow_mut();
				let had = p.iter().position(|(k, _)| *k == name);
				had.map(|i| p.remove(i))
			});
			Ok(Value::obj(vec![("closed", Value::Bool(closed.is_some()))]))
		}
		_ => Err(format!("\"{method}\" is not a Pose mode method")),
	}
}

/// The handles of Pose mode open on `view` laid over its draw list (cc-gpu overlays), after the session's own.
pub fn decorate(name: &str, s: &cc_view::page::session::Studio, list: &mut cc_gpu::frame::DrawList) {
	let view = view_of(s);
	let _ = with_pose(name, |v| {
		v.ghosts.draw(&v.mode, s, list);
		if !s.look_through_shot && !v.ghosts.hidden {
			list.overlays.extend(v.mode.overlays(&view, 0));
		}
	});
}
