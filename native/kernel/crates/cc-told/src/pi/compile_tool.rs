//! src/lowvis/pi/compile-tool.mjs (261 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_compile_tool
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::answer_parts::{spikes_r, state_table_r, travel_lines_r};
use crate::pi::balance::{balance_rows_r, balance_text};
use crate::pi::bodies::body_text_r;
use crate::pi::edit::apply_edit;
use crate::pi::hush::{Block, Hush, Label};
use crate::pi::inside::inside_text_r;
use crate::pi::instances::jsx::*;
use crate::pi::low_rows::beside_rest_r;
use crate::pi::manual_parts::{part_lines_r, parts_used_r};
use crate::pi::measure::{check_value_r, measure_r};
use crate::pi::offender::{compile_r, offender_r, serialize_clip, Compiled};
use crate::pi::placed::{placed_text, report_taken};
use crate::pi::prompt::{feature_flags, CLIP_FPS};
use crate::pi::render::{base64, draw_sheet_r, encode_png_r, stack_sheets_r, view_of, Options, Sheet, VIEWS};
use crate::pi::scene_problems::problems_r;
use crate::pi::shapes::{shape_lines_r, told_of_r, with_shapes_r};
use crate::pi::span::{clip_diff, resent_lines, span_line};
use crate::pi::told::{check_lines_r, streak_of_r, told_rows_r, At, Memo};
use crate::studio::figure::{figure_of, look_body_n};
use cc_motion::js::FromJs;
use cc_motion::m::parts::with_figure;
use cc_motion::rig::rig;
use cc_motion::types::Def;
use std::path::{Path, PathBuf};

const MAX_LOOK: usize = 12;
const SHEET: usize = 8;
const SMALL_FIGURE: f64 = 105.0;
/// The verbs that set moves: true on the prop they name (rule 1 and 2: per-verb code of the JS, kept).
const MOVERS: [&str; 4] = ["carry", "hold", "release", "place"];
/// The reach assist switched off, said in place of the engine's own note (a fixed sentence of the JS, kept).
const NO_ASSIST: &str = "the body does not bend or lower itself toward a hand target: a target out of arm's reach stays out of reach until the spec lowers or leans the body";
fn plain(v: &JsVal) -> bool {
	is_object(v)
}
fn from_text(v: &JsVal) -> JsVal {
	match v {
		JsVal::Str(t) => cc_motion::js::parse(t).unwrap_or_else(|_| v.clone()),
		_ => v.clone(),
	}
}
fn num_d(v: f64, d: usize) -> String {
	let lim = 0.5 * if d == 2 { 0.01 } else { 0.1 };
	to_fixed(if v.abs() < lim { 0.0 } else { v }, d)
}
fn is_line(p: &JsVal) -> bool {
	matches!(p, JsVal::Obj(_) | JsVal::Arr(_)) && !get(p, "line").is_nullish()
}

/// `boundaryFrames(spec, F, max = SHEET, from = 0, to = F - 1)`.
pub fn boundary_frames_r(spec: &JsVal, ff: f64, max: usize, from: f64, to: f64) -> Vec<f64> {
	let mut set: Vec<f64> = vec![from];
	if to != from {
		set.push(to);
	}
	for (_, acts) in entries(spec) {
		if let JsVal::Arr(list) = acts {
			for a in list.iter() {
				let a0 = jsv::at(a, 0);
				if is_int(&a0) && num(&a0) >= from && num(&a0) <= to && !set.contains(&num(&a0)) {
					set.push(num(&a0));
				}
			}
		}
	}
	let mut frames = set;
	sort_nums(&mut frames);
	while frames.len() > max {
		let mut k = 1;
		for i in 2..frames.len() - 1 {
			if frames[i + 1] - frames[i - 1] < frames[k + 1] - frames[k - 1] {
				k = i;
			}
		}
		frames.remove(k);
	}
	while frames.len() < max && frames.len() > 1 {
		let mut k = 0;
		for i in 1..frames.len() - 1 {
			if frames[i + 1] - frames[i] > frames[k + 1] - frames[k] {
				k = i;
			}
		}
		if frames[k + 1] - frames[k] < 12.0 {
			break;
		}
		let v = round((frames[k] + frames[k + 1]) / 2.0);
		frames.insert(k + 1, v);
	}
	frames
}
/// withMovers(scene, spec) -> (def, set).
fn with_movers(scene: &JsVal, spec: &JsVal) -> (JsVal, Vec<String>) {
	let mut moved: Vec<JsVal> = Vec::new();
	let props = items(&get(scene, "props"));
	let add = |moved: &mut Vec<JsVal>, v: JsVal| {
		if !includes(moved, &v) {
			moved.push(v)
		}
	};
	for (key, acts) in entries(spec) {
		let JsVal::Arr(list) = acts else { continue };
		if props.iter().any(|p| same(&get(p, "id"), &s(key.clone()))) && list.iter().any(|a| !same(&jsv::at(a, 1), &s("hide")) && !same(&jsv::at(a, 1), &s("show"))) {
			add(&mut moved, s(key.clone()));
		}
		for a in list.iter() {
			let prop = get(&jsv::at(a, 2), "prop");
			if MOVERS.iter().any(|m| same(&jsv::at(a, 1), &s(*m))) && matches!(prop, JsVal::Str(_)) {
				add(&mut moved, prop);
			}
		}
	}
	let set: Vec<JsVal> = props.iter().filter(|p| includes(&moved, &get(p, "id")) && !truthy(&get(p, "moves")) && !is_line(p)).map(|p| get(p, "id")).collect();
	let def = spread(scene, vec![("props", arr(props.iter().map(|p| if includes(&set, &get(p, "id")) { spread(p, vec![("moves", b(true))]) } else { p.clone() }).collect()))]);
	(def, set.iter().map(text).collect())
}
/// withBodies(scene, known, on).
fn with_bodies(scene: &JsVal, known: &JsVal, on: bool) -> JsVal {
	let chars: Vec<JsVal> = items(&get(scene, "characters")).iter().map(|c| {
		let (scale, tintv) = (get(c, "scale"), get(c, "tint"));
		let mut cc = c.clone();
		jsv::del(&mut cc, "scale");
		jsv::del(&mut cc, "tint");
		let kn = get(known, &text(&get(c, "id")));
		let sc = if on { or(&scale, or(&get(&kn, "scale"), n(1.0))) } else { n(1.0) };
		let t = if on { or(&tintv, get(&kn, "tint")) } else { JsVal::Null };
		let mut out = spread(&cc, vec![]);
		if !same(&sc, &n(1.0)) {
			jsv::set(&mut out, "scale", sc);
		}
		if truthy(&t) {
			jsv::set(&mut out, "tint", t);
		}
		out
	}).collect();
	spread(scene, vec![("characters", arr(chars))])
}
fn in_world(def: &JsVal, body: f64) -> JsVal {
	if body == 1.0 {
		return def.clone();
	}
	spread(def, vec![("characters", arr(items(&get(def, "characters")).iter().map(|c| spread(c, vec![("scale", n(num_or(&get(c, "scale"), 1.0) * body))])).collect()))])
}
fn split_lines(def: &JsVal) -> JsVal {
	let props = items(&get(def, "props"));
	if !props.iter().any(is_line) {
		return def.clone();
	}
	let mut lines = items(&get(def, "lines"));
	lines.extend(props.iter().filter(|p| is_line(p)).cloned());
	spread(def, vec![("props", arr(props.into_iter().filter(|p| !is_line(p)).collect())), ("lines", arr(lines))])
}
fn bodies_text(def: &JsVal, body: f64) -> String {
	let head = rig().tip("Head")[1];
	let list: Vec<String> = items(&get(def, "characters")).iter().filter(|c| truthy(&get(c, "scale")) || truthy(&get(c, "tint"))).map(|c| {
		let sc = or(&get(c, "scale"), n(1.0));
		let t = get(c, "tint");
		format!("{}: scale {} = {} m tall{}", text(&get(c, "id")), text(&sc), num_d(head * num(&sc) * body, 2), if truthy(&t) { format!(", tint {}", text(&t)) } else { String::new() })
	}).collect();
	if list.is_empty() {
		String::new()
	} else {
		format!("bodies (as built and drawn): {}", list.join("; "))
	}
}

