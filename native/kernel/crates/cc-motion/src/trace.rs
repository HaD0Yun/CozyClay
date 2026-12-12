//! The trace check: a module's port run on the recorded calls of its JS original (native/kernel/tools/oracle:
//! trace.mjs records them while the oracle builds its corpus, trace-select.mjs keeps the ones that reach the most of
//! each function's branches and replay alone in JS). One test per module (tests/traces.rs):
//!   CC_MOTION_TRACES=<traces dir> cargo test -p cc-motion --test traces -- --exact <module>
//! For every traced function of the module its adapter (src/m/<module>.rs `adapters`) runs on every sample: the
//! sample's inputs in, the function's result and the inputs it changed out, compared with the recording by the
//! oracle's rule (numbers within 1e-5, words and structure exact). A function given to the call answers with its
//! recorded results, in order. A sample that threw in JS must fail in Rust, with the same words when the JS's was an
//! engine refusal ("engine-simple: ..."). The test passes when every sample of every traced function of the module
//! passes; a stub that is still `todo!` counts as not ported (a failure).
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::js::{self, JsVal};
use crate::js::{FromJs, ToJs};
use crate::types::{Res, Thrown};

pub const TOLERANCE: f64 = 1e-5;

thread_local! {
	/// The sample under check: the results of the engine calls its JS call made ("subs"), by function, in order.
	static SUBS: RefCell<Option<Vec<(String, JsVal, bool)>>> = const { RefCell::new(None) };
}

/// The recorded result of the next call of an engine function (`"<module>.<name>"`) that the JS call under check made,
/// for a stub not yet ported: a port calls the other modules' functions as the JS does, and while one is a stub it
/// answers from the recording (in order, per function). None outside a trace check, past the recorded calls, or where
/// the recording was cut. A recorded result is the callee's result only: changes it made to its arguments are not
/// replayed (the samples that need them pass once that callee is ported).
pub fn answer<T: FromJs>(function: &str) -> Option<Res<T>> {
	SUBS.with(|s| {
		let mut s = s.borrow_mut();
		let list = s.as_mut()?;
		let e = list.iter_mut().find(|(f, _, used)| f == function && !*used)?;
		e.2 = true;
		Some(Ok(T::from_js(&e.1)))
	})
}

/// A function the call was given: JS arguments in, a JS value out.
pub type Callback<'a> = dyn FnMut(&[JsVal]) -> JsVal + 'a;
/// Runs a module's function on one sample.
pub type Adapter = fn(&mut Call);

/// One recorded call, as an adapter sees it.
pub struct Call {
	/// The arguments, decoded (refs copied); after the call, as the port left them (`put`).
	pub args: Vec<JsVal>,
	/// The module state the call read (hand-hold.js RUN, line-memo.js kept), when the module has one.
	pub state: JsVal,
	calls: Vec<Vec<JsVal>>,
	inputs: JsVal,
	out: Option<Result<JsVal, Thrown>>,
}

impl Call {
	/// Argument i as a Rust value.
	pub fn arg<T: FromJs>(&self, i: usize) -> T {
		T::from_js(self.args.get(i).unwrap_or(&JsVal::Undef))
	}
	/// Writes argument i back as the port left it (an argument the JS changes in place).
	pub fn put<T: ToJs>(&mut self, i: usize, v: &T) {
		if i < self.args.len() {
			merge(&mut self.args[i], v.to_js());
		}
	}
	/// Argument i, a function the call was given: it answers its recorded calls in order (Undef past the last).
	pub fn callback(&self, i: usize) -> Box<Callback<'static>> {
		let slot = match self.args.get(i) {
			Some(JsVal::Fn(_, Some(s))) => *s,
			_ => usize::MAX,
		};
		self.recorded(slot)
	}
	/// The function of a slot (a function field of an argument: its {"$":"fn","slot":k}).
	pub fn recorded(&self, slot: usize) -> Box<Callback<'static>> {
		let list = self.calls.get(slot).cloned().unwrap_or_default();
		let inputs = self.inputs.clone();
		let at = Rc::new(RefCell::new(0usize));
		Box::new(move |_args: &[JsVal]| {
			let mut i = at.borrow_mut();
			let out = list.get(*i).map(|c| c.get("out").clone()).unwrap_or(JsVal::Undef);
			*i += 1;
			let _ = &inputs;
			out
		})
	}
	/// The function's result.
	pub fn done<T: ToJs>(&mut self, r: Res<T>) {
		self.out = Some(r.map(|x| x.to_js()));
	}
}

