//! Reading and writing the shape oracle's case files (native/kernel/tools/oracle/shapes, map, shared): a case is
//! `<id>.json` with the forms of `tools/oracle/js-value.mjs` and `<id>.bin` holding its typed arrays
//! (`{"$":"f32","bin":[byte offset, count]}`). The Rust runner writes the same files, so `compare.mjs` compares
//! the JS original with the port case by case.

use crate::buffer::{Attribute, Geometry, Group};
use cc_doc::Value;
use std::path::{Path, PathBuf};

/// A value of a case file: JSON with the special numbers, `undefined` and typed arrays put back.
#[derive(Clone, Debug, PartialEq)]
pub enum Tv {
	Undef,
	Null,
	Bool(bool),
	Num(f64),
	Str(String),
	Arr(Vec<Tv>),
	/// Keys in the order the JS object held them.
	Obj(Vec<(String, Tv)>),
	F32(Vec<f32>),
	F64(Vec<f64>),
	U32(Vec<u32>),
	U8(Vec<u8>),
}

impl Tv {
	pub fn get(&self, key: &str) -> Option<&Tv> {
		match self {
			Tv::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
			_ => None,
		}
	}
	/// Steps by object key or array index (`"parts", "0", "raw"`).
	pub fn at(&self, path: &[&str]) -> Option<&Tv> {
		let mut v = self;
		for step in path {
			v = match v {
				Tv::Arr(items) => items.get(step.parse::<usize>().ok()?)?,
				_ => v.get(step)?,
			};
		}
		Some(v)
	}
	pub fn num(&self) -> Option<f64> {
		match self {
			Tv::Num(n) => Some(*n),
			_ => None,
		}
	}
	pub fn str(&self) -> Option<&str> {
		match self {
			Tv::Str(s) => Some(s),
			_ => None,
		}
	}
	pub fn arr(&self) -> Option<&[Tv]> {
		match self {
			Tv::Arr(a) => Some(a),
			_ => None,
		}
	}
	/// A number array (plain or typed) as f64.
	pub fn nums(&self) -> Option<Vec<f64>> {
		match self {
			Tv::Arr(a) => a.iter().map(|v| v.num()).collect(),
			Tv::F32(a) => Some(a.iter().map(|&v| v as f64).collect()),
			Tv::F64(a) => Some(a.clone()),
			Tv::U32(a) => Some(a.iter().map(|&v| v as f64).collect()),
			Tv::U8(a) => Some(a.iter().map(|&v| v as f64).collect()),
			_ => None,
		}
	}
	/// The plain JSON value (typed arrays as arrays of numbers; `undefined` dropped from objects, null in arrays).
	pub fn to_value(&self) -> Value {
		match self {
			Tv::Undef | Tv::Null => Value::Null,
			Tv::Bool(b) => Value::Bool(*b),
			Tv::Num(n) => Value::Num(*n),
			Tv::Str(s) => Value::Str(s.clone()),
			Tv::Arr(a) => Value::Arr(a.iter().map(Tv::to_value).collect()),
			Tv::Obj(f) => Value::Obj(f.iter().filter(|(_, v)| !matches!(v, Tv::Undef)).map(|(k, v)| (k.clone(), v.to_value())).collect()),
			other => Value::Arr(other.nums().unwrap_or_default().into_iter().map(Value::Num).collect()),
		}
	}
	/// A JSON value as a case value.
	pub fn from_value(v: &Value) -> Tv {
		match v {
			Value::Null => Tv::Null,
			Value::Bool(b) => Tv::Bool(*b),
			Value::Num(n) => Tv::Num(*n),
			Value::Str(s) => Tv::Str(s.clone()),
			Value::Arr(a) => Tv::Arr(a.iter().map(Tv::from_value).collect()),
			Value::Obj(f) => Tv::Obj(f.iter().map(|(k, v)| (k.clone(), Tv::from_value(v))).collect()),
		}
	}
	/// A geometry written by the oracle with full arrays (`plainGeometry`); `None` for a digest or anything else.
	pub fn geometry(&self) -> Option<Geometry> {
		let Tv::Obj(attrs) = self.get("attributes")? else { return None };
		let mut g = Geometry::new();
		for (name, a) in attrs {
			let size = a.get("size")?.num()? as usize;
			let normalized = matches!(a.get("normalized"), Some(Tv::Bool(true)));
			let array = match a.get("array")? {
				Tv::F32(v) => v.clone(),
				other => other.nums()?.into_iter().map(|x| x as f32).collect(),
			};
			g.attributes.push((name.clone(), Attribute { size, normalized, array }));
		}
		g.index = match self.get("index") {
			Some(Tv::U32(i)) => Some(i.clone()),
			Some(Tv::Null) | None => None,
			Some(other) => Some(other.nums()?.into_iter().map(|x| x as u32).collect()),
		};
		for group in self.get("groups").and_then(Tv::arr).unwrap_or(&[]) {
			g.groups.push(Group {
				start: group.get("start")?.num()? as usize,
				count: group.get("count")?.num()? as usize,
				material_index: group.get("materialIndex").and_then(Tv::num).unwrap_or(0.0) as usize,
			});
		}
		if let Some(range) = self.get("drawRange") {
			g.draw_range = (range.get("start").and_then(Tv::num).unwrap_or(0.0) as usize, range.get("count").and_then(Tv::num).map(|c| c as usize));
		}
		Some(g)
	}
}

