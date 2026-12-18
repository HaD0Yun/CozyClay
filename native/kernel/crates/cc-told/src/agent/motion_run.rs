//! bin/agent/motion-run.mjs (308 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_run
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): runMotion.
#![allow(unused_variables, clippy::all)]
use super::human_kernel_install::Hub;
use super::motion_engine::{motion_off_of, motion_writer};
use super::motion_fit::{boxes_of_v, floor_cells_v, remember_bodies_v, remember_boxes_v, used_text_v};
use super::motion_kept::{attached_before_v, kept_motion_v, kept_takes_v};
use super::motion_left::left_of_v;
use super::motion_leftovers::old_stand_ins_v;
use super::motion_request::request_of_v;
use super::motion_since::{held_of_v, made_beside_of, near, not_given_of};
use super::motion_sides::travels_of_v;
use crate::studio::attach::{euler_of, same_key};
use crate::studio::install::{install_clip_v, place_set_later_v};
use crate::studio::scene::jsx::*;
use crate::studio::scene::{local, studio_scene};
use crate::types::Writer;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::cell::RefCell;
use std::collections::HashMap;

const MOTION_VARIANT: &str = "studio";
const NEAR: f64 = 0.006;
const KEPT: &str = "The compiled motion is kept: motion_result with install: true installs it.";
thread_local! {
	/// "<Studio scene id> <memoryKey>" -> the name of the run whose motion this conversation installed last there.
	static LAST: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
	/// The run name the next runMotion takes in place of a new one (`name_next`).
	static NEXT_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}
/// The name the next run_motion_v on this thread is given, in place of the `agent-<stamp>-<hex>` it makes: a kernel that
/// answers an ask in two steps (its writer run by the host between them) gives the second step the first step's name,
/// so the writer's run, its files and the answer name one run.
pub fn name_next(name: Option<String>) {
	NEXT_NAME.with(|x| *x.borrow_mut() = name);
}
fn cast_id(figure: &JsVal, index: usize) -> String {
	let id = if figure.get("id").is_nullish() { ns(index as f64) } else { js_string(figure.get("id")) };
	format!("lowvis-{}", id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect::<String>())
}

/// beforeOf(entry, studio): the motion before this request, or null.
pub fn before_of_v(entry: &JsVal, studio: &JsVal) -> JsVal {
	if !truthy(entry) {
		return NULL;
	}
	let mut differs: Vec<String> = Vec::new();
	let mut tell = |id: &JsVal, fields: Vec<&str>| if !fields.is_empty() { differs.push(format!("{}: {}", js_string(id), fields.join(", "))) };
	let sc = studio.get("scene");
	let lower = |v: &JsVal| if v.is_nullish() { String::new() } else { js_string(v).to_lowercase() };
	for c in arr(entry.get("scene").get("characters")) {
		let now = arr(sc.get("characters")).iter().find(|o_| same_key(o_.get("id"), c.get("id")));
		tell(c.get("id"), match now {
			None => vec!["not in it"],
			Some(nw) => [if (or_n(c.get("scale"), 1.0) - or_n(nw.get("scale"), 1.0)).abs() <= 1e-6 { None } else { Some("scale") }, if lower(c.get("tint")) == lower(nw.get("tint")) { None } else { Some("tint") }].into_iter().flatten().collect(),
		});
	}
	for p in arr(entry.get("scene").get("props")) {
		let now = arr(sc.get("props")).iter().find(|o_| same_key(o_.get("id"), p.get("id")));
		if truthy(p.get("line")) {
			continue;
		}
		tell(p.get("id"), match now {
			None => if truthy(p.get("moves")) { vec![] } else { vec!["not in it"] },
			Some(nw) => [if near(p.get("size"), nw.get("size"), NEAR) { None } else { Some("size") }, if (or_n(p.get("turn"), 0.0) - or_n(nw.get("turn"), 0.0)).abs() <= 0.5 { None } else { Some("turn") }, if truthy(p.get("moves")) || near(p.get("at"), nw.get("at"), NEAR) { None } else { Some("place") }].into_iter().flatten().collect(),
		});
	}
	let mut ob = Ob::new().with("scene", entry.get("scene").clone()).with("spec", entry.get("spec").clone()).with("differs", strs(&differs)).spread(&held_of_v(entry, studio));
	if truthy(entry.get("left")) && plain(entry.get("left")) {
		ob.set("left", entry.get("left").clone());
	}
	ob.done()
}
/// `beforeOf(entry, studio)`.
pub fn before_of(entry: &JsVal, studio: &JsVal) -> Res<JsVal> {
	Ok(before_of_v(entry, studio))
}

