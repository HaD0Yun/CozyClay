//! Entry slot `view.commit` (page/entry.rs). Owner: lane bind-panels (PORT-BIND.md).
//!
//! A panel's change after load (timeline, storyboard, settings, inspector, an action of the agent the page ran, the
//! page's own undo and redo) reaches the viewport session as kernel transactions on the session's document, the way
//! the page's scene kernel bridge takes a settled store edit in owner mode (src/kernel/scene-kernel.js `syncNow`):
//!
//! ```text
//!   page's stores settled (src/kernel/bind/panels.js: kind commit | undo | redo, the page's document)
//!     -> ops = kernel_doc::scene_ops(page scene, session scene)            by record and field (kernel-doc.js sceneOps)
//!     -> undo / redo: the session's history takes the same step when it gives the page's scene (`followStep`)
//!     -> else one transaction of the session's store: the ops read and applied (the kernel's patch check),
//!          the carried fields, and what still differs from the page's scene taken from it
//!          refused by the check (INVALID_ARGUMENT): the page's scene as one transaction (`adopt`)
//!     -> delta since the revision before -> kernel_doc::apply_delta onto the session's document
//!        (the active scene read once, before the changes, as ported)
//!     -> the session settles (the shot rigs follow) and answers its state
//! ```
//!
//! What the bridge's ops do not carry and the page's stores hold all the same is carried in the same transaction
//! (the bridge leaves these to the page, `MIRRORED` and `page.carry`): scene fields other than objects, stage and shot
//! document; shot document fields other than shots and the timeline length (the waypoints the Studio mirrors); the
//! stage's kernel block; and any field the patch writes in its own form (a record's null it does not keep) is set as
//! the page holds it, in the same transaction. So the session's document is the page's after every commit (PORT-FULL.md line 6), which the
//! viewport draws.
//!
//! Params: `{ view, doc: { activeSceneId, scene }, kind?: "commit" | "undo" | "redo" }`. Answers `{ state, how, ops,
//! revision, reason? }`: `how` is `none` (nothing differed), `patch`, `undo` / `redo` (the session's own step),
//! `adopted` (the check refused the ops; `reason` its words) or `scene` (another scene is open: taken whole, history
//! starts again).
use crate::oracle;
use crate::page::kernel_doc;
use crate::page::session::Studio;
use cc_doc::error::{ErrorCode, KernelError, KernelResult};
use cc_doc::json::Value;
use cc_doc::model::Document;
use cc_doc::ops::{self, Op};
use cc_doc::store::Store;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The session's own store (its revisions and undo history), per viewport session name.
struct Log {
	store: Store,
}

thread_local! {
	static LOGS: RefCell<BTreeMap<String, Log>> = RefCell::new(BTreeMap::new());
}

/// Scene fields the ops reach (CONTRACT.md 7.1); the others are carried.
const SCENE_OPS: [&str; 3] = ["objects", "stage", "shotDocument"];
/// Shot document fields the ops reach.
const SHOT_DOCUMENT_OPS: [&str; 2] = ["shots", "frameCount"];

/// The session's `{ activeSceneId, scene }` as a project document with that one scene (the store's form).
fn wrap(doc: &Value) -> Value {
	let scene = doc.get("scene").cloned().unwrap_or(Value::Null);
	let active = doc.get("activeSceneId").cloned().unwrap_or_else(|| scene.get("id").cloned().unwrap_or(Value::Null));
	Value::obj(vec![
		("app", Value::str("cozyclay")),
		("kind", Value::str("project")),
		("version", Value::num(5.0)),
		("scenes", Value::obj(vec![("version", Value::num(5.0)), ("activeSceneId", active), ("scenes", Value::Arr(vec![scene]))])),
	])
}

/// The session's form of a project document: its active scene (`kernel_doc::active_scene`).
fn unwrap(root: &Value, active: &Value) -> Value {
	let scene = kernel_doc::active_scene(root).cloned().unwrap_or(Value::Null);
	Value::obj(vec![("activeSceneId", active.clone()), ("scene", scene)])
}

fn scene_of(doc: &Value) -> Option<&Value> {
	doc.get("scene").filter(|s| !s.is_null())
}

/// Both absent, or both present with the same JSON text.
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
	a.map(Value::to_json) == b.map(Value::to_json)
}

/// The same scene by value (key order not compared, numbers exactly).
fn alike(a: Option<&Value>, b: &Value) -> bool {
	a.is_some_and(|a| oracle::diff(a, b, "", 0.0).is_none())
}

