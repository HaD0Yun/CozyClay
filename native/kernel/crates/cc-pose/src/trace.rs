//! The trace check of cc-pose: a module's port run on the recorded calls of its JS original. The pose oracle
//! (native/kernel/tools/oracle/pose: oracle.mjs records them in the Studio page, select.mjs keeps up to 16 per
//! function) writes `<traces>/<module path>/<function>.json`:
//!   { module, function, samples: [{ source, args, ret | thrown, after, subs, cut, subsCut }], bins }
//! Values are encoded by trace-hook.js; `decode` turns them into a `TVal`. One test per module (tests/traces.rs):
//!   CC_POSE_TRACES=<traces dir> cargo test -j 2 -p cc-pose --test traces -- --exact <module>
//! For every traced function of the module its adapter (`src/m/<module>.rs`, `ADAPTERS`) runs on every sample: the
//! arguments in, the result and the arguments as the call left them out, compared with the recording by the oracle's
//! rule (numbers within 1e-5 relative, words and structure exact). A sample that threw in JS must fail in Rust, with
//! the same words unless the JS throw was an engine error (TypeError, RangeError, ReferenceError, SyntaxError). A cut sample (a value over the hook's
//! cap) compares only the parts both sides have. A stub still `todo!` or an adapter answering `NotPorted` counts as
//! not passing. The calls the JS call made to other traced functions are in `subs` (their results, in order):
//! `answer` hands them to a port whose callee is another lane's stub.
use cc_doc::json::{self, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc as Rc;

pub const TOLERANCE: f64 = 1e-5;

/// A three.js scene node as the hook wrote it (its parent is not written; children are).
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
	pub id: i64,
	pub kind: String,
	pub name: String,
	pub bone: bool,
	pub position: [f64; 3],
	pub quaternion: [f64; 4],
	pub scale: [f64; 3],
	pub up: [f64; 3],
	pub world: [f64; 16],
	pub visible: bool,
	pub user_data: TVal,
	/// A mesh's geometry and skeleton (position, skinIndex, skinWeight, index; bindMatrix, bones, inverses), as TVal.
	pub mesh: TVal,
	pub children: Vec<TVal>,
}

/// A JS value of a trace.
#[derive(Clone, Debug, PartialEq)]
pub enum TVal {
	Undef,
	Null,
	Bool(bool),
	Num(f64),
	Str(String),
	Arr(Vec<TVal>),
	/// A plain object, keys in written order.
	Obj(Vec<(String, TVal)>),
	V2([f64; 2]),
	V3([f64; 3]),
	V4([f64; 4]),
	Quat([f64; 4]),
	Euler([f64; 3], String),
	M3([f64; 9]),
	M4([f64; 16]),
	Color([f64; 3]),
	Box3([f64; 3], [f64; 3]),
	Node(Rc<Node>),
	Map(Vec<(TVal, TVal)>),
	Set(Vec<TVal>),
	/// A typed array: its class name and its values.
	Typed(String, Rc<Vec<f64>>),
	Fn(String),
	/// A class instance other than the above: class name and own fields (an Error carries name, message, code).
	Inst(String, Vec<(String, TVal)>),
	/// A three.js material, geometry, texture or the like: its type and the few fields written.
	Three(String, Vec<(String, TVal)>),
	/// A DOM node, event or promise: only its kind.
	Opaque(String),
	/// A part past the hook's cap.
	Cut,
}

impl TVal {
	pub fn get(&self, key: &str) -> &TVal {
		static U: TVal = TVal::Undef;
		match self {
			TVal::Obj(f) | TVal::Inst(_, f) | TVal::Three(_, f) => f.iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or(&U),
			_ => &U,
		}
	}
	pub fn at(&self, i: usize) -> &TVal {
		static U: TVal = TVal::Undef;
		match self {
			TVal::Arr(v) | TVal::Set(v) => v.get(i).unwrap_or(&U),
			_ => &U,
		}
	}
	pub fn num(&self) -> f64 {
		match self {
			TVal::Num(n) => *n,
			_ => f64::NAN,
		}
	}
	pub fn str(&self) -> &str {
		match self {
			TVal::Str(s) => s,
			_ => "",
		}
	}
	pub fn truthy(&self) -> bool {
		match self {
			TVal::Undef | TVal::Null => false,
			TVal::Bool(b) => *b,
			TVal::Num(n) => *n != 0.0 && !n.is_nan(),
			TVal::Str(s) => !s.is_empty(),
			_ => true,
		}
	}
	pub fn is_nullish(&self) -> bool {
		matches!(self, TVal::Undef | TVal::Null)
	}
}