/// What the engine would build from a scene and spec, before it builds.
#[derive(Clone)]
struct Ready {
	set: Vec<String>,
	def: JsVal,
	world: JsVal,
	key: String,
}
/// A compile measured.
#[derive(Clone)]
struct Measured {
	ready: Ready,
	built: Compiled,
	rows: Vec<JsVal>,
	as_built: JsVal,
}
#[derive(Clone)]
struct Last {
	n: f64,
	key: String,
	spec: JsVal,
	m: Measured,
	build_ms: f64,
}
#[derive(Clone)]
struct Base {
	key: String,
	parsed: JsVal,
	told: Vec<JsVal>,
}
/// One image of an answer: its file name, its pixels and the PNG.
pub struct Image {
	pub file: String,
	pub sheet: Sheet,
	pub png: Vec<u8>,
}
/// The writer's motion tool (createCompileTool): every call compiles the scene and spec, checks, tells and draws.
pub struct CompileTool {
	name: String,
	pub out_dir: PathBuf,
	pub clip_file: PathBuf,
	variant: JsVal,
	off: JsVal,
	bodies: JsVal,
	figure: JsVal,
	seed: Option<(JsVal, JsVal)>,
	body: f64,
	feature: JsVal,
	about: Vec<(String, String)>,
	hush: Hush,
	// state
	pub scene: JsVal,
	pub spec: JsVal,
	pub kept: bool,
	shapes: JsVal,
	said: JsVal,
	pub calls: f64,
	pub compiles: f64,
	prev_rows: Option<Vec<JsVal>>,
	streak: Option<JsVal>,
	notes_said: bool,
	movers_said: String,
	bodies_said: String,
	rows_said: Vec<String>,
	settled_said: Vec<(String, f64)>,
	memo: Memo,
	last: Option<Last>,
	parts_said: Vec<String>,
	pub parts: Vec<(String, f64)>,
	baseline: Option<(f64, String)>,
	touched: bool,
	base: Option<Option<Base>>,
	base_shapes: String,
	start: Option<JsVal>,
	hushed: Option<Vec<JsVal>>,
	/// The images of the last answer (the PNG files written to out_dir).
	pub images: Vec<Image>,
}
fn ms_since(t: std::time::Instant) -> f64 {
	round(t.elapsed().as_secs_f64() * 1000.0 * 10.0) / 10.0
}
impl CompileTool {
	/// createCompileTool({ name, outDir, clipFile, variant, off, bodies, figure, kept, shapes, partsSaid }).
	pub fn new(o: &JsVal) -> Res<CompileTool> {
		let name = text(&get(o, "name"));
		let dflt = |k: &str, v: JsVal| { let x = get(o, k); if x == JsVal::Undef { v } else { x } };
		let out_dir = PathBuf::from(text(&dflt("outDir", s(format!("motion-runs/{name}")))));
		let clip_file = PathBuf::from(text(&dflt("clipFile", s(format!("motion-runs/{name}/clip.json")))));
		let variant = dflt("variant", s("base"));
		let off = dflt("off", arr(vec![]));
		let bodies = dflt("bodies", obj(vec![]));
		let figure = match get(o, "figure") {
			JsVal::Undef => figure_of(&JsVal::Undef)?,
			x => x,
		};
		let kept = dflt("kept", JsVal::Null);
		let shapes = dflt("shapes", JsVal::Null);
		let parts_said: Vec<String> = items(&dflt("partsSaid", arr(vec![]))).iter().map(text).collect();
		let seed = if plain(&get(&kept, "spec")) { Some((if plain(&get(&kept, "scene")) { get(&kept, "scene") } else { JsVal::Null }, get(&kept, "spec"))) } else { None };
		let body = look_body_n(&figure);
		let feature = feature_flags(&variant, &off)?;
		let about = vec![("inside:".to_string(), inside_text_r(&figure, CLIP_FPS)), ("balance:".to_string(), balance_text()), ("body:".to_string(), body_text_r(&figure))];
		let said = told_of_r(&shapes)?;
		let _ = std::fs::create_dir_all(&out_dir);
		Ok(CompileTool {
			name,
			out_dir,
			clip_file,
			variant,
			off,
			bodies,
			figure,
			scene: seed.as_ref().map(|x| x.0.clone()).unwrap_or(JsVal::Null),
			spec: seed.as_ref().map(|x| x.1.clone()).unwrap_or(JsVal::Null),
			kept: seed.is_some(),
			seed,
			body,
			feature,
			about,
			hush: Hush::new(),
			shapes,
			said,
			calls: 0.0,
			compiles: 0.0,
			prev_rows: None,
			streak: None,
			notes_said: false,
			movers_said: String::new(),
			bodies_said: String::new(),
			rows_said: vec![],
			settled_said: vec![],
			memo: Memo::default(),
			last: None,
			parts_said,
			parts: vec![],
			baseline: None,
			touched: false,
			base: None,
			base_shapes: String::new(),
			start: None,
			hushed: None,
			images: vec![],
		})
	}
	fn f(&self, k: &str) -> bool {
		truthy(&get(&self.feature, k))
	}
	fn prepared(&self, scene: &JsVal, spec: &JsVal) -> Res<Ready> {
		let shaped = with_shapes_r(scene, &self.shapes)?;
		let (def0, set) = with_movers(&with_figure(&with_bodies(&shaped, &self.bodies, self.f("body")), spec, &self.figure), spec);
		let def = if get(&self.feature, "assist") == JsVal::Bool(false) { spread(&def0, vec![("assist", b(false))]) } else { def0 };
		let world = split_lines(&in_world(&def, self.body));
		let key = json(&arr(vec![def.clone(), spec.clone()]));
		Ok(Ready { set, def, world, key })
	}
	fn measured(&self, scene: &JsVal, spec: &JsVal, ready: Option<Ready>) -> Res<Measured> {
		let ready = match ready {
			Some(r) => r,
			None => self.prepared(scene, spec)?,
		};
		let built = compile_r(spec, &ready.world, &self.name);
		let Compiled::Ok { aux, aux_js, parsed, stretch, .. } = &built else {
			return Ok(Measured { ready, built, rows: vec![], as_built: JsVal::Undef });
		};
		let ff = num(&get(parsed, "frameCount"));
		let checks = cc_motion::m::checks::check_clip(parsed, aux)?;
		let world_def = Def::from_js(&ready.world);
		let expanded = cc_motion::m::spec_layers::expand_repeats_js(spec, ff)?;
		let as_built = cc_motion::m::floor_place::resolve_floor_js(&cc_motion::m::parts::resolve_parts_js(&get(&expanded, "spec"), &world_def)?, &world_def)?;
		let mut aux_m = aux_js.clone();
		let inside = obj(vec![("def", ready.world.clone()), ("spec", as_built.clone()), ("look", self.figure.clone()), ("bodies", b(self.f("tops")))]);
		let mut rows = measure_r(parsed, &mut aux_m, *stretch, &inside, &as_built)?;
		if self.f("balance") {
			rows.extend(balance_rows_r(parsed, &aux_m, &as_built, &ready.world)?);
		}
		let mut rows = beside_rest_r(&rows);
		for r in rows.iter_mut() {
			if let Some(v) = check_value_r(&text(&get(r, "key")), &checks) {
				if (v - fnum(r, "value")).abs() > 1e-6 {
					jsv::set(r, "value", n(v));
					jsv::set(r, "frame", JsVal::Undef);
				}
			}
		}
		let built = match built {
			Compiled::Ok { clip, aux, parsed, stretch, build_ms, .. } => Compiled::Ok { clip, aux, aux_js: aux_m, parsed, stretch, build_ms },
			x => x,
		};
		Ok(Measured { ready, built, rows, as_built })
	}
	fn baseline(&mut self, at: f64) -> Res<()> {
		let shapes_now = json(&or(&self.shapes, JsVal::Null));
		let Some((sc, sp)) = self.seed.clone() else { return Ok(()) };
		if !truthy(&sc) || self.last.is_some() || (self.base.is_some() && self.base_shapes == shapes_now) {
			return Ok(());
		}
		let t = std::time::Instant::now();
		let m = self.measured(&sc, &sp, None)?;
		self.base = Some(match &m.built {
			Compiled::Ok { parsed, .. } => {
				let ff = num(&get(parsed, "frameCount"));
				let mut said = Vec::new();
				Some(Base { key: m.ready.key.clone(), parsed: parsed.clone(), told: told_rows_r(&m.rows, &self.feature, &mut said, ff) })
			}
			_ => None,
		});
		self.base_shapes = shapes_now;
		let took = ms_since(t);
		self.baseline = Some(match &self.baseline {
			Some((ms, a)) => (ms + took, format!("{a} and call {}", ns(at))),
			None => (took, if at == 0.0 { "ahead".into() } else { format!("call {}", ns(at)) }),
		});
		Ok(())
	}
	/// The manual's parts this call's scene and spec have that were not told before: (names, lines).
	fn parts_now(&mut self) -> Res<(Vec<String>, Vec<String>)> {
		let fresh: Vec<String> = parts_used_r(&self.scene, &self.spec, &self.bodies, &self.feature).into_iter().filter(|nm| !self.parts_said.contains(nm)).collect();
		let lines = part_lines_r(&fresh, &self.variant, &self.off)?;
		for nm in &fresh {
			self.parts_said.push(nm.clone());
			self.parts.push((nm.clone(), self.calls));
		}
		Ok((fresh, lines))
	}
	/// prepare(): the kept motion's baseline compiled ahead, before any call.
	pub fn prepare(&mut self) -> Res<()> {
		if self.calls == 0.0 {
			self.baseline(0.0)?;
		}
		Ok(())
	}
	/// The fields of the JS tool's `state` its host reads after a call (pi/harness.mjs runScene): calls, compiles, scene,
	/// spec, shapes, parts ([{ name, at }]) and last ({ n, scene, spec, rows, frames, buildMs } of the last compile, or
	/// null).
	pub fn state(&self) -> JsVal {
		let last = match &self.last {
			Some(l) => {
				let frames = match &l.m.built {
					Compiled::Ok { parsed, .. } => get(parsed, "frameCount"),
					_ => JsVal::Null,
				};
				obj(vec![("n", n(l.n)), ("scene", l.m.ready.def.clone()), ("spec", l.spec.clone()), ("rows", arr(l.m.rows.clone())), ("frames", frames), ("buildMs", n(l.build_ms))])
			}
			None => JsVal::Null,
		};
		obj(vec![
			("calls", n(self.calls)),
			("compiles", n(self.compiles)),
			("scene", self.scene.clone()),
			("spec", self.spec.clone()),
			("shapes", self.shapes.clone()),
			("parts", arr(self.parts.iter().map(|(name, at)| obj(vec![("name", s(name.clone())), ("at", n(*at))])).collect())),
			("last", last),
		])
	}
	/// setShapes(next).
	pub fn set_shapes(&mut self, next: &JsVal) {
		if plain(next) {
			self.shapes = merge(&if self.shapes.is_nullish() { obj(vec![]) } else { self.shapes.clone() }, next);
		}
	}
	/// call(args): the answer (the JS result less nothing: images as { data, mimeType }).
	pub fn call(&mut self, args: &JsVal) -> Res<JsVal> {
		let (mut r, parts) = self.answer(args)?;
		let parts = match parts {
			Some(p) => p,
			None => self.parts_now()?,
		};
		let report = get(args, "report");
		let loose: Vec<&str> = if matches!(&report, JsVal::Str(t) if !trim(t).is_empty()) { vec![] } else { ["missing", "install"].into_iter().filter(|k| get(args, k) != JsVal::Undef).collect() };
		let status_ok = same(&get(&r, "status"), &s("ok"));
		let mut lines: Vec<String> = vec![text(&get(&r, "text"))];
		if !status_ok {
			lines.extend(parts.1.iter().cloned());
		}
		if !loose.is_empty() {
			lines.push(format!("{}: read only with a report; this call has none, so {} not kept.", loose.join(" and "), if loose.len() > 1 { "they were" } else { "it was" }));
		}
		jsv::set(&mut r, "text", s(lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")));
		jsv::set(&mut r, "parts", strs(&parts.0));
		Ok(r)
	}
	fn write_clip(&self, text_: &str) {
		if let Some(dir) = self.clip_file.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		let _ = std::fs::write(&self.clip_file, text_);
	}
	#[allow(clippy::type_complexity)]
	fn answer(&mut self, args: &JsVal) -> Res<(JsVal, Option<(Vec<String>, Vec<String>)>)> {
		self.calls += 1.0;
		let nn = self.calls;
		let t0 = std::time::Instant::now();
		self.images.clear();
		let sent_scene = from_text(&get(args, "scene"));
		let sent_spec = from_text(&get(args, "spec"));
		let sent_look = from_text(&get(args, "look"));
		let sent_edit = if self.f("edit") { from_text(&get(args, "edit")) } else { JsVal::Undef };
		let sent_report = get(args, "report");
		let seen = self.last.is_some();
		if [&sent_scene, &sent_spec, &sent_edit].iter().any(|v| !v.is_nullish()) {
			self.touched = true;
			self.baseline(nn)?;
		}
		let held = obj(vec![("scene", self.scene.clone()), ("spec", self.spec.clone())]);
		if !sent_scene.is_nullish() {
			self.scene = sent_scene.clone();
		}
		if !sent_spec.is_nullish() {
			self.spec = sent_spec.clone();
			self.kept = false;
		}
		let before = (self.spec.clone(), self.scene.clone());
		let edited = if !sent_edit.is_nullish() { Some(apply_edit(&self.spec, &sent_edit, &self.scene)?) } else { None };
		if let Some(e) = &edited {
			if get(e, "error") == JsVal::Undef {
				self.spec = get(e, "spec");
				self.scene = get(e, "scene");
			}
		}
		let keeps: Vec<&str> = [("scene", &sent_scene), ("spec", &sent_spec)].into_iter().filter(|(_, v)| plain(v)).map(|(k, _)| k).collect();
		let edit_did = edited.as_ref().map(|e| get(e, "did")).unwrap_or(JsVal::Undef);
		let base = |me: &CompileTool| vec![("n", n(nn)), ("scene", me.scene.clone()), ("spec", me.spec.clone()), ("shown", JsVal::Null), ("images", arr(vec![])), ("files", arr(vec![])), ("buildMs", n(0.0)), ("renderMs", n(0.0)), ("edit", edit_did.clone()), ("kept", b(me.kept))];
		let base0 = base(self);
		let reject = |me: &mut CompileTool, error: String, lines: Vec<String>| -> Res<(JsVal, Option<(Vec<String>, Vec<String>)>)> {
			let parts = me.parts_now()?;
			if edited.is_some() {
				me.spec = before.0.clone();
				me.scene = before.1.clone();
			}
			let mut text_l: Vec<String> = vec![format!("motion {}: rejected, nothing compiled", ns(nn))];
			text_l.extend(lines);
			if let Some(e) = &edited {
				text_l.push(format!("The edit was not kept{}", if keeps.contains(&"spec") { ".".to_string() } else { format!(": the spec{} before this call.", if truthy(&get(&get(e, "did"), "scene")) { " and the scene are as they were" } else { " is as it was" }) }));
			}
			if !keeps.is_empty() {
				text_l.push(format!("The tool keeps this call's {} as sent, though nothing compiled.", keeps.join(" and ")));
			}
			if me.last.is_some() {
				text_l.push("The last compiled clip is unchanged.".into());
			}
			if truthy(&sent_report) {
				text_l.push("The report was not taken: the run goes on.".into());
			}
			let mut f = base0.clone();
			f[1].1 = me.scene.clone();
			f[2].1 = me.spec.clone();
			f.push(("status", s("rejected")));
			f.push(("error", s(error)));
			f.push(("parts", obj(vec![("names", strs(&parts.0)), ("lines", strs(&parts.1))])));
			f.push(("text", s(text_l.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"))));
			f.push(("ms", n(t0.elapsed().as_secs_f64() * 1000.0)));
			Ok((obj(f), Some(parts)))
		};
		if let Some(e) = &edited {
			let err = get(e, "error");
			if err != JsVal::Undef {
				return reject(self, text(&err), vec![text(&err)]);
			}
		}
		let placing = self.spec.is_nullish() && plain(&self.scene);
		let bad = problems_r(&self.scene, &if placing { obj(vec![]) } else { self.spec.clone() }, self.f("turn"), self.f("body"), self.f("inside"), !truthy(&self.shapes));
		if !bad.is_empty() {
			return reject(self, bad[0].clone(), bad.iter().take(8).cloned().collect());
		}
		if placing {
			let m = self.measured(&self.scene.clone(), &obj(vec![]), None)?;
			match &m.built {
				Compiled::Err { error, .. } => return reject(self, error.clone(), vec![format!("engine error: {error}")]),
				Compiled::Ok { clip, .. } => self.write_clip(&serialize_clip(clip, &clip.stats)),
			}
			let mut f = base(self);
			f.push(("status", s("placed")));
			f.push(("text", placed_text(&n(nn), &self.scene, &sent_report, &edited.as_ref().map(|e| get(e, "said")).unwrap_or(JsVal::Undef))?));
			f.push(("ms", n(t0.elapsed().as_secs_f64() * 1000.0)));
			return Ok((obj(f), None));
		}
		let look = if plain(&sent_look) { Some(sent_look.clone()) } else { None };
		if let Some(lk) = &look {
			let view = get(lk, "view");
			if view != JsVal::Undef && view_of(&s(text(&view))).is_none() {
				return reject(self, format!("look.view \"{}\"", text(&view)), vec![format!("look.view: want one of {}, got {}", VIEWS.iter().map(|v| v.0).collect::<Vec<_>>().join(", "), json(&view))]);
			}
			let frames = get(lk, "frames");
			if frames != JsVal::Undef && !matches!(&frames, JsVal::Arr(a) if !a.is_empty() && a.len() <= MAX_LOOK && a.iter().all(is_int)) {
				return reject(self, "look.frames".into(), vec![format!("look.frames: want 1 to {MAX_LOOK} whole frame numbers, got {}", json(&frames))]);
			}
		}
		let chars = items(&get(&self.scene, "characters"));
		let mut ids: Vec<JsVal> = chars.iter().map(|e| get(e, "id")).collect();
		ids.extend(items(&get(&self.scene, "props")).iter().map(|e| get(e, "id")));
		let focus: Option<Vec<JsVal>> = look.as_ref().and_then(|lk| {
			let f = get(lk, "focus");
			if f.is_nullish() {
				None
			} else {
				Some(match f {
					JsVal::Arr(a) => a.to_vec(),
					x => vec![x],
				})
			}
		});
		let joints = &rig().joints;
		let joint_ok = |e: &JsVal| plain(e) && chars.iter().any(|c| same(&get(c, "id"), &get(e, "of"))) && get(e, "joint").str().is_some_and(|j| joints.iter().any(|x| x == j));
		if let Some(fc) = &focus {
			if fc.iter().any(|e| !(matches!(e, JsVal::Str(_) | JsVal::Num(_) | JsVal::Bool(_) | JsVal::Null | JsVal::Undef) && includes(&ids, e)) && !joint_ok(e)) {
				let lk = look.as_ref().unwrap();
				return reject(self, "look.focus".into(), vec![format!("look.focus: want ids or {{ joint, of }} of a character's joint, got {} (scene ids: {}; joints: {})", json(&get(lk, "focus")), ids.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(", "), joints.join(" "))]);
			}
		}
		if let Some(lk) = &look {
			let props = get(lk, "props");
			if props != JsVal::Undef && !same(&props, &s("solid")) && !same(&props, &s("outline")) {
				return reject(self, "look.props".into(), vec![format!("look.props: want \"solid\" or \"outline\", got {}", json(&props))]);
			}
		}

		let tm = std::time::Instant::now();
		let ready = self.prepared(&self.scene.clone(), &self.spec.clone())?;
		let reused: Option<Last> = self.last.as_ref().filter(|l| l.key == ready.key).cloned();
		let m: Measured = match &reused {
			Some(l) => l.m.clone(),
			None => self.measured(&self.scene.clone(), &self.spec.clone(), Some(ready))?,
		};
		let measured_ms = ms_since(tm);
		let (set, def, world, key) = (m.ready.set.clone(), m.ready.def.clone(), m.ready.world.clone(), m.ready.key.clone());
		let (clip, aux, aux_js, parsed, stretch, built_ms) = match &m.built {
			Compiled::Err { error, where_ } => {
				let off_line = offender_r(&self.spec, &world, &self.name, Some(&m.built));
				let e = error.clone();
				let w = where_.clone();
				return reject(self, e.clone(), vec![format!("engine error: {e}{}", w.map(|x| format!(" ({x})")).unwrap_or_default()), off_line]);
			}
			Compiled::Ok { clip, aux, aux_js, parsed, stretch, build_ms } => (clip.clone(), aux.clone(), aux_js.clone(), parsed.clone(), *stretch, *build_ms),
		};
		let build_ms = if reused.is_some() { 0.0 } else { built_ms };
		let ff = num(&get(&parsed, "frameCount"));
		let rows = m.rows.clone();
		if reused.is_none() {
			let mut checks = obj(vec![]);
			for r in &rows {
				jsv::set(&mut checks, &text(&get(r, "key")), obj(vec![("value", get(r, "value")), ("unit", get(r, "unit")), ("frame", get(r, "frame"))]));
			}
			let stats = spread(&clip.stats, vec![("buildMs", n(build_ms)), ("stretch", n(stretch)), ("checks", checks)]);
			self.write_clip(&serialize_clip(&clip, &stats));
		}
		// what this compile changed against the one before it
		let kept0: Option<Option<Base>> = if self.touched { self.base.clone() } else { None };
		let based: Option<Base> = if self.last.is_none() { kept0.clone().flatten().filter(|k| k.key != key) } else { None };
		let changed = self.last.as_ref().map(|l| l.key.clone()) != Some(key.clone());
		let prev_rows: Option<Vec<JsVal>> = match &based {
			Some(bs) => Some(bs.told.clone()),
			None => self.prev_rows.clone(),
		};
		let against_parsed: Option<JsVal> = self.last.as_ref().map(|l| match &l.m.built { Compiled::Ok { parsed, .. } => parsed.clone(), _ => JsVal::Null }).or_else(|| based.as_ref().map(|b| b.parsed.clone()));
		let diff = if changed && against_parsed.as_ref().is_some_and(truthy) { clip_diff(against_parsed.as_ref().unwrap(), &parsed)? } else { JsVal::Null };
		let part: Option<(f64, f64)> = if truthy(&diff) && truthy(&get(&diff, "same")) && alen(&get(&diff, "changed")) > 0 {
			let ch = items(&get(&diff, "changed"));
			Some((at_n(&ch[0], 0), at_n(&ch[ch.len() - 1], 1)))
		} else {
			None
		};
		let since = if based.is_some() { diff.clone() } else if changed && self.last.is_some() && self.start.as_ref().is_some_and(truthy) { clip_diff(self.start.as_ref().unwrap(), &parsed)? } else { JsVal::Null };
		let span = span_line(&diff, if based.is_some() { "the motion you started from (the kept scene and spec, compiled)" } else { "the previous compile" });
		let from = if based.is_none() { "the previous compile" } else if !span.is_empty() { "the motion you started from" } else { "the motion you started from (the kept scene and spec, compiled)" };
		// sheets
		let t1 = std::time::Instant::now();
		let mut sheets: Vec<(String, Sheet, String)> = Vec::new();
		let mut shown: Vec<JsVal> = Vec::new();
		let mut draw_ms = 0.0;
		let mut draw = |o: &Options, draw_ms: &mut f64| {
			let t = std::time::Instant::now();
			let sh = draw_sheet_r(&parsed, o);
			*draw_ms += t.elapsed().as_secs_f64() * 1000.0;
			sh
		};
		if changed {
			let frames = match part {
				Some((a, bq)) => boundary_frames_r(&self.spec, ff, SHEET, a, bq),
				None => boundary_frames_r(&self.spec, ff, SHEET, 0.0, ff - 1.0),
			};
			let main = draw(&Options { frames: Some(frames.clone()), view: s("three"), ..Default::default() }, &mut draw_ms);
			let says = format!("overview{}, frames {}, view three, the whole scene in frame", part.map(|(a, bq)| format!(" of the changed stretch f{}-{}", ns(a), ns(bq))).unwrap_or_default(), main.frames.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" "));
			shown.push(obj(vec![("frames", nums(&main.frames)), ("view", s(main.view.clone())), ("focus", arr(vec![]))]));
			let small = main.figure_px < SMALL_FIGURE;
			sheets.push((format!("sheet-{}.png", ns(nn)), main, says));
			if small {
				let fc: Vec<JsVal> = items(&get(&parsed, "characters")).iter().map(|c| get(c, "id")).collect();
				let close = draw(&Options { frames: Some(frames.clone()), view: s("three"), focus: Some(fc.clone()), ..Default::default() }, &mut draw_ms);
				shown.push(obj(vec![("frames", nums(&close.frames)), ("view", s(close.view.clone())), ("focus", arr(fc))]));
				sheets.push((format!("sheet-{}-close.png", ns(nn)), close, "the overview's frames framed on the characters (the figure is small in the overview)".into()));
			}
		}
		if let Some(lk) = &look {
			let view = or(&get(lk, "view"), s("three"));
			let lf = get(lk, "frames");
			let frames = if lf == JsVal::Undef { boundary_frames_r(&self.spec, ff, SHEET, 0.0, ff - 1.0) } else { items(&lf).iter().map(num).collect() };
			let asked = draw(&Options { frames: Some(frames), view: view.clone(), focus: focus.clone(), outline: same(&get(lk, "props"), &s("outline")), ..Default::default() }, &mut draw_ms);
			let named: Option<Vec<JsVal>> = focus.as_ref().map(|fc| fc.iter().map(|e| if plain(e) { s(format!("{}'s {}", text(&get(e, "of")), text(&get(e, "joint")))) } else { e.clone() }).collect());
			let says = format!("your look, frames {}, view {}, {}{}", asked.frames.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" "), text(&view), match &named { Some(nm) => format!("framed on {}", nm.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(" and ")), None => "the whole scene in frame".into() }, if same(&get(lk, "props"), &s("outline")) { ", props as outlines" } else { "" });
			shown.push(obj(vec![("frames", nums(&asked.frames)), ("view", view.clone()), ("focus", arr(named.clone().unwrap_or_default()))]));
			sheets.push((format!("sheet-{}-look.png", ns(nn)), asked, says));
		}
		// the told rows
		let told: Vec<JsVal> = if changed || self.prev_rows.is_none() { told_rows_r(&rows, &self.feature, &mut self.settled_said, ff) } else { self.prev_rows.clone().unwrap() };
		let looked = if !changed { look.as_ref().and_then(|lk| { let f = items(&get(lk, "frames")); if truthy(&get(lk, "frames")) { let v: Vec<f64> = f.iter().map(num).collect(); Some((min_of(&v), max_of(&v))) } else { None } }) } else { None };
		let streak = if changed || self.streak.is_none() { streak_of_r(&told, &self.streak.clone().unwrap_or(JsVal::Undef)) } else { self.streak.clone().unwrap() };
		let hushed_before = if changed { None } else { self.hushed.clone() };
		let at = At { diff: diff.clone(), frames: ff, look: looked, against: from.to_string(), unseen: based.is_some(), hushed: hushed_before.as_deref() };
		let checks2 = check_lines_r(&told, prev_rows.as_deref(), &get(&streak, "counts"), &at, &mut self.memo)?;
		let fresh: Vec<String> = self.about.iter().map(|x| x.0.clone()).filter(|k| !self.rows_said.contains(k) && told.iter().any(|r| text(&get(r, "key")).starts_with(k.as_str()))).collect();
		let worst = if changed { spikes_r(&told.iter().filter(|t| !checks2.hushed.contains(t)).cloned().collect::<Vec<_>>(), ff) } else { vec![] };
		if !worst.is_empty() {
			let strips: Vec<Sheet> = worst.iter().map(|w| draw(&Options { frames: Some(w.frames.clone()), view: s("three"), focus: if w.focus.is_empty() { None } else { Some(w.focus.clone()) }, cols: Some(3), label: Some(w.label.clone()), ..Default::default() }, &mut draw_ms)).collect();
			let says = format!("one row per spike, the frames around its worst frame: {}", worst.iter().map(|w| format!("\"{}\" f{}-{}{}", w.label, ns(w.frames[0]), ns(*w.frames.last().unwrap()), if truthy(&w.who) { format!(" ({})", text(&w.who)) } else { String::new() })).collect::<Vec<_>>().join(", "));
			sheets.push((format!("sheet-{}-worst.png", ns(nn)), stack_sheets_r(&strips), says));
		}
		let table = sheets.iter().position(|x| x.0.ends_with("-look.png")).map(|k| k + 1).unwrap_or(1);
		let table_frames: Option<Vec<f64>> = sheets.get(table - 1).map(|x| x.1.frames.clone());
		let te = std::time::Instant::now();
		let mut images = Vec::new();
		for (file, sheet, _) in &sheets {
			let png = encode_png_r(&sheet.rgba, sheet.width, sheet.height);
			let _ = std::fs::write(self.out_dir.join(file), &png);
			images.push(obj(vec![("data", s(base64(&png))), ("mimeType", s("image/png"))]));
			self.images.push(Image { file: file.clone(), sheet: sheet.clone(), png });
		}
		let encode_ms = ms_since(te);
		let render_ms = ms_since(t1);
		let tt = std::time::Instant::now();
		let parts = self.parts_now()?;
		// the blocks, each line said once and then only where it changed (hush.rs)
		let repeat = get(&aux_js, "repeat");
		let repeat_line = if truthy(&get(&repeat, "added")) || truthy(&get(&repeat, "dropped")) { format!("repeat: {} actions added by the repeats{}", text(&get(&repeat, "added")), if truthy(&get(&repeat, "dropped")) { format!(", {} left out because they fall after the last frame", text(&get(&repeat, "dropped"))) } else { String::new() }) } else { String::new() };
		let carried = get(&aux_js, "carried");
		let carried_line = if truthy(&carried) { format!("carried: {} (that body moves it itself, by its hands or by what rides on it, so the two do not settle)", entries(&carried).iter().map(|(id, d)| format!("{id} ends up to {} mm from where the body on it followed it", ns(round(num(d) * 1000.0)))).collect::<Vec<_>>().join("; ")) } else { String::new() };
		let mut blocks = vec![Block::new("repeat", vec![repeat_line], 0, Label::Empty), Block::new("carried", vec![carried_line], 0, Label::Empty)];
		if self.f("pace") {
			blocks.push(Block::new("travel", travel_lines_r(&parsed, &aux_js, &m.as_built)?, 1, Label::Default));
			blocks.push(Block::new("air", cc_motion::m::air_told::air_lines(&parsed, &aux)?, 1, Label::Default));
			blocks.push(Block::new("legs", cc_motion::m::legs_told::leg_lines(&parsed, &aux)?, 1, Label::Default));
		}
		blocks.push(Block::new("lines", cc_motion::m::line_told::line_lines(&parsed, &aux)?, 1, Label::Default));
		let mut st = Block::new("state table", match &table_frames {
			Some(tf) => {
				let mut v = vec![format!("at the frames of image {table} (world metres, yaw in degrees):")];
				v.extend(state_table_r(&parsed, tf).split('\n').map(|x| x.to_string()));
				v
			}
			None => vec![],
		}, 2, Label::Row);
		st.keep = true;
		blocks.push(st);
		let mut im = Block::new("images", sheets.iter().enumerate().map(|(k, x)| format!("image {}: {}", k + 1, x.2)).collect(), 0, Label::Default);
		im.caption = true;
		im.keep = true;
		blocks.push(im);
		let (said_blocks, saved) = self.hush.tell(nn, &blocks);
		let told_arr = arr(checks2.told.clone());
		let taken = report_taken(&sent_report, &b(seen), &told_arr, &if prev_rows.is_some() { b(true) } else { JsVal::Null })?;
		let mut text_l: Vec<String> = vec![format!("motion {}: compiled, {} frames = {} s at 24 fps, {}, clip valid", ns(nn), ns(ff), num_d(ff / CLIP_FPS, 1), match &reused { Some(l) => format!("the clip of motion {} (same scene and spec as built, not built again)", ns(l.n)), None => format!("build {} ms", ns(build_ms)) })];
		text_l.push(edited.as_ref().map(|e| text(&or(&get(e, "said"), s("")))).unwrap_or_default());
		let sent_obj = obj(vec![("scene", sent_scene.clone()), ("spec", sent_spec.clone())]);
		text_l.extend(items(&resent_lines(&held, &sent_obj)?).iter().map(text));
		text_l.push(span.clone());
		text_l.push(if based.is_some() || !truthy(&since) || json(&get(&since, "by")) == json(&get(&diff, "by")) { String::new() } else { span_line(&since, "the motion you started from") });
		text_l.extend(said_blocks[0].iter().cloned());
		text_l.extend(said_blocks[1].iter().cloned());
		text_l.push(if !set.is_empty() && set.join(",") != self.movers_said { format!("note: moves: true was set on {} because the spec moves {}", set.join(", "), if set.len() > 1 { "them" } else { "it" }) } else { String::new() });
		let bt = bodies_text(&def, self.body);
		text_l.push(if bt != self.bodies_said { if bt.is_empty() { "bodies: every character at scale 1, none with a tint".into() } else { bt.clone() } } else { String::new() });
		let shapes = self.shapes.clone();
		text_l.extend(shape_lines_r(&def, &shapes, &mut self.said));
		text_l.extend(checks2.lines.iter().cloned());
		text_l.extend(fresh.iter().map(|k| self.about.iter().find(|x| x.0 == *k).unwrap().1.clone()));
		text_l.extend(parts.1.iter().cloned());
		for blk in said_blocks.iter().skip(2) {
			text_l.extend(blk.iter().cloned());
		}
		let notes: Vec<String> = items(&get(&parsed, "notes")).iter().map(text).collect();
		text_l.push(if self.notes_said { String::new() } else { format!("engine limits (said once): {}", if get(&self.feature, "assist") == JsVal::Bool(false) { let mut v: Vec<String> = notes.iter().filter(|x| !x.starts_with("reach assist")).cloned().collect(); v.push(NO_ASSIST.into()); v.join("; ") } else { notes.join("; ") }) });
		text_l.push(text(&get(&taken, "line")));
		let text_s = text_l.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
		let tell_ms = round((render_ms - draw_ms - encode_ms + ms_since(tt)) * 10.0) / 10.0;
		self.notes_said = true;
		for k in &fresh {
			if !self.rows_said.contains(k) {
				self.rows_said.push(k.clone());
			}
		}
		self.movers_said = set.join(",");
		self.bodies_said = bt;
		self.prev_rows = Some(told.clone());
		self.streak = Some(streak);
		self.hushed = Some(checks2.hushed.clone());
		self.compiles += 1.0;
		if self.last.is_none() && self.seed.as_ref().is_some_and(|x| truthy(&x.0)) {
			self.start = Some(match &kept0 {
				None => parsed.clone(),
				Some(k) => k.as_ref().map(|b| b.parsed.clone()).unwrap_or(JsVal::Null),
			});
		}
		self.base = Some(None);
		let unchanged = if truthy(&diff) { obj(vec![("same", get(&diff, "same")), ("changed", get(&diff, "changed")), ("by", get(&diff, "by")), ("against", s(if based.is_some() { "kept" } else { "previous" }))]) } else { JsVal::Null };
		let since_kept = if truthy(&since) { obj(vec![("same", get(&since, "same")), ("changed", get(&since, "changed")), ("by", get(&since, "by"))]) } else { JsVal::Null };
		let reused_n = reused.as_ref().map(|l| l.n);
		self.last = Some(match reused {
			Some(mut l) => {
				l.spec = self.spec.clone();
				l
			}
			None => Last { n: nn, key: key.clone(), spec: self.spec.clone(), m: Measured { ready: Ready { set: set.clone(), def: def.clone(), world: world.clone(), key: key.clone() }, built: Compiled::Ok { clip, aux, aux_js, parsed: parsed.clone(), stretch, build_ms: built_ms }, rows: rows.clone(), as_built: m.as_built.clone() }, build_ms },
		});
		let mut f = base(self);
		f.push(("status", s("ok")));
		f.push(("text", s(text_s)));
		f[4].1 = arr(images);
		f[5].1 = strs(&sheets.iter().map(|x| self.out_dir.join(&x.0).to_string_lossy().to_string()).collect::<Vec<_>>());
		f[6].1 = n(build_ms);
		if let Some(rn) = reused_n {
			f.push(("reused", n(rn)));
		}
		f[7].1 = n(render_ms);
		f.push(("rows", arr(rows)));
		f.push(("told", told_arr));
		f[3].1 = arr(shown);
		f.push(("unchanged", unchanged));
		f.push(("sinceKept", since_kept));
		f.push(("unlisted", n(told.iter().filter(|t| truthy(&get(t, "unlisted"))).count() as f64)));
		if get(&taken, "report") != JsVal::Undef {
			f.push(("report", get(&taken, "report")));
		}
		f.push(("parts", obj(vec![("names", strs(&parts.0)), ("lines", strs(&parts.1))])));
		f.push(("measureMs", n(round((measured_ms - build_ms) * 10.0) / 10.0)));
		f.push(("drawMs", n(round(draw_ms * 10.0) / 10.0)));
		f.push(("tellMs", n(tell_ms)));
		f.push(("encodeMs", n(encode_ms)));
		if let Some((bms, bat)) = &self.baseline {
			if !seen {
				f.push(("baseline", obj(vec![("ms", n(*bms)), ("at", s(bat.clone()))])));
			}
		}
		f.push(("hushed", obj(vec![("lines", n(saved.lines)), ("chars", n(saved.chars))])));
		f.push(("ms", n(t0.elapsed().as_secs_f64() * 1000.0)));
		Ok((obj(f), Some(parts)))
	}
}

/// `boundaryFrames(spec, F, max = SHEET, from = 0, to = F - 1)`.
pub fn boundary_frames(spec: &JsVal, f: &JsVal, max: &JsVal, from: &JsVal, to: &JsVal) -> Res<JsVal> {
	let ff = num(f);
	Ok(nums(&boundary_frames_r(spec, ff, if *max == JsVal::Undef { SHEET } else { num(max) as usize }, if *from == JsVal::Undef { 0.0 } else { num(from) }, if *to == JsVal::Undef { ff - 1.0 } else { num(to) })))
}

/// `createCompileTool(options)`: the tool's methods as the JS object names them; the tool itself is CompileTool::new
/// (a Rust value with state, which a JS value cannot hold).
pub fn create_compile_tool(arg0: &JsVal) -> Res<JsVal> {
	let tool = CompileTool::new(arg0)?;
	Ok(obj(vec![("call", JsVal::Fn("call".into(), None)), ("clipFile", s(tool.clip_file.to_string_lossy().to_string())), ("outDir", s(tool.out_dir.to_string_lossy().to_string())), ("prepare", JsVal::Fn("prepare".into(), None)), ("setShapes", JsVal::Fn("setShapes".into(), None))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("boundaryFrames", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let max: JsVal = call.arg(2);
			let from: JsVal = call.arg(3);
			let to: JsVal = call.arg(4);
			let result_ = boundary_frames(&spec, &f, &max, &from, &to);
			call.done(result_)
		}),
		("createCompileTool", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = create_compile_tool(&arg0);
			call.done(result_)
		}),
	]
}