/// Fields of `page` the ops do not carry and `kernel` holds otherwise: `(path, value or None for gone)`.
fn carried(page: &Value, kernel: &Value) -> Vec<(Vec<String>, Option<Value>)> {
	let mut out = Vec::new();
	let keys = |v: &Value| v.as_obj().map(|o| o.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()).unwrap_or_default();
	let mut scene_keys = keys(page);
	for k in keys(kernel) {
		if !scene_keys.contains(&k) {
			scene_keys.push(k);
		}
	}
	for k in scene_keys.iter().filter(|k| !SCENE_OPS.contains(&k.as_str())) {
		if !same(page.get(k), kernel.get(k)) {
			out.push((vec![k.clone()], page.get(k).cloned()));
		}
	}
	// the stage's kernel block (the bridge's `page.carry`); a stage the page has no longer is the stage op's
	let (ps, ks) = (page.get("stage"), kernel.get("stage"));
	if ps.and_then(Value::as_obj).is_some() && !same(ps.and_then(|s| s.get("kernel")), ks.and_then(|s| s.get("kernel"))) {
		out.push((vec!["stage".into(), "kernel".into()], ps.and_then(|s| s.get("kernel")).cloned()));
	}
	// shot document fields the Studio mirrors (waypoints, version): only where both hold a shot document
	let (pd, kd) = (page.get("shotDocument").filter(|d| d.as_obj().is_some()), kernel.get("shotDocument").filter(|d| d.as_obj().is_some()));
	match (pd, kd) {
		(Some(pd), Some(kd)) => {
			let mut sd_keys = keys(pd);
			for k in keys(kd) {
				if !sd_keys.contains(&k) {
					sd_keys.push(k);
				}
			}
			for k in sd_keys.iter().filter(|k| !SHOT_DOCUMENT_OPS.contains(&k.as_str())) {
				if !same(pd.get(k), kd.get(k)) {
					out.push((vec!["shotDocument".into(), k.clone()], pd.get(k).cloned()));
				}
			}
		}
		// a shot document only one side holds (made or dropped by the page): taken whole
		_ if !same(page.get("shotDocument"), kernel.get("shotDocument")) && (pd.is_none() || kd.is_none()) && (pd.is_some() || kd.is_some()) => {
			if pd.is_none() {
				out.push((vec!["shotDocument".into()], page.get("shotDocument").cloned()));
			}
		}
		_ => {}
	}
	out
}

/// Writes the carried fields into the document's active scene.
fn carry_into(doc: &mut Document, fields: &[(Vec<String>, Option<Value>)]) {
	let Some(scene) = doc.scene_mut() else { return };
	for (path, value) in fields {
		let mut at: &mut Value = scene;
		for key in &path[..path.len() - 1] {
			if at.get(key).and_then(Value::as_obj).is_none() {
				at.set(key, Value::obj::<&str>(vec![]));
			}
			at = at.get_mut(key).unwrap();
		}
		let last = &path[path.len() - 1];
		match value {
			Some(v) => at.set(last, v.clone()),
			None => {
				at.remove(last);
			}
		}
	}
}

/// The page's scene in the session's store as it is, one transaction (the bridge's `adopt`).
fn replace_scene(doc: &mut Document, scene: &Value) -> KernelResult<()> {
	let at = doc.scene_mut().ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the document has no scene"))?;
	*at = scene.clone();
	Ok(())
}

/// The ops that turn the session's scene into the page's, and the fields they do not carry.
fn plan(page: &Value, kernel: &Value) -> (Vec<Value>, Vec<(Vec<String>, Option<Value>)>) {
	(kernel_doc::scene_ops(Some(page), Some(kernel), None), carried(page, kernel))
}

/// scene-kernel.js `followStep`: the page's history stepped; the session takes its own step of the same kind when
/// that gives the page's scene (the bridge's `differs`: the mirrored waypoints left out), else goes back.
fn follow_step(store: &mut Store, action: &str, page: &Value) -> bool {
	let stepped = if action == "undo" { store.undo() } else { store.redo() };
	if stepped.is_err() {
		return false;
	}
	let differs = kernel_doc::scene_differences(Some(page), store.doc().scene(), &[]).iter().any(|row| !row.get("path").and_then(Value::as_str).unwrap_or("").starts_with("shotDocument.waypoints"));
	if !differs {
		return true;
	}
	let _ = if action == "undo" { store.redo() } else { store.undo() };
	false
}

fn err_text(e: KernelError) -> String {
	match e.path {
		Some(p) => format!("{} ({p})", e.message),
		None => e.message,
	}
}