/// The binary table of a traces file: typed arrays (base64 of their bytes) and long strings.
pub struct Bins(pub HashMap<String, Value>);

pub fn b64(text: &str) -> Vec<u8> {
	let val = |c: u8| -> u32 {
		match c {
			b'A'..=b'Z' => (c - b'A') as u32,
			b'a'..=b'z' => (c - b'a' + 26) as u32,
			b'0'..=b'9' => (c - b'0' + 52) as u32,
			b'+' => 62,
			b'/' => 63,
			_ => 0,
		}
	};
	let s: Vec<u8> = text.bytes().filter(|c| *c != b'=').collect();
	let mut out = Vec::with_capacity(s.len() * 3 / 4);
	for chunk in s.chunks(4) {
		let mut n = 0u32;
		for (i, c) in chunk.iter().enumerate() {
			n |= val(*c) << (18 - 6 * i);
		}
		let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
		out.extend_from_slice(&bytes[..chunk.len().saturating_sub(1)]);
	}
	out
}

fn typed(kind: &str, bytes: &[u8]) -> Vec<f64> {
	macro_rules! read {
		($t:ty, $n:expr) => {
			bytes.chunks_exact($n).map(|c| <$t>::from_le_bytes(c.try_into().unwrap()) as f64).collect()
		};
	}
	match kind {
		"Float32Array" => read!(f32, 4),
		"Float64Array" => read!(f64, 8),
		"Int8Array" => read!(i8, 1),
		"Uint8Array" | "Uint8ClampedArray" => read!(u8, 1),
		"Int16Array" => read!(i16, 2),
		"Uint16Array" => read!(u16, 2),
		"Int32Array" => read!(i32, 4),
		"Uint32Array" => read!(u32, 4),
		_ => Vec::new(),
	}
}

fn arr_n<const N: usize>(v: Option<&Value>) -> [f64; N] {
	let mut out = [f64::NAN; N];
	if let Some(items) = v.and_then(Value::as_arr) {
		for (i, x) in items.iter().take(N).enumerate() {
			out[i] = num_of(x);
		}
	}
	out
}

fn num_of(v: &Value) -> f64 {
	match v {
		Value::Num(n) => *n,
		Value::Obj(_) => match v.get("v").and_then(Value::as_str) {
			Some("NaN") => f64::NAN,
			Some("Infinity") => f64::INFINITY,
			Some("-Infinity") => f64::NEG_INFINITY,
			Some("-0") => -0.0,
			Some(s) => s.parse().unwrap_or(f64::NAN),
			None => f64::NAN,
		},
		_ => f64::NAN,
	}
}

/// Decodes one encoded value; `{"$":"ref"}` resolves to the value of the same id met before in the same value.
pub fn decode(v: &Value, bins: &Bins) -> TVal {
	let mut seen: HashMap<i64, TVal> = HashMap::new();
	decode_in(v, bins, &mut seen)
}

