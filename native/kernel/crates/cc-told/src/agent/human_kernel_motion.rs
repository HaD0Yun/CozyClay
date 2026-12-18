//! bin/agent/human-kernel-motion.mjs (281 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_human_kernel_motion
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): KERNEL_SAYS, KERNEL_SAYS_INSTALLED.
//! Left to the host (not ported, PORT-told.md "Not ported"): kernelMotionOn, useKernelMotion, writerDeps.
//! Async in the JS (no trace; checked by the whole oracle): fulfilAsks.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use super::human_kernel_install::{active_scene, Editor, Hub};
use super::motion_door::answer_of_v;
use super::motion_engine::motion_off_of;
use super::motion_facts::{facts_answer_v, facts_of_v};
use super::motion_fit::install_fit_v;
use super::motion_request::request_of_v;
use super::motion_run::{run_motion_v, RunCtx};
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use crate::studio::scene::{js_trim, local, studio_scene};
use crate::types::{Drawn, Writer};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const FPS: f64 = 24.0;
/// The fields of the page's motion answer the kernel's fulfil answer says in its own words.
pub const KERNEL_SAYS: [&str; 6] = ["ok", "report", "missing", "installed", "notInstalled", "undo"];
pub const KERNEL_SAYS_INSTALLED: [&str; 2] = ["frames", "characters"];

/// The words a Writer answers with when its model session has not run yet: an ask whose writer is pending ends the
/// loop there, unanswered (no fulfil), and fulfil_asks_v gives this error with the asks answered before it. A kernel
/// that answers an ask in two steps (the host runs the writer between them) reads it as "run the writer".
pub const WRITER_PENDING: &str = "\u{0}the motion writer has not run yet";

/// The kernel a human project's asks are answered on (the `cozykernel serve` protocol: method, session, params).
pub trait Kernel {
	fn call(&mut self, method: &str, session: &str, params: &JsVal) -> Result<JsVal, JsErr>;
}