/// One commit of the page on session `s` (see the file's head).
pub fn commit(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	let page = params.get("doc").filter(|d| d.as_obj().is_some()).ok_or("view.commit needs \"doc\": { activeSceneId, scene } as the page's stores hold it")?;
	let page_scene = scene_of(page).ok_or("view.commit: the page's document has no scene")?.clone();
	let kind = params.get("kind").and_then(Value::as_str).unwrap_or("commit");
	if !["commit", "undo", "redo"].contains(&kind) {
		return Err(format!("view.commit: kind \"{kind}\" is commit, undo or redo"));
	}
	// Compare the settled document with the start of the gesture. On Escape
	// there may be no patch to apply, so restore the preview's cameras too.
	if let Some(doc) = s.before_preview.take() {
		*s.doc.edit() = doc;
		s.settle();
	}
	let before_doc = s.doc.clone();
	let (how, count, revision, reason) = LOGS.with(|logs| apply(s, &name, page, &page_scene, kind, &mut logs.borrow_mut()))?;
	record_history(&mut s.handles, kind, &before_doc, &s.doc);
	// the page's hierarchy selection (a tree row, the copy a duplicate selects, the group an undo falls back to)
	if let Some(sel) = params.get("selection").and_then(Value::as_arr) {
		let id = sel.first().and_then(Value::as_str).unwrap_or("");
		if id != s.handles.selected {
			if id.is_empty() {
				s.handles.selected.clear();
				s.handles.active_handle = None;
			} else {
				s.handles.select_hierarchy(id, s.doc.edit());
			}
		}
	}
	Ok(answer(s, how, count, revision, reason))
}