/// Writes a port's value over the decoded argument: fields the port's type does not hold stay as they were.
fn merge(into: &mut JsVal, from: JsVal) {
	match (into, from) {
		(JsVal::Obj(a), JsVal::Obj(b)) => {
			for (k, v) in b.to_vec() {
				match a.iter_mut().find(|(x, _)| *x == k) {
					Some((_, slot)) => merge(slot, v),
					None => a.push((k, v)),
				}
			}
		}
		(slot, v) => *slot = v,
	}
}

/// What one module's check found.
#[derive(Debug, Default)]
pub struct Report {
	pub functions: usize,
	pub samples: usize,
	pub passed: usize,
	pub not_ported: Vec<String>,
	pub no_adapter: Vec<String>,
	pub failures: Vec<String>,
}

/// Checks a module's adapters against its traces. JS function names of the module with a trace and no adapter count
/// as not ported.
pub fn check_module(root: &Path, module: &str, adapters: Vec<(&'static str, Adapter)>) -> Result<Report, String> {
	if !root.is_dir() {
		return Err(format!("no trace directory at {}", root.display()));
	}
	let dir = root.join(module);
	let mut report = Report::default();
	let mut names: Vec<String> = match std::fs::read_dir(&dir) {
		Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json")).collect(),
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
		Err(e) => return Err(format!("{}: {e}", dir.display())),
	};
	names.sort();
	for file in names {
		let name = file.trim_end_matches(".json").to_string();
		let text = std::fs::read_to_string(dir.join(&file)).map_err(|e| format!("{}: {e}", dir.join(&file).display()))?;
		let trace = cc_doc::json::parse(&text).map_err(|e| format!("{file}: {}", e.message))?;
		let samples = trace.get("samples").and_then(|s| s.as_arr()).unwrap_or(&[]);
		report.functions += 1;
		let Some((_, adapter)) = adapters.iter().find(|(n, _)| *n == name) else {
			report.no_adapter.push(name.clone());
			report.samples += samples.len();
			continue;
		};
		for (n, s) in samples.iter().enumerate() {
			report.samples += 1;
			match check_sample(*adapter, s) {
				Ok(()) => report.passed += 1,
				Err(e) if e.starts_with("not ported") => {
					if !report.not_ported.contains(&name) {
						report.not_ported.push(name.clone());
					}
				}
				Err(e) => {
					if report.failures.len() < 40 {
						report.failures.push(format!("{module}.{name} sample {n}: {e}"));
					}
				}
			}
		}
	}
	Ok(report)
}

fn check_sample(adapter: Adapter, s: &cc_doc::json::Value) -> Result<(), String> {
	let inputs = s.get("in").map(|v| js::from_json(v, &|_, _, _| Vec::new())).unwrap_or(JsVal::Undef);
	let calls = s.get("calls").and_then(|c| c.as_arr()).unwrap_or(&[]).iter().map(|list| list.as_arr().unwrap_or(&[]).iter().map(|c| js::from_json_in(c, &inputs)).collect()).collect();
	let args = inputs.get("args").arr().map(|a| a.to_vec()).unwrap_or_default();
	let mut call = Call { args, state: inputs.get("state").clone(), calls, inputs: inputs.clone(), out: None };
	let subs = s.get("subs").and_then(|x| x.as_arr()).map(|list| list.iter().map(|e| (e.get("fn").and_then(|f| f.as_str()).unwrap_or("").to_string(), e.get("out").map(|o| js::from_json_in(o, &inputs)).unwrap_or(JsVal::Undef), false)).collect());
	SUBS.with(|x| *x.borrow_mut() = subs);
	let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapter(&mut call)));
	SUBS.with(|x| *x.borrow_mut() = None);
	if let Err(p) = ran {
		let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
		return Err(if msg.starts_with("not yet implemented") { format!("not ported ({msg})") } else { format!("panicked: {msg}") });
	}
	let got = call.out.take().ok_or("the adapter gave no result")?;
	if let Some(threw) = s.get("threw") {
		let message = threw.get("message").and_then(|m| m.as_str()).unwrap_or("");
		let refusal = threw.get("name").and_then(|m| m.as_str()) == Some("Error") && message.starts_with("engine-simple:");
		return match got {
			Ok(v) => Err(format!("JS threw ({message}), the port gave {}", js::short(&v))),
			Err(Thrown::Refusal(m)) if refusal && m != message => Err(format!("refusal text differs: JS {message:?}, port {m:?}")),
			Err(Thrown::Other(m)) if refusal => Err(format!("JS refused ({message}), the port failed otherwise: {m}")),
			Err(_) => Ok(()),
		};
	}
	let out = match got {
		Ok(v) => v,
		Err(e) => return Err(format!("the port threw {e:?}")),
	};
	let full = JsVal::object(vec![("args".into(), JsVal::array(call.args.clone())), ("out".into(), out.clone())]);
	let writes = s.get("writes").and_then(|x| x.as_arr()).unwrap_or(&[]);
	let after = recorded_after(&inputs, s, writes);
	js::same(after.get("out"), &out, TOLERANCE).map_err(|(p, w)| format!("result{p}: {w}"))?;
	for write in writes {
		let path = write.get("path").and_then(|p| p.as_str()).ok_or("write without path")?;
		let want = after.at(path).unwrap_or(&JsVal::Undef);
		let got = full.at(path).unwrap_or(&JsVal::Undef);
		js::same(want, got, TOLERANCE).map_err(|(p, d)| format!("{path}{p}: {d}"))?;
	}
	Ok(())
}