fn decode_in(v: &Value, bins: &Bins, seen: &mut HashMap<i64, TVal>) -> TVal {
	match v {
		Value::Null => TVal::Null,
		Value::Bool(b) => TVal::Bool(*b),
		Value::Num(n) => TVal::Num(*n),
		Value::Str(s) => TVal::Str(s.clone()),
		Value::Arr(items) => TVal::Arr(items.iter().map(|x| decode_in(x, bins, seen)).collect()),
		Value::Obj(fields) => {
			let tag = v.get("$").and_then(Value::as_str);
			let fields_of = |seen: &mut HashMap<i64, TVal>, skip: &[&str]| -> Vec<(String, TVal)> {
				fields.iter().filter(|(k, _)| !skip.contains(&k.as_str())).map(|(k, x)| (if k == "$$" { "$".to_string() } else { k.clone() }, decode_in(x, bins, seen))).collect()
			};
			let id = v.get("id").and_then(Value::as_f64).map(|x| x as i64);
			let out = match tag {
				None => TVal::Obj(fields_of(seen, &[])),
				Some("u") => TVal::Undef,
				Some("n") => TVal::Num(num_of(v)),
				Some("v2") => TVal::V2(arr_n(v.get("v"))),
				Some("v3") => TVal::V3(arr_n(v.get("v"))),
				Some("v4") => TVal::V4(arr_n(v.get("v"))),
				Some("q") => TVal::Quat(arr_n(v.get("v"))),
				Some("e") => TVal::Euler(arr_n(v.get("v")), v.get("o").and_then(Value::as_str).unwrap_or("XYZ").to_string()),
				Some("m3") => TVal::M3(arr_n(v.get("v"))),
				Some("m4") => TVal::M4(arr_n(v.get("v"))),
				Some("c") => TVal::Color(arr_n(v.get("v"))),
				Some("box3") => TVal::Box3(arr_n(v.get("min")), arr_n(v.get("max"))),
				Some("ref") => return id.and_then(|i| seen.get(&i).cloned()).unwrap_or(TVal::Cut),
				Some("cut") => TVal::Cut,
				Some("fn") => TVal::Fn(v.get("name").and_then(Value::as_str).unwrap_or("").to_string()),
				Some("sym") | Some("promise") | Some("dom") => TVal::Opaque(tag.unwrap().to_string()),
				Some("bin") => {
					let key = v.get("id").and_then(Value::as_str).unwrap_or("");
					let kind = v.get("t").and_then(Value::as_str).unwrap_or("").to_string();
					let data = bins.0.get(key).and_then(|b| b.get("b64")).and_then(Value::as_str).map(|s| typed(&kind, &b64(s))).unwrap_or_default();
					TVal::Typed(kind, Rc::new(data))
				}
				Some("str") => {
					let key = v.get("id").and_then(Value::as_str).unwrap_or("");
					TVal::Str(bins.0.get(key).and_then(|b| b.get("text")).and_then(Value::as_str).unwrap_or("").to_string())
				}
				Some("map") => {
					let mut list = Vec::new();
					for e in v.get("e").and_then(Value::as_arr).unwrap_or(&[]) {
						let k = decode_in(e.as_arr().and_then(|a| a.first()).unwrap_or(&Value::Null), bins, seen);
						let x = decode_in(e.as_arr().and_then(|a| a.get(1)).unwrap_or(&Value::Null), bins, seen);
						list.push((k, x));
					}
					TVal::Map(list)
				}
				Some("set") => TVal::Set(v.get("v").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| decode_in(x, bins, seen)).collect()),
				Some("mat") | Some("three") => TVal::Three(v.get("type").and_then(Value::as_str).unwrap_or("").to_string(), fields_of(seen, &["$", "type"])),
				Some("obj") => TVal::Inst(v.get("cls").and_then(Value::as_str).unwrap_or("").to_string(), fields_of(seen, &["$", "cls", "id"])),
				Some("o3") => {
					let vec3 = |k: &str| match v.get(k).map(|x| decode_in(x, bins, &mut HashMap::new())) {
						Some(TVal::V3(a)) => a,
						_ => [f64::NAN; 3],
					};
					let node = Node {
						id: id.unwrap_or(-1),
						kind: v.get("type").and_then(Value::as_str).unwrap_or("").to_string(),
						name: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
						bone: v.get("bone").and_then(Value::as_bool).unwrap_or(false),
						position: vec3("p"),
						quaternion: arr_n(v.get("q").and_then(|q| q.get("v"))),
						scale: vec3("s"),
						up: vec3("up"),
						world: arr_n(v.get("w").and_then(|q| q.get("v"))),
						visible: v.get("visible").and_then(Value::as_bool).unwrap_or(true),
						user_data: v.get("ud").map(|x| decode_in(x, bins, seen)).unwrap_or(TVal::Undef),
						mesh: TVal::Obj(["geo", "skel"].iter().filter_map(|k| v.get(k).map(|x| (k.to_string(), decode_in(x, bins, seen)))).collect()),
						children: Vec::new(),
					};
					// a child may refer back to this node: register it before its children
					let placeholder = TVal::Node(Rc::new(node.clone()));
					if let Some(i) = id {
						seen.insert(i, placeholder);
					}
					let children = v.get("children").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| decode_in(x, bins, seen)).collect();
					TVal::Node(Rc::new(Node { children, ..node }))
				}
				Some(other) => TVal::Opaque(other.to_string()),
			};
			if let (Some(i), Some(t)) = (id, tag) {
				if matches!(t, "map" | "set" | "obj" | "o3") {
					seen.insert(i, out.clone());
				}
			}
			out
		}
	}
}