type Applied = (&'static str, usize, u64, Option<String>);

/// The commit on the session's document and store (see the file's head).
fn apply(s: &mut Studio, name: &str, page: &Value, page_scene: &Value, kind: &str, logs: &mut BTreeMap<String, Log>) -> Result<Applied, String> {
	let name = name.to_string();
	let page_scene = page_scene.clone();
	{
		let fresh = |doc: &Value| Log { store: Store::new(Document { root: wrap(doc) }) };
		// another scene is open in the page: taken whole, as the bridge opens the kernel again (`reopen`)
		if page.get("activeSceneId") != s.doc.get("activeSceneId") || page_scene.get("id") != scene_of(&s.doc).and_then(|sc| sc.get("id")) {
			*s.doc.edit() = page.clone();
			logs.insert(name.clone(), fresh(&s.doc));
			s.settle();
			return Ok(("scene", 0, 1, None));
		}
		let log = logs.entry(name.clone()).or_insert_with(|| fresh(&s.doc));
		// the session's document changed outside a commit (a gesture's edit, view.doc, view.open): one step of its own
		if log.store.doc().root != wrap(&s.doc) {
			let scene = scene_of(&s.doc).cloned().unwrap_or(Value::Null);
			if log.store.transact("view", |doc| replace_scene(doc, &scene)).is_err() {
				*log = fresh(&s.doc);
			}
		}
		let session_scene = scene_of(&s.doc).cloned().unwrap_or(Value::Null);
		let before = log.store.revision();
		let (mut ops_v, mut carry) = plan(&page_scene, &session_scene);
		let mut differs = !alike(Some(&session_scene), &page_scene);
		if ops_v.is_empty() && carry.is_empty() && !differs {
			return Ok(("none", 0, before, None));
		}
		let mut how = "patch";
		let mut reason = None;
		let mut count = ops_v.len();
		if kind != "commit" && follow_step(&mut log.store, kind, &page_scene) {
			how = if kind == "undo" { "undo" } else { "redo" };
			// what the step leaves different (the mirrored fields) goes in as a patch of its own
			let stepped = log.store.doc().scene().cloned().unwrap_or(Value::Null);
			(ops_v, carry) = plan(&page_scene, &stepped);
			differs = !alike(Some(&stepped), &page_scene);
			count = 0;
		}
		if !ops_v.is_empty() || !carry.is_empty() || differs {
			let listed = Value::Arr(ops_v.clone());
			let patched = log.store.transact("page", |doc| {
				// the ops are read and checked as the kernel's patch reads them: a refusal of either is the check's
				let ops = Op::list_from_value(&listed)?;
				ops::apply(doc, &ops)?;
				carry_into(doc, &carry);
				// what the ops and the carried fields still leave different from the page's scene (a record field the
				// patch writes in its own form, such as a null it does not keep) is the page's, in the same transaction
				if !alike(doc.scene(), &page_scene) {
					replace_scene(doc, &page_scene)?;
				}
				Ok(())
			});
			match patched {
				Ok(()) => count += ops_v.len(),
				// the Studio's stores took the edit and the kernel's patch check refuses it (a timeline made shorter than
				// a pin's frame): the session keeps the page's edit, its whole scene as one step (`adopt`)
				Err(e) if e.code == ErrorCode::InvalidArgument => {
					reason = Some(err_text(e));
					log.store.transact("page", |doc| replace_scene(doc, &page_scene)).map_err(err_text)?;
					how = "adopted";
				}
				Err(e) => return Err(format!("view.commit: {}", err_text(e))),
			}
		}
		let delta = log.store.delta(before).map_err(err_text)?.to_value();
		let next = kernel_doc::apply_delta(&wrap(&s.doc), &delta, Some(before as f64))?;
		*s.doc.edit() = unwrap(&next, s.doc.get("activeSceneId").unwrap_or(&Value::Null));
		s.settle();
		Ok((how, count, log.store.revision(), reason))
	}
}

/// The page's owner histories (document-store.js; `__sceneHistory` counts the objects owner's): a commit that changed
/// an owner's slice is one entry of it; the page's undo or redo moved that owner's entry back or forward.
fn record_history(h: &mut crate::handles::Handles, kind: &str, before: &Value, after: &Value) {
	use crate::handles::edits::{slice, Owner};
	for owner in [Owner::Objects, Owner::Cast, Owner::Stage] {
		let (was, now) = (slice(before, owner), slice(after, owner));
		if was == now {
			continue;
		}
		match kind {
			"commit" => h.push_entry(owner, was),
			_ => {
				let redo = kind == "redo";
				let (past, future) = match owner {
					Owner::Objects => (&mut h.past, &mut h.future),
					Owner::Cast => (&mut h.cast.past, &mut h.cast.future),
					Owner::Stage => (&mut h.stage.past, &mut h.stage.future),
				};
				if redo {
					if !future.is_empty() {
						future.remove(0);
					}
					past.push(was);
					if let Some(i) = h.order_future.iter().position(|o| *o == owner) {
						h.order_future.remove(i);
					}
					h.order_past.push(owner);
				} else {
					past.pop();
					future.insert(0, was);
					if let Some(i) = h.order_past.iter().rposition(|o| *o == owner) {
						h.order_past.remove(i);
					}
					h.order_future.insert(0, owner);
				}
			}
		}
	}
}

fn answer(s: &Studio, how: &str, ops: usize, revision: u64, reason: Option<String>) -> Value {
	let mut fields = vec![("state", oracle::state_value(&s.state())), ("how", Value::str(how)), ("ops", Value::num(ops as f64)), ("revision", Value::num(revision as f64))];
	if let Some(r) = reason {
		fields.push(("reason", Value::str(r)));
	}
	Value::obj(fields)
}

/// Forgets session `name`'s store (the session closed).
pub fn forget(name: &str) {
	LOGS.with(|logs| {
		logs.borrow_mut().remove(name);
	});
}

#[cfg(test)]
mod tests {
	//! The measure of lane bind-panels on the recorded commit corpus (tools/oracle/bind/panels-record.mjs): each project
	//! opened in a session on its recorded start, then every recorded change committed with the page's document after
	//! it; the session's document after each commit against the page's by PORT-FULL.md line 6, and the viewport state
	//! (selection, cameras) the session answers against the page's.
	//!
	//!   CC_PANELS_CORPUS=<dir> CC_PANELS_SETUP=<screen cases dir> cargo test -j 2 --release -p cc-view --lib page::slots::commits -- --nocapture
	use super::*;
	use crate::oracle;

	fn diff(a: &Value, b: &Value, tol: f64) -> Vec<String> {
		oracle::diff(a, b, "", tol).map(|(p, x, y)| vec![format!("{p}: {x} vs {y}")]).unwrap_or_default()
	}
	use std::path::PathBuf;

	fn read(p: &std::path::Path) -> Value {
		cc_doc::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
	}

	#[test]
	fn commits_match_the_page() {
		let Ok(dir) = std::env::var("CC_PANELS_CORPUS") else { return };
		let cases = std::env::var("CC_PANELS_SETUP").ok().map(PathBuf::from);
		let out = std::env::var("CC_PANELS_OUT").ok().map(PathBuf::from);
		let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json") && !n.starts_with("log-")).collect();
		names.sort();
		let (mut steps, mut doc_same, mut sel_same, mut cam_same, mut hist_same, mut base_same) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
		let mut hows: BTreeMap<String, usize> = BTreeMap::new();
		let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
		let mut rows = Vec::new();
		let t0 = std::time::Instant::now();
		let mut commit_ns = 0u128;
		for n in &names {
			let rec = read(&PathBuf::from(&dir).join(n));
			let id = rec.get("id").and_then(Value::as_str).unwrap().to_string();
			let start = rec.path(&["start", "state"]).unwrap().clone();
			let setup = match &cases {
				Some(c) => read(&c.join(format!("{id}.json"))).get("setup").cloned().unwrap(),
				None => Value::Null,
			};
			let loaded = start.get("doc").cloned().unwrap_or(Value::Null);
			let view = format!("panels-{id}");
			crate::page::surface::call("view.open", &Value::obj(vec![("view", Value::str(view.clone())), ("setup", setup), ("state", start)])).unwrap();
			for step in rec.get("steps").and_then(Value::as_arr).unwrap() {
				let change = step.get("change").and_then(Value::as_str).unwrap_or("");
				let kind = match change {
					"undo" => "undo",
					"redo" => "redo",
					_ => "commit",
				};
				let js = step.get("state").unwrap();
				// the base: the session keeps the document it loaded (view.commit refused)
				if diff(&loaded, js.get("doc").unwrap(), 1e-5).is_empty() {
					base_same += 1;
				}
				let t = std::time::Instant::now();
				let params = Value::obj(vec![("view", Value::str(view.clone())), ("doc", js.get("doc").cloned().unwrap()), ("kind", Value::str(kind)), ("selection", js.get("selection").cloned().unwrap_or(Value::Null))]);
				let answer = match std::panic::catch_unwind(|| crate::page::surface::call("view.commit", &params)) {
					Ok(a) => a,
					Err(_) => Err("panic".to_string()),
				};
				commit_ns += t.elapsed().as_nanos();
				steps += 1;
				let answer = match answer {
					Ok(a) => a,
					Err(e) => {
						rows.push(format!("{id} {change}: error {e}"));
						*kinds.entry("error".into()).or_default() += 1;
						continue;
					}
				};
				*hows.entry(answer.get("how").and_then(Value::as_str).unwrap_or("").to_string()).or_default() += 1;
				let st = answer.get("state").unwrap();
				// a generated record (tools/oracle/bind/panels-gen.mjs) carries the document alone: the rest not measured
				if js.get("history").is_none() {
					if diff(st.get("doc").unwrap(), js.get("doc").unwrap(), 1e-5).is_empty() {
						doc_same += 1;
					} else {
						*kinds.entry(format!("doc {change}")).or_default() += 1;
						rows.push(format!("{id} {change} ({}): {}", answer.get("how").and_then(Value::as_str).unwrap_or(""), diff(st.get("doc").unwrap(), js.get("doc").unwrap(), 1e-5).join(" | ")));
					}
					continue;
				}
				if diff(st.get("history").unwrap_or(&Value::Null), js.get("history").unwrap_or(&Value::Null), 1e-5).is_empty() {
					hist_same += 1;
				} else {
					*kinds.entry(format!("history {change}")).or_default() += 1;
				}
				let d = diff(st.get("doc").unwrap(), js.get("doc").unwrap(), 1e-5);
				if d.is_empty() {
					doc_same += 1;
				} else {
					*kinds.entry(format!("doc {change}")).or_default() += 1;
					rows.push(format!("{id} {change} ({}): {}", answer.get("how").and_then(Value::as_str).unwrap_or(""), d.iter().take(3).cloned().collect::<Vec<_>>().join(" | ")));
				}
				if diff(st.get("selection").unwrap(), js.get("selection").unwrap(), 1e-5).is_empty() {
					sel_same += 1;
				} else {
					*kinds.entry(format!("selection {change}")).or_default() += 1;
				}
				let cams = ["editor", "active"].iter().all(|k| diff(st.path(&["cameras", k]).unwrap_or(&Value::Null), js.path(&["cameras", k]).unwrap_or(&Value::Null), 1e-5).is_empty());
				if cams {
					cam_same += 1;
				} else {
					*kinds.entry(format!("cameras {change}")).or_default() += 1;
				}
			}
			crate::page::surface::call("view.close", &Value::obj(vec![("view", Value::str(view))])).unwrap();
		}
		let summary = format!(
			"bind-panels commits: projects {}, steps {steps}; base (the loaded document kept) doc same {base_same}; doc same {doc_same}, history same {hist_same}, selection same {sel_same}, cameras (editor, active) same {cam_same}; how {hows:?}; differences {kinds:?}; commit time {:.3} ms total, run {:.2} s",
			names.len(),
			commit_ns as f64 / 1e6,
			t0.elapsed().as_secs_f64()
		);
		println!("{summary}");
		for r in rows.iter().take(40) {
			println!("  {r}");
		}
		if let Some(o) = out {
			std::fs::write(o, format!("{summary}\n{}\n", rows.join("\n"))).unwrap();
		}
	}
}