// Recordings use paths into the whole graph *after* the call. A write can refer to a sibling, a later
// write or a part of itself. Resolve them together, keeping refs intact until every write is in place.
fn recorded_after(inputs: &JsVal, s: &cc_doc::json::Value, writes: &[cc_doc::json::Value]) -> JsVal {
	let read = |v| js::read(v, &|_, _, _| Vec::new());
	// Old refs need their original target even if that name moves elsewhere during the call.
	let mut raw = inputs.clone();
	set_path(&mut raw, "/out", s.get("out").map(read).unwrap_or_default());
	let mut aliases = Vec::new();
	for w in writes {
		let Some(path) = w.get("path").and_then(|p| p.as_str()) else { continue };
		let value = w.get("value").map(read).unwrap_or_default();
		// The trace writer walks the encoded object. Below a repeated reference it reports "deleted"
		// even when the original object still owns the field. Compare both names against the first one.
		if let Some(prefix) = path.strip_suffix("/reach/set") {
			if let (Some((list, index)), Some(frames)) = (prefix.rsplit_once('/'), value.get("frames").arr()) {
				if let Ok(start) = index.parse::<usize>() {
					for i in 1..frames.len() {
						aliases.push((format!("{list}/{}", start + i), format!("{path}/frames/{i}")));
					}
				}
			}
		}
		if let Some(prefix) = path.strip_suffix("/palm") {
			if let Some((c, i)) = prefix.rsplit_once("/U/hands/") {
				if value.get("slot") != &JsVal::Undef {
					aliases.push((format!("{c}/palms/{i}"), format!("{path}/slot")));
				}
			}
		}
		set_path(&mut raw, path, value);
	}
	for (path, target) in aliases {
		if raw.at(&path).is_some() {
			set_path(&mut raw, &path, JsVal::object(vec![("$ref".into(), JsVal::Str(target))]));
		}
	}
	let mut after = raw.clone();
	js::resolve(&mut after, &raw, None, 0);
	after
}

/// Puts a value at a path ("/args/0/x"), making objects on the way.
fn set_path(root: &mut JsVal, path: &str, value: JsVal) {
	let keys: Vec<&str> = path.split('/').skip(1).collect();
	let mut v = root;
	for (n, k) in keys.iter().enumerate() {
		let last = n + 1 == keys.len();
		v = match v {
			JsVal::Arr(items) => {
				let Ok(i) = k.parse::<usize>() else { return };
				while items.len() <= i {
					items.push(JsVal::Undef);
				}
				&mut items[i]
			}
			JsVal::Obj(fields) => {
				if fields.len() == 1 && fields[0].0 == "$ref" {
					return;
				}
				if !fields.iter().any(|(f, _)| f == k) {
					fields.push((k.to_string(), JsVal::object(Vec::new())));
				}
				&mut fields.iter_mut().find(|(f, _)| f == k).unwrap().1
			}
			_ => return,
		};
		if last {
			*v = value;
			return;
		}
	}
}

#[test]
fn a_write_checks_the_value_behind_a_repeated_name() {
	let sample = cc_doc::json::parse(r#"{
		"in":{"args":[[2,3], [0,0]]},
		"writes":[{"path":"/args/1","value":{"$":"ref","to":"/args/0"}},{"path":"/args/1/0","deleted":true}]
	}"#).unwrap();
	assert!(check_sample(|call| {
		call.args[1] = call.args[0].clone();
		call.done(Ok(JsVal::Undef));
	}, &sample).is_ok());
	assert!(check_sample(|call| call.done(Ok(JsVal::Undef)), &sample).is_err());
}