/// framesSentence(frames).
pub fn frames_sentence_of(frames: f64) -> String {
	format!("The clip is {} frames long ({} s at {} fps).", ns(frames), ns(round((frames / FPS) * 10.0) / 10.0), ns(FPS))
}
/// `framesSentence(frames)`.
pub fn frames_sentence(frames: &JsVal) -> Res<JsVal> {
	Ok(s(frames_sentence_of(to_number(frames))))
}
/// namesSentence(pairs).
pub fn names_sentence_of(pairs: &[(String, String)]) -> Option<String> {
	if pairs.is_empty() {
		return None;
	}
	Some(format!("The people this note names, by their ids in the Studio scene below: {}.", pairs.iter().map(|(nm, id)| format!("{nm} = {id}")).collect::<Vec<_>>().join(", ")))
}
/// `namesSentence(pairs)`.
pub fn names_sentence(pairs: &JsVal) -> Res<JsVal> {
	let p: Vec<(String, String)> = arr(pairs).iter().map(|x| (js_string(x.get("0")), js_string(x.get("1")))).collect();
	Ok(names_sentence_of(&p).map(s).unwrap_or(NULL))
}
fn is_int(v: &JsVal) -> bool {
	matches!(v, JsVal::Num(x) if x.is_finite() && x.fract() == 0.0)
}
/// noteOf(ask, { timeline, names }).
pub fn note_of_v(ask: &JsVal, timeline: &JsVal, names: &[(String, String)]) -> String {
	let frames = if is_int(ask.get("frames")) { Some(to_number(ask.get("frames"))) } else if is_int(timeline) { Some(to_number(timeline)) } else { None };
	let mut parts: Vec<String> = Vec::new();
	if truthy(ask.get("words")) {
		parts.push(js_string(ask.get("words")));
	}
	if let Some(f) = frames {
		parts.push(frames_sentence_of(f));
	}
	if let Some(t) = names_sentence_of(names) {
		parts.push(t);
	}
	parts.join("\n")
}
/// `noteOf(ask, { timeline = null, names = [] } = {})`.
pub fn note_of(ask: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	let names: Vec<(String, String)> = arr(arg1.get("names")).iter().map(|x| (js_string(x.get("0")), js_string(x.get("1")))).collect();
	Ok(s(note_of_v(ask, if matches!(arg1.get("timeline"), JsVal::Undef) { &NULL } else { arg1.get("timeline") }, &names)))
}
fn bound_of(document: &JsVal) -> Vec<(JsVal, JsVal)> {
	let mut out: Vec<(JsVal, JsVal)> = Vec::new();
	for nm in arr(active_scene(document).get("stage").get("kernel").get("names")) {
		if nm.get("kind").str() == Some("person") && nm.get("id").str().is_some() {
			match out.iter_mut().find(|(k, _)| same_key(k, nm.get("id"))) {
				Some(e) => e.1 = nm.get("name").clone(),
				None => out.push((nm.get("id").clone(), nm.get("name").clone())),
			}
		}
	}
	out
}
fn people_names(document: &JsVal, read: &JsVal, env: &JsVal) -> Result<Vec<(String, String)>, JsErr> {
	let off = motion_off_of(env)?;
	let has_off = |k: &str| off.iter().any(|x| x == k);
	let bound = bound_of(document);
	if bound.is_empty() {
		return Ok(vec![]);
	}
	let studio = studio_scene(read, &o(vec![("turn", b(!has_off("turn"))), ("body", b(!has_off("body"))), ("kinds", b(!has_off("kinds")))])).map_err(JsErr::from)?;
	Ok(entries(studio.get("ids").get("characters"))
		.into_iter()
		.filter_map(|(writer_id, row_id)| {
			let name = bound.iter().find(|(k, _)| same_key(k, &row_id)).map(|(_, v)| v.clone()).unwrap_or(U);
			if truthy(&name) && js_string(&name) != writer_id { Some((js_string(&name), writer_id)) } else { None }
		})
		.collect())
}
/// afterNote(env): { before, after } of the request's sentence on the Studio agent's work after the writer, or None.
pub fn after_note_of(env: &JsVal) -> Result<Option<(String, String)>, JsErr> {
	let off = motion_off_of(env)?;
	let flags = (!off.iter().any(|x| x == "body"), !off.iter().any(|x| x == "kinds"));
	let none = o(vec![("characters", a(vec![])), ("props", a(vec![]))]);
	let before = request_of_v(&o(vec![("note", NULL)]), 0.0, &none, &NULL, flags.0, flags.1);
	let noted = request_of_v(&o(vec![("note", s("."))]), 0.0, &none, &NULL, flags.0, flags.1);
	let after = match noted.rfind(&before) { Some(at) => noted[at + before.len()..].to_string(), None => String::new() };
	Ok(if js_trim(&after).is_empty() { None } else { Some((before, after)) })
}
/// `afterNote(env = process.env)`.
pub fn after_note(env: &JsVal) -> Res<JsVal> {
	let env = if env.is_nullish() { local::process_env() } else { env.clone() };
	Ok(match after_note_of(&env).map_err(cc_motion::types::Thrown::from)? {
		Some((b_, a_)) => o(vec![("before", s(b_)), ("after", s(a_))]),
		None => NULL,
	})
}
/// resultOf(done): what the kernel keeps of runMotion's answer.
fn result_of(done: &JsVal) -> Ob {
	let mut out = Ob::new();
	for k in ["name", "report", "frames", "clipSeconds", "tookSeconds", "compiles", "characterIds", "objectIds", "used", "writer"] {
		if !done.get(k).is_nullish() {
			out.set(k, done.get(k).clone());
		}
	}
	let missing = done.get("missing").str().map(|m| js_trim(m).to_string()).filter(|m| !m.is_empty());
	if let Some(m) = missing {
		let report = out.0.iter().find(|(k, _)| k == "report").map(|(_, v)| v.clone()).unwrap_or(U);
		if !local::x_has_missing_line(&report) {
			let mut parts: Vec<String> = Vec::new();
			if report.str().is_some_and(|t| !js_trim(t).is_empty()) {
				parts.push(js_string(&report));
			}
			parts.push(format!("Missing: {m}"));
			out.set("report", s(parts.join("\n")));
		}
	}
	out
}
/// toldOf(answer): the page's answer less what the kernel says, or null.
pub fn told_of_v(answer: &JsVal) -> JsVal {
	let installed = answer.get("installed").bool() == Some(true);
	let says = |k: &str| KERNEL_SAYS.contains(&k) || (installed && KERNEL_SAYS_INSTALLED.contains(&k));
	let told: Vec<(String, JsVal)> = entries(answer).into_iter().filter(|(k, v)| !says(k) && !v.is_nullish()).collect();
	if told.is_empty() { NULL } else { JsVal::object(told) }
}
/// `toldOf(answer)`.
pub fn told_of(answer: &JsVal) -> Res<JsVal> {
	Ok(told_of_v(answer))
}
/// peopleOf(document, ids).
pub fn people_of_v(document: &JsVal, ids: &JsVal) -> JsVal {
	let bound = bound_of(document);
	let mut ob = Ob::new();
	for (writer_id, studio_id) in entries(ids) {
		if let Some((_, nm)) = bound.iter().find(|(k, _)| same_key(k, &studio_id)) {
			ob.set(&js_string(nm), s(format!("{writer_id} ({})", js_string(&studio_id))));
		}
	}
	if ob.0.is_empty() { NULL } else { ob.done() }
}
/// `peopleOf(document, ids)`.
pub fn people_of(document: &JsVal, ids: &JsVal) -> Res<JsVal> {
	Ok(people_of_v(document, ids))
}
fn reason(e: Option<&JsErr>) -> String {
	match e {
		Some(e) => format!("{}{}", e.code.as_ref().map(|c| format!("{c}: ")).unwrap_or_default(), e.message),
		None => "the motion was not made".into(),
	}
}
/// The writer with the request less the sentence afterNote finds (writerDeps).
struct Cut<'w> {
	inner: &'w mut dyn Writer,
	cut: Option<(String, String)>,
}
impl Writer for Cut<'_> {
	fn run(&mut self, args: &JsVal) -> Res<JsVal> {
		match (&self.cut, args.get("request").str()) {
			(Some((before, after)), Some(req)) => {
				let whole = format!("{before}{after}");
				let next = match req.find(&whole) { Some(at) => format!("{}{}{}", &req[..at], before, &req[at + whole.len()..]), None => req.to_string() };
				let mut a2 = args.clone();
				set(&mut a2, "request", s(next));
				self.inner.run(&a2)
			}
			_ => self.inner.run(args),
		}
	}
}