/// The oracle's rule for one number.
pub fn near(a: f64, b: f64) -> bool {
	if a.is_nan() || b.is_nan() {
		return a.is_nan() && b.is_nan();
	}
	if a.is_infinite() || b.is_infinite() {
		return a == b;
	}
	(a - b).abs() <= TOLERANCE * 1f64.max(a.abs()).max(b.abs())
}

/// The first difference between two values by the oracle's rule (path, what), or None. A Cut on either side is the
/// same as anything; an undefined field of an object counts as absent; a function equals any function.
pub fn same(a: &TVal, b: &TVal) -> Option<(String, String)> {
	same_at(a, b, "$")
}

fn same_at(a: &TVal, b: &TVal, path: &str) -> Option<(String, String)> {
	let differ = |what: String| Some((path.to_string(), what));
	let nums = |x: &[f64], y: &[f64]| -> Option<(String, String)> {
		if x.len() != y.len() {
			return Some((path.to_string(), format!("length {} != {}", x.len(), y.len())));
		}
		x.iter().zip(y).enumerate().find(|(_, (p, q))| !near(**p, **q)).map(|(i, (p, q))| (format!("{path}[{i}]"), format!("{p} != {q}")))
	};
	let fields = |x: &[(String, TVal)], y: &[(String, TVal)]| -> Option<(String, String)> {
		let keys = |f: &[(String, TVal)]| f.iter().filter(|(_, v)| *v != TVal::Undef).map(|(k, _)| k.clone()).collect::<Vec<_>>();
		let (kx, ky) = (keys(x), keys(y));
		if let Some(k) = kx.iter().find(|k| !ky.contains(k)) {
			return Some((path.to_string(), format!("key {k} only in the first")));
		}
		if let Some(k) = ky.iter().find(|k| !kx.contains(k)) {
			return Some((path.to_string(), format!("key {k} only in the second")));
		}
		for k in &kx {
			let p = x.iter().find(|(n, _)| n == k).map(|(_, v)| v).unwrap();
			let q = y.iter().find(|(n, _)| n == k).map(|(_, v)| v).unwrap();
			if let Some(d) = same_at(p, q, &format!("{path}.{k}")) {
				return Some(d);
			}
		}
		None
	};
	match (a, b) {
		(TVal::Cut, _) | (_, TVal::Cut) => None,
		(TVal::Num(x), TVal::Num(y)) => (!near(*x, *y)).then(|| (path.to_string(), format!("{x} != {y}"))),
		(TVal::V2(x), TVal::V2(y)) => nums(x, y),
		(TVal::V3(x), TVal::V3(y)) | (TVal::Color(x), TVal::Color(y)) => nums(x, y),
		(TVal::V4(x), TVal::V4(y)) | (TVal::Quat(x), TVal::Quat(y)) => nums(x, y),
		(TVal::Euler(x, o), TVal::Euler(y, p)) => if o != p { differ(format!("order {o} != {p}")) } else { nums(x, y) },
		(TVal::M3(x), TVal::M3(y)) => nums(x, y),
		(TVal::M4(x), TVal::M4(y)) => nums(x, y),
		(TVal::Box3(a0, a1), TVal::Box3(b0, b1)) => nums(a0, b0).or_else(|| nums(a1, b1)),
		(TVal::Typed(k1, x), TVal::Typed(k2, y)) => if k1 != k2 { differ(format!("{k1} != {k2}")) } else { nums(x, y) },
		(TVal::Arr(x), TVal::Arr(y)) | (TVal::Set(x), TVal::Set(y)) => {
			if x.len() != y.len() {
				return differ(format!("length {} != {}", x.len(), y.len()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, (p, q))| same_at(p, q, &format!("{path}[{i}]")))
		}
		(TVal::Map(x), TVal::Map(y)) => {
			if x.len() != y.len() {
				return differ(format!("map size {} != {}", x.len(), y.len()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, ((k1, v1), (k2, v2)))| same_at(k1, k2, &format!("{path}<k{i}>")).or_else(|| same_at(v1, v2, &format!("{path}<{i}>"))))
		}
		(TVal::Obj(x), TVal::Obj(y)) => fields(x, y),
		(TVal::Inst(c1, x), TVal::Inst(c2, y)) | (TVal::Three(c1, x), TVal::Three(c2, y)) => if c1 != c2 { differ(format!("{c1} != {c2}")) } else { fields(x, y) },
		(TVal::Node(x), TVal::Node(y)) => {
			if x.name != y.name || x.kind != y.kind || x.bone != y.bone || x.children.len() != y.children.len() {
				return differ(format!("node {} {} != {} {}", x.kind, x.name, y.kind, y.name));
			}
			nums(&x.position, &y.position)
				.or_else(|| nums(&x.quaternion, &y.quaternion))
				.or_else(|| nums(&x.scale, &y.scale))
				.or_else(|| nums(&x.world, &y.world))
				.or_else(|| x.children.iter().zip(&y.children).enumerate().find_map(|(i, (p, q))| same_at(p, q, &format!("{path}.{}[{i}]", x.name))))
		}
		(TVal::Fn(_), TVal::Fn(_)) => None,
		_ => (a != b).then(|| (path.to_string(), format!("{} != {}", short(a), short(b)))),
	}
}

pub fn short(v: &TVal) -> String {
	let t = format!("{v:?}");
	if t.len() > 120 {
		format!("{}...", &t[..t.char_indices().take_while(|(i, _)| *i < 120).last().map(|(i, c)| i + c.len_utf8()).unwrap_or(0)])
	} else {
		t
	}
}

/// A JS throw as a sample records it.
#[derive(Clone, Debug, PartialEq)]
pub struct Thrown {
	pub name: String,
	pub message: String,
	pub code: Option<String>,
}

/// What an adapter answers: the function's result, or its throw.
pub type Res<T> = Result<T, Thrown>;

/// One recorded call, as an adapter sees it.
pub struct Call {
	/// The arguments as they came in; an adapter that changes them in place leaves them as the port left them.
	pub args: Vec<TVal>,
	/// Set by the adapter: true while the function is a stub (`todo!` or not written), so the sample counts as not
	/// ported rather than as a difference.
	pub not_ported: bool,
}

impl Call {
	pub fn arg(&self, i: usize) -> &TVal {
		static U: TVal = TVal::Undef;
		self.args.get(i).unwrap_or(&U)
	}
}

/// Runs a module's function on one sample: the result (or throw); the arguments as left in `call.args`.
pub type Adapter = fn(&mut Call) -> Res<TVal>;

thread_local! {
	static SUBS: RefCell<Option<Vec<(String, TVal, bool)>>> = const { RefCell::new(None) };
}

/// The recorded result of the next call of a traced function (`"<module>#<name>"`, e.g. `"motion/ik.js#solveIk"`)
/// that the JS call under check made: a port whose callee is still another lane's stub answers from the recording
/// (in order, per function). None outside a trace check or past the recorded calls. Only the result is recorded: a
/// callee's changes to its arguments are not replayed (a sample that needs them passes once the callee is ported).
pub fn answer(function: &str) -> Option<TVal> {
	SUBS.with(|s| {
		let mut s = s.borrow_mut();
		let list = s.as_mut()?;
		let e = list.iter_mut().find(|(f, _, used)| f == function && !*used)?;
		e.2 = true;
		Some(e.1.clone())
	})
}

/// One module's result over its traces.
#[derive(Debug, Default)]
pub struct Report {
	pub functions: usize,
	pub samples: usize,
	pub pass: usize,
	pub not_ported: usize,
	pub differ: Vec<String>,
}

/// Checks every traced function of `module` (its path under src/, e.g. "motion/ik.js") against `adapters`.
pub fn check_module(traces: &Path, module: &str, adapters: &[(&str, Adapter)]) -> Report {
	let dir = traces.join(module);
	let mut report = Report::default();
	let Ok(entries) = std::fs::read_dir(&dir) else { return report };
	// a stub's todo! is counted, not printed
	std::panic::set_hook(Box::new(|_| {}));
	let mut files: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
	files.sort();
	for file in files {
		let function = file.file_stem().unwrap().to_string_lossy().to_string();
		let text = std::fs::read_to_string(&file).unwrap();
		let doc = json::parse(&text).expect("traces json");
		let bins = Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
		let samples = doc.get("samples").and_then(Value::as_arr).unwrap_or(&[]);
		report.functions += 1;
		let adapter = adapters.iter().find(|(n, _)| *n == function).map(|(_, a)| *a);
		for s in samples {
			report.samples += 1;
			let source = s.get("source").and_then(Value::as_str).unwrap_or("").to_string();
			let Some(adapter) = adapter else {
				report.not_ported += 1;
				continue;
			};
			let args = match decode(s.get("args").unwrap_or(&Value::Null), &bins) {
				TVal::Arr(a) => a,
				_ => Vec::new(),
			};
			let subs: Vec<(String, TVal, bool)> = s
				.get("subs")
				.and_then(Value::as_arr)
				.unwrap_or(&[])
				.iter()
				.map(|x| (x.get("fn").and_then(Value::as_str).unwrap_or("").to_string(), decode(x.get("ret").unwrap_or(&Value::Null), &bins), false))
				.collect();
			SUBS.with(|c| *c.borrow_mut() = Some(subs));
			let mut call = Call { args, not_ported: false };
			let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapter(&mut call)));
			SUBS.with(|c| *c.borrow_mut() = None);
			let out = match out {
				Ok(o) => o,
				Err(p) => {
					let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
					if msg.contains("not yet implemented") || msg.contains("not implemented") {
						report.not_ported += 1;
					} else {
						report.differ.push(format!("{function} {source}: panicked: {msg}"));
					}
					continue;
				}
			};
			if call.not_ported {
				report.not_ported += 1;
				continue;
			}
			let thrown = s.get("thrown");
			let verdict = match (thrown, out) {
				(Some(t), Err(e)) => {
					// an engine error (TypeError, RangeError, ...) is a throw with words of its own; any other throw is
					// a refusal the Studio shows or a receipt carries: the same words
					let words = t.get("message").and_then(Value::as_str).unwrap_or("");
					let engine = matches!(t.get("name").and_then(Value::as_str), Some("TypeError" | "RangeError" | "ReferenceError" | "SyntaxError"));
					(engine || e.message == words).then_some(()).ok_or(format!("threw {:?}, the JS {words:?}", e.message))
				}
				(Some(t), Ok(v)) => Err(format!("returned {}, the JS threw {}", short(&v), t.get("message").and_then(Value::as_str).unwrap_or(""))),
				(None, Err(e)) => Err(format!("threw {:?}", e.message)),
				(None, Ok(v)) => {
					let want = decode(s.get("ret").unwrap_or(&Value::Null), &bins);
					match same(&want, &v) {
						Some((p, w)) => Err(format!("result {p}: {w}")),
						None => {
							let after = match decode(s.get("after").unwrap_or(&Value::Null), &bins) {
								TVal::Arr(a) => a,
								_ => Vec::new(),
							};
							match same(&TVal::Arr(after), &TVal::Arr(call.args.clone())) {
								Some((p, w)) => Err(format!("arguments after {p}: {w}")),
								None => Ok(()),
							}
						}
					}
				}
			};
			match verdict {
				Ok(()) => report.pass += 1,
				Err(why) => report.differ.push(format!("{function} {source}: {why}")),
			}
		}
	}
	report
}