/// Reads one case of an oracle output folder (`<dir>/cases/<id>.json` and `.bin`).
pub fn read_case(dir: &Path, id: &str) -> Result<Tv, String> {
	let json = std::fs::read_to_string(dir.join("cases").join(format!("{id}.json"))).map_err(|e| format!("{id}: {e}"))?;
	let bin = std::fs::read(dir.join("cases").join(format!("{id}.bin"))).unwrap_or_default();
	let value = cc_doc::json::parse(&json).map_err(|e| format!("{id}: {e:?}"))?;
	decode(&value, &bin)
}

/// The ids of an oracle output folder, from its `index-*.json` files in shard order.
pub fn case_ids(dir: &Path) -> Result<Vec<String>, String> {
	let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
		.map_err(|e| format!("{}: {e}", dir.display()))?
		.filter_map(|e| e.ok().map(|e| e.path()))
		.filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("index-") && n.ends_with(".json")))
		.collect();
	files.sort();
	let mut ids = Vec::new();
	for f in files {
		let v = cc_doc::json::parse(&std::fs::read_to_string(&f).map_err(|e| e.to_string())?).map_err(|e| format!("{e:?}"))?;
		for row in v.as_arr().unwrap_or(&[]) {
			if let Some(id) = row.get("id").and_then(Value::as_str) {
				ids.push(id.to_string());
			}
		}
	}
	Ok(ids)
}

fn decode(v: &Value, bin: &[u8]) -> Result<Tv, String> {
	Ok(match v {
		Value::Obj(fields) => {
			if let Some(tag) = v.get("$").and_then(Value::as_str) {
				if fields.len() == 1 {
					return Ok(match tag {
						"nan" => Tv::Num(f64::NAN),
						"inf" => Tv::Num(f64::INFINITY),
						"-inf" => Tv::Num(f64::NEG_INFINITY),
						"-0" => Tv::Num(-0.0),
						"undef" => Tv::Undef,
						other => return Err(format!("unknown form {other}")),
					});
				}
				if let Some(at) = v.get("bin").and_then(Value::as_arr) {
					let (off, n) = (at[0].as_f64().unwrap_or(0.0) as usize, at[1].as_f64().unwrap_or(0.0) as usize);
					let take = |size: usize| bin.get(off..off + n * size).ok_or_else(|| format!("bin out of range {off} {n}"));
					return Ok(match tag {
						"f32" => Tv::F32(take(4)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()),
						"f64" => Tv::F64(take(8)?.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect()),
						"u32" => Tv::U32(take(4)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()),
						"u8" | "u8c" => Tv::U8(take(1)?.to_vec()),
						other => return Err(format!("unknown typed array {other}")),
					});
				}
				if let Some(items) = v.get("v").and_then(Value::as_arr) {
					let nums: Vec<f64> = items.iter().map(|x| decode(x, bin).ok().and_then(|t| t.num()).unwrap_or(f64::NAN)).collect();
					return Ok(match tag {
						"f32" => Tv::F32(nums.iter().map(|&x| x as f32).collect()),
						"f64" => Tv::F64(nums),
						"u32" => Tv::U32(nums.iter().map(|&x| x as u32).collect()),
						"u8" | "u8c" => Tv::U8(nums.iter().map(|&x| x as u8).collect()),
						other => return Err(format!("unknown typed array {other}")),
					});
				}
			}
			Tv::Obj(fields.iter().map(|(k, x)| Ok((k.clone(), decode(x, bin)?))).collect::<Result<_, String>>()?)
		}
		Value::Arr(items) => Tv::Arr(items.iter().map(|x| decode(x, bin)).collect::<Result<_, String>>()?),
		other => Tv::from_value(other),
	})
}