/// fulfilAsks({ kernel, session, words, figure, env, writer, memoryKey }): every ask the session holds as asked,
/// oldest first; each answered by the kernel's fulfil with the install's ops and the result. hooks(editor): a
/// recorder's view of each ask's editor. -> [(ask, the kernel's fulfil answer)], or Err with the asks answered before it.
pub fn fulfil_asks_v<'d>(kernel: &mut dyn Kernel, session: &str, words: &JsVal, figure: &JsVal, env: &JsVal, writer: &mut dyn Writer, memory_key: Option<&str>, drawn: &'d dyn Drawn, hooks: &dyn Fn(&mut Editor<'d>)) -> Result<Vec<(JsVal, JsVal)>, (JsErr, Vec<(JsVal, JsVal)>)> {
	let mut answered: Vec<(JsVal, JsVal)> = Vec::new();
	let asks = match kernel.call("asks", session, &o(vec![("status", s("asked"))])) { Ok(r) => r.get("asks").clone(), Err(e) => return Err((e, answered)) };
	let cut = if arr(&asks).is_empty() { None } else { match after_note_of(env) { Ok(c) => c, Err(e) => return Err((e, answered)) } };
	let mut cutw = Cut { inner: writer, cut };
	for ask in arr(&asks) {
		let step = (|| -> Result<JsVal, JsErr> {
			let document = kernel.call("doc", session, &o(vec![]))?.get("document").clone();
			let mut editor = Editor::new(&document, ask, figure, drawn)?;
			hooks(&mut editor);
			let read0 = editor.describe_now(&o(vec![]));
			let timeline = or(active_scene(&document).get("shotDocument").get("frameCount"), &n(360.0)).clone();
			let note = note_of_v(ask, &timeline, &people_names(&document, &read0, env)?);
			let key = memory_key.map(String::from).unwrap_or_else(|| session.to_string());
			let mut ctx = RunCtx::default();
			let mut seen_facts: JsVal = NULL;
			let mut done: Option<JsVal> = None;
			let mut failed: Option<JsErr> = None;
			let mut page: JsVal = NULL;
			let ids_cell = std::cell::RefCell::new(NULL);
			let note_v = if note.is_empty() { NULL } else { s(note.clone()) };
			let run = {
				// onScene sets seen.ids before the writer runs: the facts of each compile read them (run_with_ids)
				let mut on_compiled = |compiled: &JsVal| {
					if truthy(compiled.get("placed")) {
						return;
					}
					let spec = if compiled.get("spec").is_nullish() { NULL } else { compiled.get("spec").clone() };
					let told: Vec<JsVal> = if compiled.get("told").is_nullish() { vec![] } else { arr(compiled.get("told")).to_vec() };
					seen_facts = o(vec![("n", compiled.get("n").clone()), ("facts", facts_of_v(compiled.get("clip"), &spec, &told, &ids_cell.borrow()))]);
				};
				// runMotion({ memoryKey: key }): the session's name when the caller gives no key (fulfilAsks `key`)
				run_with_ids(words, &note_v, Some(&key), &mut editor, &mut cutw, env, &mut ctx, &ids_cell, &mut on_compiled)
			};
			match run {
				Ok(d) => {
					let merged = if truthy(d.get("installed")) { Ob::new().spread(&d).spread(&install_fit_v(&key, &mut editor)).done() } else { d.clone() };
					let answer = answer_of_v(&merged);
					let mut job = o(vec![("facts", seen_facts.clone())]);
					let fa = facts_answer_v(&mut job, &d, false);
					page = told_of_v(&Ob::new().spread(&answer).spread(&fa).done());
					let people = if truthy(&page) { people_of_v(&document, &ctx.ids) } else { NULL };
					if truthy(&people) {
						page = Ob::new().with("people", people).spread(&page).done();
					}
					done = Some(d);
				}
				Err(e) => failed = Some(e),
			}
			if failed.as_ref().is_some_and(|e| e.message == WRITER_PENDING) {
				return Err(failed.unwrap());
			}
			let installed = done.as_ref().is_some_and(|d| truthy(d.get("installed")));
			let why = match done.as_ref().map(|d| d.get("notInstalled").clone()).filter(|v| !v.is_nullish()) {
				Some(v) => v,
				None => s(if failed.as_ref().and_then(|f| f.code.clone()).as_deref() == Some("studio") && ctx.refusal.is_some() {
					let (action, err) = ctx.refusal.clone().unwrap();
					format!("the motion was made, but its install was refused at {action}: {}", reason(Some(&err)))
				} else {
					reason(failed.as_ref())
				}),
			};
			let result = if installed {
				let mut r = result_of(done.as_ref().unwrap()).with("installed", b(true));
				if truthy(&page) {
					r.set("told", page.clone());
				}
				r.done()
			} else {
				let mut r = match &done { Some(d) => result_of(d), None => Ob::new() }.with("installed", b(false)).with("notInstalled", why);
				if truthy(&page) && done.is_some() {
					r.set("told", page.clone());
				}
				r.done()
			};
			let mut params = Ob::new().with("ask", ask.get("id").clone());
			if installed {
				params.set("ops", editor.ops());
			}
			params.set("result", result);
			match kernel.call("fulfil", session, &params.done()) {
				Ok(a_) => Ok(a_),
				Err(error) => {
					if !installed {
						return Err(error);
					}
					let d = done.as_ref().unwrap();
					let r = result_of(d).with("installed", b(false)).with("notInstalled", s(format!("the motion was made ({}), but the kernel refused its records: {}", js_string(d.get("name")), reason(Some(&error))))).done();
					kernel.call("fulfil", session, &o(vec![("ask", ask.get("id").clone()), ("result", r)]))
				}
			}
		})();
		match step {
			Ok(answer) => answered.push((ask.clone(), answer)),
			Err(e) => return Err((e, answered)),
		}
	}
	Ok(answered)
}
/// runMotion with the facts reading the scene's ids (onScene) as the run gives them.
fn run_with_ids(words: &JsVal, note: &JsVal, memory_key: Option<&str>, hub: &mut dyn Hub, writer: &mut dyn Writer, env: &JsVal, ctx: &mut RunCtx, ids: &std::cell::RefCell<JsVal>, on_compiled: &mut dyn FnMut(&JsVal)) -> Result<JsVal, JsErr> {
	let mut defer: Vec<JsVal> = Vec::new();
	let r = run_motion_v(words, note, memory_key, hub, writer, env, ctx, &mut |c| defer.push(c.clone()));
	*ids.borrow_mut() = ctx.ids.clone();
	for c in &defer {
		on_compiled(c);
	}
	r
}
/// `fulfilAsks({ kernel, session, words, figure, env, ... })` (async in the JS: fulfil_asks_v over a Kernel and a Writer).
pub fn fulfil_asks(arg0: &JsVal) -> Res<JsVal> {
	Err(thrown("fulfilAsks runs on a Kernel and a Writer: call fulfil_asks_v"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("afterNote", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = after_note(&env);
			call.done(result_)
		}),
		("toldOf", |call: &mut Call| {
			let answer: JsVal = call.arg(0);
			let result_ = told_of(&answer);
			call.done(result_)
		}),
		("peopleOf", |call: &mut Call| {
			let document: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let result_ = people_of(&document, &ids);
			call.done(result_)
		}),
		("framesSentence", |call: &mut Call| {
			let frames: JsVal = call.arg(0);
			let result_ = frames_sentence(&frames);
			call.done(result_)
		}),
		("namesSentence", |call: &mut Call| {
			let pairs: JsVal = call.arg(0);
			let result_ = names_sentence(&pairs);
			call.done(result_)
		}),
		("noteOf", |call: &mut Call| {
			let ask: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = note_of(&ask, &arg1);
			call.done(result_)
		}),
	]
}