fn stamp() -> String {
	let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
	let (days, rem_) = (secs.div_euclid(86400), secs.rem_euclid(86400));
	// civil date from days (UTC)
	let z = days + 719468;
	let era = z.div_euclid(146097);
	let doe = z - era * 146097;
	let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
	let y = yoe + era * 400;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = doy - (153 * mp + 2) / 5 + 1;
	let m = if mp < 10 { mp + 3 } else { mp - 9 };
	let y = if m <= 2 { y + 1 } else { y };
	format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem_ / 3600, (rem_ / 60) % 60, rem_ % 60)
}
fn hex4() -> String {
	let n_ = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
	format!("{:04x}", (n_ ^ (n_ >> 16)) & 0xffff)
}

/// What a run's caller learns while it runs: the scene's ids, each compile the writer made, and the refused action.
#[derive(Default)]
pub struct RunCtx {
	/// onScene(ids): the ids studioScene gave.
	pub ids: JsVal,
	/// The last editor action the Studio refused: (action, error).
	pub refusal: Option<(String, JsErr)>,
}

/// runMotion({ words, note, memoryKey, hub, invoke, env, writer: null, deps }): one motion request, from the Studio's
/// scene to installed takes. The writer (the model session the host runs) reports its compiles in its answer's
/// `compiled` ([{ n, scene, spec, clip, told, placed? }], the harness's onCompiled calls) and its final clip as the clip itself.
pub fn run_motion_v(words: &JsVal, note: &JsVal, memory_key: Option<&str>, hub: &mut dyn Hub, writer: &mut dyn Writer, env: &JsVal, ctx: &mut RunCtx, on_compiled: &mut dyn FnMut(&JsVal)) -> Result<JsVal, JsErr> {
	let name = NEXT_NAME.with(|x| x.borrow_mut().take()).unwrap_or_else(|| format!("agent-{}-{}", stamp(), hex4()));
	let key = memory_key.map(String::from).unwrap_or_else(|| name.clone());
	let off = motion_off_of(env)?;
	let has_off = |k: &str| off.iter().any(|x| x == k);
	let (turn, tops, body, kinds) = (!has_off("turn"), !has_off("tops"), !has_off("body"), !has_off("kinds"));
	let look = local::x_look_body(local::x_figure_of(env).as_deref());
	let read = hub.describe(&if tops { o(vec![("parts", b(true))]) } else { o(vec![]) })?;
	let want = a(vec![words.clone(), note.clone()]);
	let studio = studio_scene(&read, &o(vec![("turn", b(turn)), ("tops", b(tops)), ("body", b(body)), ("kinds", b(kinds)), ("want", want)])).map_err(JsErr::from)?;
	let ids = studio.get("ids").clone();
	let sc = studio.get("scene").clone();
	let left = not_given_of(ids.get("left")).map_err(JsErr::from)?;
	if let Some(clash) = local::x_look_clash(&read, env) {
		return Err(JsErr::coded("studio", clash));
	}
	let shapes_of = |st: &JsVal| {
		let mut ob = Ob::new();
		let unmeasured = arr(st.get("ids").get("unmeasured")).to_vec();
		for prop in arr(st.get("scene").get("props")) {
			if unmeasured.iter().any(|u| same_key(u, prop.get("id"))) {
				continue;
			}
			let pid = js_string(prop.get("id"));
			let shape = st.get("ids").get("shapes").get(&pid);
			ob.set(&pid, if matches!(shape, JsVal::Undef) || shape.is_nullish() { NULL } else { shape.clone() });
		}
		ob.done()
	};
	let boxed = |placed: &JsVal| { let mut ob = Ob::new(); for (prop, v) in entries(placed) { if !truthy(ids.get("props").get(&prop).get("point")) { ob.set(&prop, v); } } ob.done() };
	let mut has = Ob::new();
	for c in arr(sc.get("characters")) {
		if !matches!(c.get("scale"), JsVal::Undef) || !matches!(c.get("tint"), JsVal::Undef) {
			has.set(&js_string(c.get("id")), o(vec![("scale", c.get("scale").clone()), ("tint", c.get("tint").clone())]));
		}
	}
	ctx.ids = ids.get("characters").clone();
	let open = read.get("document").get("activeSceneId").clone();
	let open_s = if open.is_nullish() { "null".to_string() } else { js_string(&open) };
	let takes = kept_takes_v(&read);
	let playing = match memory_key {
		None => NULL,
		Some(mk) => {
			let prefer = LAST.with(|l| l.borrow().get(&format!("{open_s} {mk}")).cloned());
			kept_motion_v(takes.get("kept"), ids.get("characters"), &prefer.map(s).unwrap_or(NULL))
		}
	};
	let on_bone = attached_before_v(&takes);
	let r_ = |v: f64, by: f64| round(v * by) / by;
	let told = if truthy(sc.get("attached")) {
		let att: Vec<JsVal> = arr(sc.get("attached"))
			.iter()
			.map(|at| {
				let p = ids.get("props").get(&js_string(at.get("id")));
				if !truthy(p) || !place_set_later_v(&on_bone, p.get("id"), p) {
					return at.clone();
				}
				let turned = if truthy(p.get("quat")) { let q = fl(p.get("quat")); format!(", turned [{}] degrees", euler_of([q[0], q[1], q[2], q[3]]).iter().map(|v| ns(r_(*v, 10.0))).collect::<Vec<_>>().join(", ")) } else { String::new() };
				Ob::new().spread(at).with("place", s(format!("at [{}] m{turned} in that bone's frame (set by hand)", [p.get("x"), p.get("y"), p.get("z")].iter().map(|v| ns(r_(to_number(v), 1000.0))).collect::<Vec<_>>().join(", ")))).done()
			})
			.collect();
		Ob::new().spread(&sc).with("attached", a(att)).done()
	} else {
		sc.clone()
	};
	let before = before_of_v(&playing, &studio);
	let request = request_of_v(&o(vec![("words", words.clone()), ("wordsOf", s("turn")), ("note", note.clone())]), 0.0, &told, &before, body, kinds);
	let shapes_before = local::x_scene_shapes(if truthy(&before) { before.get("scene") } else { &U });
	let mut held = Ob::new();
	for (id, v) in entries(&shapes_before) {
		if truthy(ids.get("props").get(&id).get("attach")) {
			held.set(&id, v);
		}
	}
	let listed: Vec<JsVal> = entries(ids.get("characters")).into_iter().map(|(_, v)| v).collect();
	let bare: Vec<JsVal> = arr(takes.get("bare")).iter().filter(|x| listed.iter().any(|l| same_key(l, x))).cloned().collect();
	let from = if truthy(&playing) { o(vec![("kept", o(vec![("name", playing.get("name").clone()), ("characters", playing.get("cast").clone())]))]) } else if !bare.is_empty() { o(vec![("keptNone", a(bare))]) } else { o(vec![]) };
	let asked = motion_writer(env).map_err(JsErr::from)?;
	let mut wargs = Ob::new().with("name", s(name.clone())).with("request", s(request)).spread(&asked).with("variant", s(MOTION_VARIANT)).with("off", strs(&off)).with("images", a(vec![])).with("shapes", if tops { Ob::new().spread(&held.done()).spread(&shapes_of(&studio)).done() } else { o(vec![]) });
	if !has.0.is_empty() {
		wargs.set("bodies", has.done());
	}
	if truthy(&before) {
		wargs.set("kept", o(vec![("scene", before.get("held").clone()), ("spec", before.get("spec").clone())]));
	}
	wargs.set("studio", told.clone());
	let record = writer.run(&wargs.done()).map_err(JsErr::from)?;
	for compiled in arr(record.get("compiled")) {
		on_compiled(compiled);
	}
	let report = if arr(record.get("fields").get("given")).iter().any(|g| g.str() == Some("missing")) && truthy(record.get("report")) && !local::x_has_missing_line(record.get("report")) { s(format!("{}\nMissing: {}", js_string(record.get("report")), js_string(record.get("missing")))) } else { record.get("report").clone() };
	let mut base = Ob::new().with("name", s(name.clone())).with("report", report).with("missing", record.get("missing").clone());
	if truthy(record.get("fields")) {
		base.set("fields", Ob::new().spread(record.get("fields")).with("install", or(record.get("install"), &NULL).clone()).done());
	}
	if truthy(record.get("counts")) {
		base.set("counts", record.get("counts").clone());
	}
	base.set("tookSeconds", n(round(to_number(record.get("wallMs")) / 1000.0)));
	base.set("compiles", record.get("compiles").clone());
	let shots = arr(record.get("calls").get("shots"));
	if let Some(rows) = shots.iter().rev().find(|sh| sh.get("status").str() == Some("ok")).map(|sh| sh.get("rows").clone()).filter(|r| truthy(r)) {
		base.set("rowsLeft", n(or_n(rows.get("told"), 0.0) + or_n(rows.get("unlisted"), 0.0)));
	}
	let base = base.spread(&from).spread(&left).done();
	let none = o(vec![("characterIds", a(vec![])), ("objectIds", a(vec![])), ("switched", a(vec![]))]);
	let fin_ = record.get("final");
	if !truthy(fin_) {
		if truthy(record.get("infraError")) {
			return Err(JsErr::coded("upstream", format!("The model or the proxy failed: {}", js_string(record.get("infraError").get("message")))));
		}
		if truthy(record.get("report")) {
			return Ok(Ob::new().spread(&base).with("frames", n(0.0)).with("clipSeconds", n(0.0)).spread(&none).with("installed", b(false)).with("notInstalled", s("The motion writer compiled no motion.")).done());
		}
		return Err(JsErr::coded("upstream", format!("The motion writer ended without a scene or a report ({}).", js_string(record.get("endedBy")))));
	}
	let clip = fin_.get("clip").clone();
	let frames = clip.get("frameCount").clone();
	let clip_seconds = round(to_number(&frames) / or_n(clip.get("fps"), 24.0) * 10.0) / 10.0;
	let length = o(vec![("frames", frames.clone()), ("clipSeconds", n(clip_seconds))]);
	let last_ok = shots.iter().rev().find(|sh| sh.get("status").str() == Some("ok")).map(|sh| sh.get("n").clone()).filter(|x| !x.is_nullish());
	let what = format!("its last compiled motion (compile {}, {} frames)", last_ok.map(|x| js_string(&x)).unwrap_or_else(|| "?".into()), js_string(if fin_.get("frames").is_nullish() { &frames } else { fin_.get("frames") }));
	let kept_out = |text: String, offer: bool| { let mut ob = Ob::new().spread(&base).spread(&length).spread(&none).with("installed", b(false)).with("notInstalled", s(text)); if offer { ob.set("install", JsVal::Fn("install".into(), None)); } ob.done() };
	// notInstalled(record, before, stopped, what)
	if record.get("finished").bool() == Some(false) || truthy(record.get("infraError")) {
		let how = if truthy(record.get("infraError")) { format!("failed ({})", js_string(record.get("infraError").get("message"))) } else { format!("ended at {}", js_string(record.get("endedBy"))) };
		return Ok(kept_out(format!("The motion writer {how} before its report, so {what} is not installed."), true));
	}
	if record.get("install").bool() == Some(false) {
		let via = if arr(record.get("fields").get("fromText")).iter().any(|x| x.str() == Some("install")) { "Install: no" } else { "install: false" };
		return Ok(kept_out(format!("The motion writer's report says not to install {what} ({via})."), true));
	}
	if truthy(&before) && same_json(fin_.get("scene"), before.get("scene")) && same_json(fin_.get("spec"), before.get("spec")) {
		return Ok(kept_out("The motion writer ended with the scene and spec the Studio plays already: nothing new was installed.".into(), false));
	}
	// install(true)
	let mut given = Ob::new();
	for (id, p) in entries(ids.get("props")) {
		given.set(&js_string(p.get("id")), s(id));
	}
	let mut source = Ob::new().with("name", s(name.clone())).with("scene", fin_.get("scene").clone()).with("spec", fin_.get("spec").clone()).with("given", given.done());
	let lo = left_of_v(&record);
	if truthy(&lo) {
		source.set("left", lo);
	}
	let existing = Ob::new().spread(&ids).with("attachedBefore", on_bone.clone()).done();
	let label = if note.is_nullish() { words.clone() } else { note.clone() };
	let opts = o(vec![("label", label), ("existing", existing), ("turn", b(turn)), ("body", n(look)), ("source", source.done())]);
	let mut refused: Option<JsErr> = None;
	let done;
	{
		let mut run = |action: &str, args: JsVal| -> Option<JsVal> {
			match hub.invoke(action, &args) {
				Ok(r) => Some(r),
				Err(e) => {
					ctx.refusal = Some((action.to_string(), e.clone()));
					refused = Some(e);
					None
				}
			}
		};
		done = install_clip_v(&clip, &mut run, &opts);
	}
	if !truthy(done.get("ok")) {
		let r = refused.clone();
		let msg = format!("The motion was made ({name}) but the Studio refused to install it: {}{}", r.as_ref().and_then(|e| e.code.clone()).map(|c| format!("{c}: ")).unwrap_or_default(), r.map(|e| e.message).unwrap_or_else(|| "unknown reason".into()));
		let msg = if msg.ends_with('.') { msg } else { format!("{msg}.") };
		return Err(JsErr::coded("studio", format!("{msg} {KEPT}")));
	}
	let any_made = arr(read.get("objects")).iter().any(|r| truthy(r.get("made").get("motion")));
	let now = if !arr(done.get("objectIds")).is_empty() || any_made { hub.describe(&o(vec![])).ok() } else { None };
	let leftovers = match &now {
		Some(nw) => {
			let mut run = |action: &str, args: JsVal| -> Option<JsVal> {
				match hub.invoke(action, &args) {
					Ok(r) => Some(r),
					Err(e) => {
						ctx.refusal = Some((action.to_string(), e.clone()));
						None
					}
				}
			};
			old_stand_ins_v(nw, &mut run, &s(name.clone()), &done, &format!("null {open_s}"))
		}
		None => NULL,
	};
	let mut result = Ob::new().spread(&done).with("plan", NULL).with("after", NULL).with("undo", a(vec![]));
	if truthy(&leftovers) {
		result.set("leftovers", leftovers);
	}
	let result = result.done();
	// answered(result)
	let cchars = arr(clip.get("characters"));
	let studio_id = |figure: &JsVal, index: usize| -> JsVal {
		let v = ids.get("characters").get(&js_string(figure.get("id")));
		if !v.is_nullish() {
			return v.clone();
		}
		let c = cast_id(figure, index);
		arr(result.get("characterIds")).iter().find(|x| x.str() == Some(c.as_str())).cloned().unwrap_or(U)
	};
	let animated: Vec<JsVal> = cchars.iter().enumerate().map(|(i, f)| studio_id(f, i)).filter(truthy).collect();
	if let Some(mk) = memory_key {
		LAST.with(|l| l.borrow_mut().insert(format!("{open_s} {mk}"), name.clone()));
	}
	remember_boxes_v(&key, fin_.get("scene"), &boxed(or(result.get("placed"), &o(vec![]))), floor_cells_v(&clip), Some((&clip, fin_.get("spec"))));
	let placed: Vec<JsVal> = arr(clip.get("props")).iter().map(|p| ids.get("props").get(&js_string(p.get("id"))).get("id").clone()).filter(truthy).collect();
	let switched = if result.get("switched").is_nullish() { a(vec![]) } else { result.get("switched").clone() };
	let attached_list = arr(result.get("attached")).to_vec();
	let moving = arr(result.get("moving")).to_vec();
	let carried: Vec<JsVal> = arr(clip.get("props"))
		.iter()
		.map(|p| ids.get("props").get(&js_string(p.get("id"))).clone())
		.filter(|e| truthy(e.get("point")) && (moving.iter().any(|m| same_key(m, e.get("id"))) || attached_list.iter().any(|x| same_key(x.get("id"), e.get("id")))))
		.map(|e| o(vec![("id", e.get("id").clone()), ("kind", e.get("kind").clone())]))
		.collect();
	let mut by_id: Vec<(JsVal, JsVal)> = Vec::new();
	for e in &attached_list {
		match by_id.iter_mut().find(|(k, _)| same_key(k, e.get("id"))) {
			Some(x) => x.1 = e.clone(),
			None => by_id.push((e.get("id").clone(), e.clone())),
		}
	}
	let attached: Vec<JsVal> = by_id.iter().map(|(_, e)| { let mut ob = Ob::new().with("id", e.get("id").clone()).with("characterId", e.get("characterId").clone()).with("bone", e.get("bone").clone()); if truthy(e.get("kept")) { ob.set("kept", b(true)); } ob.done() }).collect();
	let got: Vec<JsVal> = cchars.iter().enumerate().map(|(k, f)| o(vec![("id", studio_id(f, k)), ("scale", n(local::x_scale_of(or_n(f.get("scale"), 1.0), look))), ("tint", if f.get("tint").is_nullish() { NULL } else { f.get("tint").clone() })])).filter(|g| truthy(g.get("id"))).collect();
	remember_bodies_v(&key, &got);
	let report = if !arr(&switched).is_empty() { s(format!("{}Changed to the rig figure (model x-bot-tpose): {}.", if truthy(base.get("report")) { format!("{}\n\n", js_string(base.get("report"))) } else { String::new() }, arr(&switched).iter().map(js_string).collect::<Vec<_>>().join(", "))) } else { base.get("report").clone() };
	let mut ob = Ob::new().spread(&base);
	if truthy(left.get("notGiven")) {
		ob.set("notGiven", s(format!("{}{}", js_string(left.get("notGiven")), made_beside_of(ids.get("left"), result.get("placed")))));
	}
	ob = ob.with("report", report).with("frames", frames.clone()).with("clipSeconds", n(clip_seconds)).with("characterIds", a(animated)).with("objectIds", a([arr(result.get("objectIds")).to_vec(), placed].concat())).with("switched", switched);
	let travels = travels_of_v(&clip);
	ob.set("used", used_text_v(&boxes_of_v(&key), &travels).map(s).unwrap_or(NULL));
	if truthy(result.get("lines")) {
		let mut l = Ob::new();
		for (id, made) in entries(result.get("lines")) {
			l.set(&id, n(arr(&made).len() as f64));
		}
		ob.set("lines", l.done());
	}
	if !carried.is_empty() {
		ob.set("carried", a(carried));
	}
	if !attached.is_empty() {
		ob.set("attached", a(attached));
	}
	if truthy(result.get("leftovers")) {
		ob.set("earlierStandIns", result.get("leftovers").clone());
	}
	if got.iter().any(|g| g.get("scale").num() != Some(1.0) || truthy(g.get("tint"))) {
		ob.set("bodies", a(got.clone()));
	}
	if !arr(result.get("bodies")).is_empty() {
		ob.set("bodiesSet", result.get("bodies").clone());
	}
	ob.set("installed", b(true));
	ob.set("undo", result.get("undo").clone());
	Ok(ob.done())
}
/// `runMotion({ ... })` (async in the JS; its Studio and writer are Rust traits: run_motion_v).
pub fn run_motion(arg0: &JsVal) -> Res<JsVal> {
	Err(thrown("runMotion runs on a Hub and a Writer: call run_motion_v"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("beforeOf", |call: &mut Call| {
		let entry: JsVal = call.arg(0);
		let studio: JsVal = call.arg(1);
		let result_ = before_of(&entry, &studio);
		call.done(result_)
	})]
}