/// Writes case values in the oracle's forms: the json text and its bin.
#[derive(Default)]
pub struct CaseWriter {
	bin: Vec<u8>,
}

impl CaseWriter {
	pub fn new() -> CaseWriter {
		CaseWriter::default()
	}
	fn typed(&mut self, tag: &str, bytes: Vec<u8>, count: usize) -> Value {
		let at = self.bin.len();
		self.bin.extend(bytes);
		Value::obj(vec![("$", Value::str(tag)), ("bin", Value::Arr(vec![Value::num(at as f64), Value::num(count as f64)]))])
	}
	/// A number, with the forms for NaN, the infinities and -0.
	pub fn num(x: f64) -> Value {
		let form = |t: &str| Value::obj(vec![("$", Value::str(t))]);
		if x.is_nan() {
			form("nan")
		} else if x == f64::INFINITY {
			form("inf")
		} else if x == f64::NEG_INFINITY {
			form("-inf")
		} else if x == 0.0 && x.is_sign_negative() {
			form("-0")
		} else {
			Value::Num(x)
		}
	}
	pub fn value(&mut self, v: &Tv) -> Value {
		match v {
			Tv::Undef => Value::obj(vec![("$", Value::str("undef"))]),
			Tv::Null => Value::Null,
			Tv::Bool(b) => Value::Bool(*b),
			Tv::Num(n) => CaseWriter::num(*n),
			Tv::Str(s) => Value::Str(s.clone()),
			Tv::Arr(a) => Value::Arr(a.iter().map(|x| self.value(x)).collect()),
			Tv::Obj(f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, Tv::Undef)).map(|(k, x)| (k.clone(), self.value(x))).collect()),
			Tv::F32(a) => self.typed("f32", a.iter().flat_map(|x| x.to_le_bytes()).collect(), a.len()),
			Tv::F64(a) => self.typed("f64", a.iter().flat_map(|x| x.to_le_bytes()).collect(), a.len()),
			Tv::U32(a) => self.typed("u32", a.iter().flat_map(|x| x.to_le_bytes()).collect(), a.len()),
			Tv::U8(a) => self.typed("u8", a.clone(), a.len()),
		}
	}
	/// A geometry as the oracle's `plainGeometry` writes it.
	pub fn geometry(g: &Geometry) -> Tv {
		let num = |x: usize| Tv::Num(x as f64);
		Tv::Obj(vec![
			(
				"attributes".into(),
				Tv::Obj(
					g.attributes
						.iter()
						.map(|(n, a)| (n.clone(), Tv::Obj(vec![("size".into(), num(a.size)), ("normalized".into(), Tv::Bool(a.normalized)), ("array".into(), Tv::F32(a.array.clone()))])))
						.collect(),
				),
			),
			("index".into(), g.index.as_ref().map(|i| Tv::U32(i.clone())).unwrap_or(Tv::Null)),
			("groups".into(), Tv::Arr(g.groups.iter().map(|x| Tv::Obj(vec![("start".into(), num(x.start)), ("count".into(), num(x.count)), ("materialIndex".into(), num(x.material_index))])).collect())),
			("drawRange".into(), Tv::Obj(vec![("start".into(), num(g.draw_range.0)), ("count".into(), g.draw_range.1.map(num).unwrap_or(Tv::Null))])),
		])
	}
	/// Writes `<dir>/cases/<id>.json` (and `.bin` when it has typed arrays).
	pub fn save(mut self, dir: &Path, id: &str, v: &Tv) -> std::io::Result<()> {
		let json = self.value(v).to_json();
		std::fs::create_dir_all(dir.join("cases"))?;
		std::fs::write(dir.join("cases").join(format!("{id}.json")), json)?;
		if !self.bin.is_empty() {
			std::fs::write(dir.join("cases").join(format!("{id}.bin")), &self.bin)?;
		}
		Ok(())
	}
}

/// The oracle output folder a test reads: `$CC_SHAPE_ORACLE/<set>` (the JS run, outside the repository). `None`
/// when the variable is not set, so a test without the corpus reports that and passes nothing.
pub fn oracle_dir(set: &str) -> Option<PathBuf> {
	std::env::var_os("CC_SHAPE_ORACLE").map(|root| PathBuf::from(root).join(set))
}