// ---- conversions the generated adapters use (a missing or mistyped value gives NaN, false or "") ----

pub fn num(v: &TVal) -> f64 {
	v.num()
}
pub fn boolean(v: &TVal) -> bool {
	matches!(v, TVal::Bool(true))
}
pub fn string(v: &TVal) -> &str {
	v.str()
}
pub fn v3(v: &TVal) -> [f64; 3] {
	match v {
		TVal::V3(a) => *a,
		_ => [f64::NAN; 3],
	}
}
pub fn quat(v: &TVal) -> [f64; 4] {
	match v {
		TVal::Quat(a) => *a,
		_ => [f64::NAN; 4],
	}
}
pub fn m4(v: &TVal) -> [f64; 16] {
	match v {
		TVal::M4(a) => *a,
		_ => [f64::NAN; 16],
	}
}

/// A Rust result as a trace value.
pub trait ToTVal {
	fn to_tval(self) -> TVal;
}
impl ToTVal for TVal {
	fn to_tval(self) -> TVal {
		self
	}
}
impl ToTVal for f64 {
	fn to_tval(self) -> TVal {
		TVal::Num(self)
	}
}
impl ToTVal for bool {
	fn to_tval(self) -> TVal {
		TVal::Bool(self)
	}
}
impl ToTVal for String {
	fn to_tval(self) -> TVal {
		TVal::Str(self)
	}
}
impl ToTVal for [f64; 3] {
	fn to_tval(self) -> TVal {
		TVal::V3(self)
	}
}
impl ToTVal for [f64; 4] {
	fn to_tval(self) -> TVal {
		TVal::Quat(self)
	}
}
impl ToTVal for [f64; 16] {
	fn to_tval(self) -> TVal {
		TVal::M4(self)
	}
}
pub fn to_tval<T: ToTVal>(v: T) -> TVal {
	v.to_tval()
}

/// A rig (types.rs) from a traced three.js root node: nodes in traverse order (depth first, children in order),
/// world matrices as recorded, userData.poseBind when the trace carried it as a Map of node to {position,
/// quaternion}. A mesh's geometry and skeleton come from the node's "mesh" record.
pub fn rig_of(v: &TVal) -> Option<crate::types::Rig> {
	use crate::types::{MeshData, NodeKind, Rig, RigNode, IDENTITY};
	let TVal::Node(root) = v else { return None };
	let mut nodes: Vec<RigNode> = Vec::new();
	let mut world = Vec::new();
	let mut ids: Vec<i64> = Vec::new();
	fn walk(n: &Node, parent: Option<usize>, nodes: &mut Vec<RigNode>, world: &mut Vec<[f64; 16]>, ids: &mut Vec<i64>) {
		let i = nodes.len();
		let kind = match n.kind.as_str() {
			"Bone" => NodeKind::Bone,
			"Group" | "Object3D" => NodeKind::Group,
			"Mesh" => NodeKind::Mesh,
			"SkinnedMesh" => NodeKind::SkinnedMesh,
			_ => NodeKind::Other,
		};
		nodes.push(RigNode { name: n.name.clone(), kind, parent, children: Vec::new(), position: n.position, quaternion: n.quaternion, scale: n.scale, visible: n.visible, mesh: None });
		world.push(n.world);
		ids.push(n.id);
		if let Some(p) = parent {
			nodes[p].children.push(i);
		}
		for c in &n.children {
			if let TVal::Node(c) = c {
				walk(c, Some(i), nodes, world, ids);
			}
		}
	}
	walk(root, None, &mut nodes, &mut world, &mut ids);
	// meshes: geometry and skeleton (bones by node id)
	fn collect<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
		out.push(n);
		for c in &n.children {
			if let TVal::Node(c) = c {
				collect(c, out);
			}
		}
	}
	let mut flat = Vec::new();
	collect(root, &mut flat);
	for (i, n) in flat.iter().enumerate() {
		let geo = n.mesh.get("geo");
		if geo.is_nullish() {
			continue;
		}
		let floats = |k: &str| -> Vec<f32> {
			match geo.get(k).get("a") {
				TVal::Typed(_, d) => d.iter().map(|x| *x as f32).collect(),
				_ => Vec::new(),
			}
		};
		let skel = n.mesh.get("skel");
		let bone_ix = |t: &TVal| match t {
			TVal::Node(b) => ids.iter().position(|x| *x == b.id),
			_ => None,
		};
		nodes[i].mesh = Some(MeshData {
			position: floats("position"),
			skin_index: floats("skinIndex"),
			skin_weight: floats("skinWeight"),
			index: match geo.get("index") {
				TVal::Typed(_, d) => d.iter().map(|x| *x as u32).collect(),
				_ => Vec::new(),
			},
			bind_matrix: match skel.get("bindMatrix") {
				TVal::M4(m) => Some(*m),
				_ => None,
			},
			bones: match skel.get("bones") {
				TVal::Arr(b) => b.iter().filter_map(bone_ix).collect(),
				_ => Vec::new(),
			},
			bone_inverses: match skel.get("inverses") {
				TVal::Arr(b) => b.iter().map(m4).collect(),
				_ => Vec::new(),
			},
		});
	}
	let pose_bind = match root.user_data.get("poseBind") {
		TVal::Map(entries) => Some(
			entries
				.iter()
				.filter_map(|(k, x)| {
					let TVal::Node(b) = k else { return None };
					let i = ids.iter().position(|id| *id == b.id)?;
					Some((i, v3(x.get("position")), quat(x.get("quaternion"))))
				})
				.collect(),
		),
		_ => None,
	};
	let _ = IDENTITY;
	Some(Rig { model: String::new(), nodes, parent_world: IDENTITY, world, pose_bind })
}
