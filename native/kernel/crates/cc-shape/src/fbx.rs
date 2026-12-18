//! FBX model files read as three.js r187's `FBXLoader` reads them (`examples/jsm/loaders/FBXLoader.js`, which the
//! Studio called from `src/scene-mesh-cache.js` and `src/scene-fbx.js`): a binary file (version 6400 and up, its
//! compressed arrays inflated) or an ASCII file (version 7000 and up) becomes the loader's node tree, and the tree
//! becomes the object tree `FBXTreeParser.parse` builds (groups, bones, meshes, skinned meshes, NURBS lines, cameras
//! and lights as plain objects), as a `sh_assets::Model` the kernel view draws and the measures read.
//!
//! The JS is followed function by function with the same names (`BinaryParser`, `TextParser`, `FBXTreeParser`,
//! `GeometryParser`, `generateTransform`, ...). The loader's node tree is a JS object graph; here it is `V`, a JS
//! value with an ordered object (`for ... in` order: integer keys ascending, then the rest as inserted). Where the JS
//! throws (a `TypeError` on a missing node, a `RangeError` past the end of the bytes), the parse answers an error and
//! no tree is made, as the caller's `catch` made none.
//!
//! The floating operations keep three's order: `Float32BufferAttribute` stores (f32), `applyMatrix4` and
//! `applyNormalMatrix` on attributes, `Object3D.applyMatrix4` (premultiply, decompose), `updateWorldMatrix`,
//! `normalizeSkinWeights`, `ShapeUtils.triangulateShape` (the earcut port), `NURBSCurve.getPoints`.
//!
//! Not made here: the animation clips (`AnimationParser`; no importer reads them), texture maps other than the base
//! colour's, a picture file outside the model (only pictures embedded in it are handed out), and what the loader
//! keeps for three's renderer alone (bump, normal, specular, environment maps; a camera's projection; a light's
//! colour and intensity). Cameras and lights stay in the tree as plain objects (`Kind::Object3D`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::buffer::{apply_mat3, apply_mat4_point, mat4_invert, mat4_multiply, normal_matrix, Mat4, IDENTITY4};
use crate::sh_assets::{self, Geometry, Image, Kind, Material, Model, Node, Skin, Texture};
use crate::three_color::srgb_to_linear;
use crate::three_quaternion::{compose, decompose, from_rotation_matrix, multiply as quat_multiply};

type V3 = [f64; 3];
type Q = [f64; 4];

// ------------------------------------------------------------------------------------------------ JS values

/// A value of the loader's node tree, as JS holds it.
#[derive(Clone, Debug)]
enum V {
	Undef,
	Bool(bool),
	Num(f64),
	Str(Rc<str>),
	/// A plain array of any values (a property list, a connection, a `[x, y, z]` value).
	Arr(Rc<RefCell<Vec<V>>>),
	/// A plain array of numbers (a binary typed array read out, `parseNumberArray`).
	Nums(Rc<Vec<f64>>),
	/// An `ArrayBuffer` (a binary `R` property: embedded picture bytes).
	Bytes(Rc<Vec<u8>>),
	Obj(Rc<RefCell<Obj>>),
}

/// A JS object: its keys in insertion order.
#[derive(Debug, Default)]
struct Obj {
	keys: Vec<Rc<str>>,
	vals: Vec<V>,
	index: HashMap<Rc<str>, usize>,
}

impl Obj {
	fn get(&self, k: &str) -> Option<&V> {
		self.index.get(k).map(|i| &self.vals[*i])
	}
	fn set(&mut self, k: &str, v: V) {
		match self.index.get(k) {
			Some(i) => self.vals[*i] = v,
			None => {
				let key: Rc<str> = Rc::from(k);
				self.index.insert(key.clone(), self.keys.len());
				self.keys.push(key);
				self.vals.push(v);
			}
		}
	}
	/// `for (key in o)` and `Object.keys(o)`: integer keys ascending, then the other keys as inserted.
	fn for_in(&self) -> Vec<Rc<str>> {
		let mut ints: Vec<(u32, Rc<str>)> = vec![];
		let mut rest = vec![];
		for k in &self.keys {
			match array_index(k) {
				Some(n) => ints.push((n, k.clone())),
				None => rest.push(k.clone()),
			}
		}
		ints.sort_by_key(|(n, _)| *n);
		ints.into_iter().map(|(_, k)| k).chain(rest).collect()
	}
}

/// A key that is an array index (a canonical integer below 2^32 - 1).
fn array_index(k: &str) -> Option<u32> {
	if k.is_empty() || k.len() > 10 || !k.bytes().all(|b| b.is_ascii_digit()) || (k.len() > 1 && k.starts_with('0')) {
		return None;
	}
	let n: u64 = k.parse().ok()?;
	(n < 4_294_967_295).then_some(n as u32)
}

fn new_obj() -> V {
	V::Obj(Rc::new(RefCell::new(Obj::default())))
}
fn s(text: &str) -> V {
	V::Str(Rc::from(text))
}
fn arr(items: Vec<V>) -> V {
	V::Arr(Rc::new(RefCell::new(items)))
}

/// JS `Number#toString`.
fn num_str(x: f64) -> String {
	if x.is_nan() {
		"NaN".into()
	} else if x == f64::INFINITY {
		"Infinity".into()
	} else if x == f64::NEG_INFINITY {
		"-Infinity".into()
	} else {
		cc_doc::json::fmt_number(x)
	}
}

/// JS `String(v)`.
fn js_string(v: &V) -> String {
	match v {
		V::Undef => "undefined".into(),
		V::Bool(b) => b.to_string(),
		V::Num(n) => num_str(*n),
		V::Str(t) => t.to_string(),
		V::Arr(a) => a.borrow().iter().map(|x| if matches!(x, V::Undef) { String::new() } else { js_string(x) }).collect::<Vec<_>>().join(","),
		V::Nums(a) => a.iter().map(|x| num_str(*x)).collect::<Vec<_>>().join(","),
		V::Bytes(_) => "[object ArrayBuffer]".into(),
		V::Obj(_) => "[object Object]".into(),
	}
}

/// JS white space and line terminators (`\s`, `String#trim`).
fn js_ws(c: char) -> bool {
	matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
fn js_trim(t: &str) -> &str {
	t.trim_matches(js_ws)
}

/// JS `Number(text)`.
fn str_to_number(t: &str) -> f64 {
	let t = js_trim(t);
	if t.is_empty() {
		return 0.0;
	}
	match t {
		"Infinity" | "+Infinity" => return f64::INFINITY,
		"-Infinity" => return f64::NEG_INFINITY,
		_ => {}
	}
	let lower = t.to_ascii_lowercase();
	for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
		if let Some(d) = lower.strip_prefix(prefix) {
			return if !d.is_empty() && d.chars().all(|c| c.is_digit(radix)) { d.chars().fold(0.0, |a, c| a * radix as f64 + c.to_digit(radix).unwrap() as f64) } else { f64::NAN };
		}
	}
	let b = t.as_bytes();
	let mut i = 0;
	if b[0] == b'+' || b[0] == b'-' {
		i = 1;
	}
	let int_start = i;
	while i < b.len() && b[i].is_ascii_digit() {
		i += 1;
	}
	let mut digits = i > int_start;
	if i < b.len() && b[i] == b'.' {
		i += 1;
		let f = i;
		while i < b.len() && b[i].is_ascii_digit() {
			i += 1;
		}
		digits = digits || i > f;
	}
	if !digits {
		return f64::NAN;
	}
	if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
		i += 1;
		if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
			i += 1;
		}
		let e = i;
		while i < b.len() && b[i].is_ascii_digit() {
			i += 1;
		}
		if i == e {
			return f64::NAN;
		}
	}
	if i != b.len() {
		return f64::NAN;
	}
	t.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `Number(v)` (`+v`).
fn to_number(v: &V) -> f64 {
	match v {
		V::Undef => f64::NAN,
		V::Bool(b) => *b as u8 as f64,
		V::Num(n) => *n,
		V::Str(t) => str_to_number(t),
		V::Arr(_) | V::Nums(_) => str_to_number(&js_string(v)),
		V::Bytes(_) | V::Obj(_) => f64::NAN,
	}
}

fn truthy(v: &V) -> bool {
	match v {
		V::Undef => false,
		V::Bool(b) => *b,
		V::Num(n) => *n != 0.0 && !n.is_nan(),
		V::Str(t) => !t.is_empty(),
		_ => true,
	}
}

fn is_array(v: &V) -> bool {
	matches!(v, V::Arr(_) | V::Nums(_))
}

/// `v[key]` (undefined where there is none, as a read on a primitive gives).
fn get(v: &V, key: &str) -> V {
	match v {
		V::Obj(o) => o.borrow().get(key).cloned().unwrap_or(V::Undef),
		V::Arr(a) => match key {
			"length" => V::Num(a.borrow().len() as f64),
			_ => array_index(key).and_then(|i| a.borrow().get(i as usize).cloned()).unwrap_or(V::Undef),
		},
		V::Nums(a) => match key {
			"length" => V::Num(a.len() as f64),
			_ => array_index(key).and_then(|i| a.get(i as usize).map(|x| V::Num(*x))).unwrap_or(V::Undef),
		},
		V::Str(t) => match key {
			"length" => V::Num(t.encode_utf16().count() as f64),
			_ => array_index(key).and_then(|i| t.encode_utf16().nth(i as usize)).map(|u| s(&String::from_utf16_lossy(&[u]))).unwrap_or(V::Undef),
		},
		_ => V::Undef,
	}
}

/// `v[key]` where the JS reads a property of `v` itself: a `TypeError` on undefined.
fn prop(v: &V, key: &str) -> Result<V, String> {
	match v {
		V::Undef => Err(format!("Cannot read properties of undefined (reading '{key}')")),
		_ => Ok(get(v, key)),
	}
}

/// `key in v`.
fn has(v: &V, key: &str) -> Result<bool, String> {
	match v {
		V::Obj(o) => Ok(o.borrow().get(key).is_some()),
		V::Arr(a) => Ok(key == "length" || array_index(key).is_some_and(|i| (i as usize) < a.borrow().len())),
		V::Nums(a) => Ok(key == "length" || array_index(key).is_some_and(|i| (i as usize) < a.len())),
		_ => Err(format!("Cannot use 'in' operator to search for '{key}' in {}", js_string(v))),
	}
}

/// `v[key] = value` in strict mode (a module): a `TypeError` on a primitive.
fn set(v: &V, key: &str, value: V) -> Result<(), String> {
	match v {
		V::Obj(o) => {
			o.borrow_mut().set(key, value);
			Ok(())
		}
		V::Arr(a) => {
			if let Some(i) = array_index(key) {
				let mut a = a.borrow_mut();
				let i = i as usize;
				if i >= a.len() {
					a.resize(i + 1, V::Undef);
				}
				a[i] = value;
			}
			Ok(())
		}
		V::Nums(_) | V::Bytes(_) => Ok(()),
		_ => Err(format!("Cannot create property '{key}' on {}", js_string(v))),
	}
}

/// `array.push(value)`.
fn push(v: &V, value: V) -> Result<V, String> {
	match v {
		V::Arr(a) => {
			a.borrow_mut().push(value);
			Ok(v.clone())
		}
		V::Nums(n) => {
			let mut items: Vec<V> = n.iter().map(|x| V::Num(*x)).collect();
			items.push(value);
			Ok(arr(items))
		}
		_ => Err("push is not a function".into()),
	}
}

/// The elements of an array (`forEach`), or an error for anything else.
fn items(v: &V) -> Result<Vec<V>, String> {
	match v {
		V::Arr(a) => Ok(a.borrow().clone()),
		V::Nums(n) => Ok(n.iter().map(|x| V::Num(*x)).collect()),
		_ => Err(format!("{} is not iterable", js_string(v))),
	}
}

/// The numbers of an array value (`.a`), as a JS array read with `Number()` where it is used in arithmetic.
fn nums(v: &V) -> Result<Rc<Vec<f64>>, String> {
	match v {
		V::Nums(n) => Ok(n.clone()),
		V::Arr(a) => Ok(Rc::new(a.borrow().iter().map(to_number).collect())),
		_ => Err(format!("{} is not an array", js_string(v))),
	}
}

/// `array[i]` read as a number (`fromArray`): an element of an array, a character of a string, NaN where none.
fn num_at(v: &V, i: usize) -> f64 {
	to_number(&get(v, &i.to_string()))
}

/// `parseFloat(v)`.
fn parse_float_v(v: &V) -> f64 {
	sh_assets::parse_float(&js_string(v))
}
/// `parseInt(v)`.
fn parse_int_v(v: &V) -> f64 {
	sh_assets::parse_int(&js_string(v))
}

/// The key a number takes in a JS object (`obj[n]`).
fn key(n: f64) -> String {
	num_str(n)
}

/// A JS `Map` key for a number (SameValueZero).
fn map_key(n: f64) -> u64 {
	if n == 0.0 {
		0
	} else if n.is_nan() {
		f64::NAN.to_bits()
	} else {
		n.to_bits()
	}
}

/// `TextDecoder().decode(bytes)`: UTF-8 with replacement, a leading byte order mark dropped.
fn decode_text(bytes: &[u8]) -> String {
	let b = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
	String::from_utf8_lossy(b).into_owned()
}

// ------------------------------------------------------------------------------------------------ BinaryReader

struct BinaryReader<'a> {
	b: &'a [u8],
	offset: usize,
}

const RANGE: &str = "Offset is outside the bounds of the DataView";

impl<'a> BinaryReader<'a> {
	fn new(b: &'a [u8]) -> Self {
		BinaryReader { b, offset: 0 }
	}
	fn size(&self) -> usize {
		self.b.len()
	}
	fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
		let end = self.offset.checked_add(n).filter(|e| *e <= self.b.len()).ok_or(RANGE)?;
		let out = &self.b[self.offset..end];
		self.offset = end;
		Ok(out)
	}
	fn get_uint8(&mut self) -> Result<u8, String> {
		Ok(self.take(1)?[0])
	}
	fn get_boolean(&mut self) -> Result<bool, String> {
		Ok(self.get_uint8()? & 1 == 1)
	}
	fn get_int16(&mut self) -> Result<i16, String> {
		Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
	}
	fn get_int32(&mut self) -> Result<i32, String> {
		Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
	}
	fn get_uint32(&mut self) -> Result<u32, String> {
		Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
	}
	/// `getInt64`: the JS's arithmetic on two halves in doubles, its 32-bit `~` and `&` included (a negative value
	/// whose low half has its top bit clear comes out as the JS gives it).
	fn get_int64(&mut self) -> Result<f64, String> {
		let low = self.get_uint32()?;
		let high = self.get_uint32()?;
		if high & 0x8000_0000 != 0 {
			let high = !(high as i32);
			let low = !(low as i32);
			// `low === 0xFFFFFFFF` never holds for a signed 32-bit value
			let low = low.wrapping_add(1);
			return Ok(-(high as f64 * 4294967296.0 + low as f64));
		}
		Ok(high as f64 * 4294967296.0 + low as f64)
	}
	fn get_uint64(&mut self) -> Result<f64, String> {
		let low = self.get_uint32()?;
		let high = self.get_uint32()?;
		Ok(high as f64 * 4294967296.0 + low as f64)
	}
	fn get_float32(&mut self) -> Result<f64, String> {
		Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()) as f64)
	}
	fn get_float64(&mut self) -> Result<f64, String> {
		Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
	}
	/// `getArrayBuffer(size)`: `ArrayBuffer.slice` clamps at the end.
	fn get_array_buffer(&mut self, size: usize) -> Vec<u8> {
		let start = self.offset.min(self.b.len());
		let end = self.offset.saturating_add(size).min(self.b.len());
		self.offset = self.offset.saturating_add(size);
		self.b[start..end].to_vec()
	}
	fn get_string(&mut self, size: usize) -> Result<String, String> {
		let a = self.take(size)?;
		let a = match a.iter().position(|b| *b == 0) {
			Some(n) => &a[..n],
			None => a,
		};
		Ok(decode_text(a))
	}
	fn array<T>(&mut self, size: usize, each: usize, mut read: impl FnMut(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
		if size.saturating_mul(each) > self.b.len().saturating_sub(self.offset) {
			return Err(RANGE.into());
		}
		(0..size).map(|_| read(self)).collect()
	}
}

/// fflate `unzlibSync`: the zlib header checked, the deflate stream between it and the checksum inflated (the
/// checksum is not read).
fn unzlib(d: &[u8]) -> Result<Vec<u8>, String> {
	let (b0, b1) = (d.first().copied().unwrap_or(0) as u32, d.get(1).copied().unwrap_or(0) as u32);
	if d.len() < 2 || (b0 & 15) != 8 || (b0 >> 4) > 7 || ((b0 << 8 | b1) % 31) != 0 {
		return Err("invalid zlib data".into());
	}
	if b1 & 32 != 0 {
		return Err("invalid zlib data: preset dictionaries not supported".into());
	}
	let body = if d.len() >= 6 { &d[2..d.len() - 4] } else { &[][..] };
	if body.is_empty() {
		return Ok(vec![]);
	}
	miniz_oxide::inflate::decompress_to_vec(body).map_err(|_| "invalid zlib data".to_string())
}

// ------------------------------------------------------------------------------------------------ BinaryParser

const BINARY_MAGIC: &[u8] = b"Kaydara FBX Binary  \0";

/// `BinaryParser.parse(buffer)`.
fn parse_binary(buffer: &[u8]) -> Result<V, String> {
	let mut reader = BinaryReader::new(buffer);
	reader.offset = 23;
	let version = reader.get_uint32()?;
	if version < 6400 {
		return Err(format!("THREE.FBXLoader: FBX version not supported, FileVersion: {version}"));
	}
	let all = new_obj();
	while !end_of_content(&reader) {
		if let Some(node) = parse_node(&mut reader, version)? {
			set(&all, &js_string(&get(&node, "name")), node)?;
		}
	}
	Ok(all)
}

/// `endOfContent(reader)`: the footer (160 bytes and the 16-byte alignment) is not read.
fn end_of_content(reader: &BinaryReader) -> bool {
	let (offset, size) = (reader.offset as f64, reader.size() as f64);
	if reader.size() % 16 == 0 {
		let aligned = ((offset + 160.0 + 16.0) as i64 as i32) & !0xf;
		aligned as f64 >= size
	} else {
		offset + 160.0 + 16.0 >= size
	}
}

/// `parseNode(reader, version)`: None for a NULL record.
fn parse_node(reader: &mut BinaryReader, version: u32) -> Result<Option<V>, String> {
	let node = new_obj();
	let wide = version >= 7500;
	let end_offset = if wide { reader.get_uint64()? } else { reader.get_uint32()? as f64 };
	let num_properties = if wide { reader.get_uint64()? } else { reader.get_uint32()? as f64 };
	if wide {
		reader.get_uint64()?;
	} else {
		reader.get_uint32()?;
	}
	let name_len = reader.get_uint8()? as usize;
	let name = reader.get_string(name_len)?;
	if end_offset == 0.0 {
		return Ok(None);
	}
	let mut property_list = vec![];
	let mut i = 0.0;
	while i < num_properties {
		property_list.push(parse_property(reader)?);
		i += 1.0;
	}
	let id = property_list.first().cloned().unwrap_or(s(""));
	let attr_name = property_list.get(1).cloned().unwrap_or(s(""));
	let attr_type = property_list.get(2).cloned().unwrap_or(s(""));
	set(&node, "singleProperty", V::Bool(num_properties == 1.0 && reader.offset as f64 == end_offset))?;
	while end_offset > reader.offset as f64 {
		if let Some(sub) = parse_node(reader, version)? {
			parse_sub_node(&name, &node, &sub)?;
		}
	}
	set(&node, "propertyList", arr(property_list))?;
	if matches!(id, V::Num(_)) {
		set(&node, "id", id)?;
	}
	if !matches!(&attr_name, V::Str(t) if t.is_empty()) {
		set(&node, "attrName", attr_name)?;
	}
	if !matches!(&attr_type, V::Str(t) if t.is_empty()) {
		set(&node, "attrType", attr_type)?;
	}
	if !name.is_empty() {
		set(&node, "name", s(&name))?;
	}
	Ok(Some(node))
}

/// `parseSubNode(name, node, subNode)`.
fn parse_sub_node(name: &str, node: &V, sub: &V) -> Result<(), String> {
	let sub_name = js_string(&get(sub, "name"));
	let list = items(&get(sub, "propertyList")).unwrap_or_default();
	let at = |i: usize| list.get(i).cloned().unwrap_or(V::Undef);
	if matches!(get(sub, "singleProperty"), V::Bool(true)) {
		let value = at(0);
		if is_array(&value) {
			set(node, &sub_name, sub.clone())?;
			set(sub, "a", value)?;
		} else {
			set(node, &sub_name, value)?;
		}
	} else if name == "Connections" && sub_name == "C" {
		let array = arr(list.iter().skip(1).cloned().collect());
		if matches!(get(node, "connections"), V::Undef) {
			set(node, "connections", arr(vec![]))?;
		}
		let connections = push(&get(node, "connections"), array)?;
		set(node, "connections", connections)?;
	} else if sub_name == "Properties70" {
		let keys = match sub {
			V::Obj(o) => o.borrow().for_in(),
			_ => vec![],
		};
		for k in keys {
			set(node, &k, get(sub, &k))?;
		}
	} else if name == "Properties70" && sub_name == "P" {
		let text = |v: V| match v {
			V::Str(t) => Ok(t.to_string()),
			other => Err(format!("{}.indexOf is not a function", js_string(&other))),
		};
		let mut inner_name = text(at(0))?;
		let mut type1 = text(at(1))?;
		if inner_name.starts_with("Lcl ") {
			inner_name = inner_name.replacen("Lcl ", "Lcl_", 1);
		}
		if type1.starts_with("Lcl ") {
			type1 = type1.replacen("Lcl ", "Lcl_", 1);
		}
		let value = if matches!(type1.as_str(), "Color" | "ColorRGB" | "Vector" | "Vector3D") || type1.starts_with("Lcl_") { arr(vec![at(4), at(5), at(6)]) } else { at(4) };
		let p = new_obj();
		set(&p, "type", s(&type1))?;
		set(&p, "type2", at(2))?;
		set(&p, "flag", at(3))?;
		set(&p, "value", value)?;
		set(node, &inner_name, p)?;
	} else if matches!(get(node, &sub_name), V::Undef) {
		let id = get(sub, "id");
		if let V::Num(n) = id {
			let m = new_obj();
			set(&m, &key(n), sub.clone())?;
			set(node, &sub_name, m)?;
		} else {
			set(node, &sub_name, sub.clone())?;
		}
	} else if sub_name == "PoseNode" {
		let mut current = get(node, &sub_name);
		if !is_array(&current) {
			current = arr(vec![current]);
		}
		let current = push(&current, sub.clone())?;
		set(node, &sub_name, current)?;
	} else {
		let holder = get(node, &sub_name);
		let id = js_string(&get(sub, "id"));
		if matches!(get(&holder, &id), V::Undef) {
			set(&holder, &id, sub.clone())?;
		}
	}
	Ok(())
}

/// `parseProperty(reader)`.
fn parse_property(reader: &mut BinaryReader) -> Result<V, String> {
	let kind = reader.get_string(1)?;
	Ok(match kind.as_str() {
		"C" => V::Bool(reader.get_boolean()?),
		"D" => V::Num(reader.get_float64()?),
		"F" => V::Num(reader.get_float32()?),
		"I" => V::Num(reader.get_int32()? as f64),
		"L" => V::Num(reader.get_int64()?),
		"R" => {
			let length = reader.get_uint32()? as usize;
			V::Bytes(Rc::new(reader.get_array_buffer(length)))
		}
		"S" => {
			let length = reader.get_uint32()? as usize;
			s(&reader.get_string(length)?)
		}
		"Y" => V::Num(reader.get_int16()? as f64),
		"b" | "c" | "d" | "f" | "i" | "l" => {
			let array_length = reader.get_uint32()? as usize;
			let encoding = reader.get_uint32()?;
			let compressed_length = reader.get_uint32()? as usize;
			if encoding == 0 {
				typed_array(reader, &kind, array_length)?
			} else {
				let data = unzlib(&reader.get_array_buffer(compressed_length))?;
				let mut reader2 = BinaryReader::new(&data);
				typed_array(&mut reader2, &kind, array_length)?
			}
		}
		other => return Err(format!("THREE.FBXLoader: Unknown property type {other}")),
	})
}

fn typed_array(reader: &mut BinaryReader, kind: &str, n: usize) -> Result<V, String> {
	Ok(match kind {
		"b" | "c" => arr(reader.array(n, 1, |r| r.get_boolean())?.into_iter().map(V::Bool).collect()),
		"d" => V::Nums(Rc::new(reader.array(n, 8, |r| r.get_float64())?)),
		"f" => V::Nums(Rc::new(reader.array(n, 4, |r| r.get_float32())?)),
		"i" => V::Nums(Rc::new(reader.array(n, 4, |r| r.get_int32().map(|x| x as f64))?)),
		_ => V::Nums(Rc::new(reader.array(n, 8, |r| r.get_int64())?)),
	})
}

// ------------------------------------------------------------------------------------------------ TextParser

struct TextParser {
	all_nodes: V,
	node_stack: Vec<V>,
	current_indent: usize,
}

/// `text.split(/[\r\n]+/)`: a run of line breaks is one separator (an empty piece only at either end).
fn split_lines(text: &str) -> Vec<&str> {
	let mut out = vec![];
	let mut start = 0;
	let b = text.as_bytes();
	let mut i = 0;
	while i < b.len() {
		if b[i] == b'\r' || b[i] == b'\n' {
			out.push(&text[start..i]);
			while i < b.len() && (b[i] == b'\r' || b[i] == b'\n') {
				i += 1;
			}
			start = i;
		} else {
			i += 1;
		}
	}
	out.push(&text[start..]);
	out
}

fn strip_quotes(t: &str) -> &str {
	let t = t.strip_prefix('"').unwrap_or(t);
	t.strip_suffix('"').unwrap_or(t)
}

fn is_word(b: u8) -> bool {
	b.is_ascii_alphanumeric() || b == b'_'
}

/// The text up to the first character `.` does not match (` `, ` `: the lines are already split at the
/// other line terminators).
fn dot_run(t: &str) -> &str {
	match t.find(['\u{2028}', '\u{2029}']) {
		Some(i) => &t[..i],
		None => t,
	}
}

/// `^\t{n}(\w+):` and the rest of the line after the colon.
fn word_colon(line: &str, n: usize) -> Option<(&str, &str)> {
	let b = line.as_bytes();
	if b.len() < n || !b[..n].iter().all(|c| *c == b'\t') {
		return None;
	}
	let mut i = n;
	while i < b.len() && is_word(b[i]) {
		i += 1;
	}
	if i == n || i >= b.len() || b[i] != b':' {
		return None;
	}
	Some((&line[n..i], &line[i + 1..]))
}

impl TextParser {
	fn get_prev_node(&self) -> V {
		self.current_indent.checked_sub(2).and_then(|i| self.node_stack.get(i).cloned()).unwrap_or(V::Undef)
	}
	fn get_current_node(&self) -> V {
		self.current_indent.checked_sub(1).and_then(|i| self.node_stack.get(i).cloned()).unwrap_or(V::Undef)
	}
	fn push_stack(&mut self, node: V) {
		self.node_stack.push(node);
		self.current_indent += 1;
	}
	fn pop_stack(&mut self) {
		self.node_stack.pop();
		self.current_indent = self.current_indent.saturating_sub(1);
	}

	fn parse(text: &str) -> Result<V, String> {
		let mut p = TextParser { all_nodes: new_obj(), node_stack: vec![], current_indent: 0 };
		let split = split_lines(text);
		for (i, line) in split.iter().enumerate() {
			let blank = line.trim_start_matches(js_ws);
			if blank.starts_with(';') || blank.is_empty() {
				continue;
			}
			let n = p.current_indent;
			let beginning = word_colon(line, n).and_then(|(name, rest)| dot_run(rest).rfind('{').map(|j| (name, &rest[..j])));
			let property = word_colon(line, n).and_then(|(name, rest)| rest.chars().next().filter(|c| js_ws(*c)).map(|c| (name, dot_run(&rest[c.len_utf8()..]))));
			let end = if n >= 1 {
				let b = line.as_bytes();
				b.len() >= n && b[..n - 1].iter().all(|c| *c == b'\t') && b[n - 1] == b'}'
			} else {
				line.starts_with("\t{-1}}")
			};
			if let Some((name, attrs)) = beginning {
				p.parse_node_begin(name, attrs)?;
			} else if let Some((name, value)) = property {
				p.parse_node_property(name, value, split.get(i + 1).copied())?;
			} else if end {
				p.pop_stack();
			} else if line.chars().next().is_some_and(|c| !js_ws(c) && c != '}') {
				p.parse_node_property_continued(line)?;
			}
		}
		Ok(p.all_nodes)
	}

	fn parse_node_begin(&mut self, name: &str, attrs_text: &str) -> Result<(), String> {
		let node_name = strip_quotes(js_trim(name)).to_string();
		let node_attrs: Vec<String> = attrs_text.split(',').map(|a| strip_quotes(js_trim(a)).to_string()).collect();
		let node = new_obj();
		set(&node, "name", s(&node_name))?;
		let (id, attr_name, attr_type) = parse_node_attr(&node_attrs);
		let current = self.get_current_node();
		if self.current_indent == 0 {
			set(&self.all_nodes, &node_name, node.clone())?;
		} else if has(&current, &node_name)? {
			if node_name == "PoseNode" {
				push(&get(&current, "PoseNode"), node.clone())?;
			} else if !matches!(get(&get(&current, &node_name), "id"), V::Undef) {
				// `currentNode[nodeName][currentNode[nodeName].id] = currentNode[nodeName]` sets the new empty object's
				// "undefined" key to itself: an empty object stands in for that cycle
				let fresh = new_obj();
				set(&current, &node_name, fresh.clone())?;
				set(&fresh, "undefined", new_obj())?;
			}
			if !matches!(&id, V::Str(t) if t.is_empty()) {
				set(&get(&current, &node_name), &js_string(&id), node.clone())?;
			}
		} else if let V::Num(n) = id {
			let m = new_obj();
			set(&m, &key(n), node.clone())?;
			set(&current, &node_name, m)?;
		} else if node_name != "Properties70" {
			if node_name == "PoseNode" {
				set(&current, &node_name, arr(vec![node.clone()]))?;
			} else {
				set(&current, &node_name, node.clone())?;
			}
		}
		if matches!(id, V::Num(_)) {
			set(&node, "id", id)?;
		}
		if !attr_name.is_empty() {
			set(&node, "attrName", s(&attr_name))?;
		}
		match attr_type {
			Some(t) if t.is_empty() => {}
			Some(t) => set(&node, "attrType", s(&t))?,
			None => set(&node, "attrType", V::Undef)?,
		}
		self.push_stack(node);
		Ok(())
	}

	fn parse_node_property(&mut self, name: &str, value: &str, content_line: Option<&str>) -> Result<(), String> {
		let mut prop_name = js_trim(strip_quotes(name)).to_string();
		let mut prop_value = js_trim(strip_quotes(value)).to_string();
		if prop_name == "Content" && prop_value == "," {
			let line = content_line.ok_or("Cannot read properties of undefined (reading 'replace')")?;
			let no_quotes = line.replace('"', "");
			prop_value = js_trim(no_quotes.strip_suffix(',').unwrap_or(&no_quotes)).to_string();
		}
		let current = self.get_current_node();
		let parent_name = prop(&current, "name")?;
		if matches!(&parent_name, V::Str(t) if &**t == "Properties70") {
			return self.parse_node_special_property(&prop_value);
		}
		let mut value = s(&prop_value);
		if prop_name == "C" {
			let parts: Vec<&str> = prop_value.split(',').collect();
			let from = sh_assets::parse_int(parts.get(1).copied().unwrap_or("undefined"));
			let to = sh_assets::parse_int(parts.get(2).copied().unwrap_or("undefined"));
			let rest: Vec<V> = parts.iter().skip(3).map(|e| s(js_trim(e).strip_prefix('"').unwrap_or(js_trim(e)))).collect();
			prop_name = "connections".into();
			let mut list = vec![V::Num(from), V::Num(to)];
			list.extend(rest);
			value = arr(list);
			if matches!(get(&current, &prop_name), V::Undef) {
				set(&current, &prop_name, arr(vec![]))?;
			}
		}
		if prop_name == "Node" {
			set(&current, "id", value.clone())?;
		}
		if has(&current, &prop_name)? && is_array(&get(&current, &prop_name)) {
			let pushed = push(&get(&current, &prop_name), value)?;
			set(&current, &prop_name, pushed)?;
		} else {
			set(&current, &prop_name, value)?;
		}
		if prop_name == "a" && !prop_value.ends_with(',') {
			set(&current, "a", parse_number_array(&prop_value))?;
		}
		Ok(())
	}

	fn parse_node_property_continued(&mut self, line: &str) -> Result<(), String> {
		let current = self.get_current_node();
		let joined = js_string(&prop(&current, "a")?) + line;
		set(&current, "a", s(&joined))?;
		if !line.ends_with(',') {
			set(&current, "a", parse_number_array(&joined))?;
		}
		Ok(())
	}

	fn parse_node_special_property(&mut self, prop_value: &str) -> Result<(), String> {
		let props: Vec<String> = prop_value
			.split("\",")
			.map(|p| {
				let t = js_trim(p);
				let t = t.strip_prefix('"').unwrap_or(t);
				match t.char_indices().find(|(_, c)| js_ws(*c)) {
					Some((i, c)) => format!("{}_{}", &t[..i], &t[i + c.len_utf8()..]),
					None => t.to_string(),
				}
			})
			.collect();
		let at = |i: usize| props.get(i).map(|t| s(t)).unwrap_or(V::Undef);
		let inner_name = js_string(&at(0));
		let type1 = props.get(1).cloned();
		let raw = props.get(4).cloned();
		let value = match type1.as_deref() {
			Some("int" | "enum" | "bool" | "ULongLong" | "double" | "Number" | "FieldOfView") => V::Num(sh_assets::parse_float(raw.as_deref().unwrap_or("undefined"))),
			Some("Color" | "ColorRGB" | "Vector3D" | "Lcl_Translation" | "Lcl_Rotation" | "Lcl_Scaling") => parse_number_array(raw.as_deref().ok_or("Cannot read properties of undefined (reading 'split')")?),
			_ => at(4),
		};
		let p = new_obj();
		set(&p, "type", at(1))?;
		set(&p, "type2", at(2))?;
		set(&p, "flag", at(3))?;
		set(&p, "value", value)?;
		let prev = self.get_prev_node();
		set(&prev, &inner_name, p)
	}
}

/// `parseNodeAttr(attrs)`: the id (a number, else the text), the name without its `Class::` prefix, and the type
/// (None where the JS reads `attrs[2]` past the end: undefined).
fn parse_node_attr(attrs: &[String]) -> (V, String, Option<String>) {
	let first = attrs.first().cloned().unwrap_or_default();
	let mut id = s(&first);
	if !first.is_empty() {
		let n = sh_assets::parse_int(&first);
		if !n.is_nan() {
			id = V::Num(n);
		}
	}
	let (mut name, mut kind) = (String::new(), Some(String::new()));
	if attrs.len() > 1 {
		let a = &attrs[1];
		let b = a.as_bytes();
		let mut i = 0;
		while i < b.len() && is_word(b[i]) {
			i += 1;
		}
		name = if i > 0 && a[i..].starts_with("::") { a[i + 2..].to_string() } else { a.clone() };
		kind = attrs.get(2).cloned();
	}
	(id, name, kind)
}

/// `parseNumberArray(value)`.
fn parse_number_array(value: &str) -> V {
	V::Nums(Rc::new(value.split(',').map(sh_assets::parse_float).collect()))
}

// ------------------------------------------------------------------------------------------------ format checks

/// `isFbxFormatBinary(buffer)`.
pub fn is_fbx_format_binary(buffer: &[u8]) -> bool {
	buffer.len() >= BINARY_MAGIC.len() && &buffer[..BINARY_MAGIC.len()] == BINARY_MAGIC
}

/// `isFbxFormatASCII(text)`: false when one of the characters it samples (UTF-16 positions 0, 1, 3, 6, 10, ...)
/// is the one of "Kaydara\FBX\Binary\\" it compares with.
fn is_fbx_format_ascii(text: &str) -> bool {
	const CORRECT: &[u8] = b"Kaydara\\FBX\\Binary\\\\";
	let units: Vec<u16> = text.encode_utf16().take(200).collect();
	let mut at = 0usize;
	for (i, c) in CORRECT.iter().enumerate() {
		if units.get(at) == Some(&(*c as u16)) {
			return false;
		}
		at += i + 1;
	}
	true
}

/// `getFbxVersion(text)`: the number after the first "FBXVersion: ".
fn get_fbx_version(text: &str) -> Result<f64, String> {
	let mut from = 0;
	while let Some(i) = text[from..].find("FBXVersion: ") {
		let start = from + i + "FBXVersion: ".len();
		let digits: &str = &text[start..start + text[start..].bytes().take_while(u8::is_ascii_digit).count()];
		if !digits.is_empty() {
			return Ok(sh_assets::parse_int(digits));
		}
		from = start;
	}
	Err("THREE.FBXLoader: Cannot find the version number for the file given.".into())
}

// ------------------------------------------------------------------------------------------------ three.js math

const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

fn set_position(m: &mut Mat4, v: V3) {
	m[12] = v[0];
	m[13] = v[1];
	m[14] = v[2];
}

/// `Matrix4.scale(v)`.
fn scale_m(m: &mut Mat4, v: V3) {
	for (k, f) in v.iter().enumerate() {
		for r in 0..4 {
			m[k * 4 + r] *= f;
		}
	}
}

fn copy_position(m: &mut Mat4, from: &Mat4) {
	m[12] = from[12];
	m[13] = from[13];
	m[14] = from[14];
}

fn determinant_affine(te: &Mat4) -> f64 {
	let (n11, n12, n13) = (te[0], te[4], te[8]);
	let (n21, n22, n23) = (te[1], te[5], te[9]);
	let (n31, n32, n33) = (te[2], te[6], te[10]);
	n11 * (n22 * n33 - n23 * n32) - n12 * (n21 * n33 - n23 * n31) + n13 * (n21 * n32 - n22 * n31)
}

fn length(v: V3) -> f64 {
	(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// `Matrix4.extractRotation(m)`.
fn extract_rotation(m: &Mat4) -> Mat4 {
	if determinant_affine(m) == 0.0 {
		return IDENTITY4;
	}
	let sx = 1.0 / length([m[0], m[1], m[2]]);
	let sy = 1.0 / length([m[4], m[5], m[6]]);
	let sz = 1.0 / length([m[8], m[9], m[10]]);
	[m[0] * sx, m[1] * sx, m[2] * sx, 0.0, m[4] * sy, m[5] * sy, m[6] * sy, 0.0, m[8] * sz, m[9] * sz, m[10] * sz, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// `Vector3.setFromMatrixScale(m)`.
fn matrix_scale(m: &Mat4) -> V3 {
	[length([m[0], m[1], m[2]]), length([m[4], m[5], m[6]]), length([m[8], m[9], m[10]])]
}

/// `Matrix4.makeRotationFromEuler(euler)` (an unknown order leaves the rotation part as it was: the identity).
fn make_rotation_from_euler(x: f64, y: f64, z: f64, order: &str) -> Mat4 {
	let mut te = IDENTITY4;
	let (a, b) = (cc_doc::math::cos(x), cc_doc::math::sin(x));
	let (c, d) = (cc_doc::math::cos(y), cc_doc::math::sin(y));
	let (e, f) = (cc_doc::math::cos(z), cc_doc::math::sin(z));
	match order {
		"XYZ" => {
			let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
			te[0] = c * e;
			te[4] = -c * f;
			te[8] = d;
			te[1] = af + be * d;
			te[5] = ae - bf * d;
			te[9] = -b * c;
			te[2] = bf - ae * d;
			te[6] = be + af * d;
			te[10] = a * c;
		}
		"YXZ" => {
			let (ce, cf, de, df) = (c * e, c * f, d * e, d * f);
			te[0] = ce + df * b;
			te[4] = de * b - cf;
			te[8] = a * d;
			te[1] = a * f;
			te[5] = a * e;
			te[9] = -b;
			te[2] = cf * b - de;
			te[6] = df + ce * b;
			te[10] = a * c;
		}
		"ZXY" => {
			let (ce, cf, de, df) = (c * e, c * f, d * e, d * f);
			te[0] = ce - df * b;
			te[4] = -a * f;
			te[8] = de + cf * b;
			te[1] = cf + de * b;
			te[5] = a * e;
			te[9] = df - ce * b;
			te[2] = -a * d;
			te[6] = b;
			te[10] = a * c;
		}
		"ZYX" => {
			let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
			te[0] = c * e;
			te[4] = be * d - af;
			te[8] = ae * d + bf;
			te[1] = c * f;
			te[5] = bf * d + ae;
			te[9] = af * d - be;
			te[2] = -d;
			te[6] = b * c;
			te[10] = a * c;
		}
		"YZX" => {
			let (ac, ad, bc, bd) = (a * c, a * d, b * c, b * d);
			te[0] = c * e;
			te[4] = bd - ac * f;
			te[8] = bc * f + ad;
			te[1] = f;
			te[5] = a * e;
			te[9] = -b * e;
			te[2] = -d * e;
			te[6] = ad * f + bc;
			te[10] = ac - bd * f;
		}
		"XZY" => {
			let (ac, ad, bc, bd) = (a * c, a * d, b * c, b * d);
			te[0] = c * e;
			te[4] = -f;
			te[8] = d * e;
			te[1] = ac * f + bd;
			te[5] = a * e;
			te[9] = ad * f - bc;
			te[2] = bc * f - ad;
			te[6] = b * e;
			te[10] = bd * f + ac;
		}
		_ => {}
	}
	te
}

/// `Quaternion.setFromEuler` for the order "XYZ".
fn quaternion_from_euler_xyz(x: f64, y: f64, z: f64) -> Q {
	let (c1, c2, c3) = (cc_doc::math::cos(x / 2.0), cc_doc::math::cos(y / 2.0), cc_doc::math::cos(z / 2.0));
	let (s1, s2, s3) = (cc_doc::math::sin(x / 2.0), cc_doc::math::sin(y / 2.0), cc_doc::math::sin(z / 2.0));
	[s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3]
}

/// `Matrix4.lookAt(eye, target, up)`: the rotation part (the rest is not read here).
fn look_at_matrix(eye: V3, target: V3, up: V3) -> Mat4 {
	let mut z = [eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]];
	if z[0] * z[0] + z[1] * z[1] + z[2] * z[2] == 0.0 {
		z[2] = 1.0;
	}
	z = crate::buffer::normalize(z);
	let mut x = crate::buffer::cross(up, z);
	if x[0] * x[0] + x[1] * x[1] + x[2] * x[2] == 0.0 {
		if up[2].abs() == 1.0 {
			z[0] += 0.0001;
		} else {
			z[2] += 0.0001;
		}
		z = crate::buffer::normalize(z);
		x = crate::buffer::cross(up, z);
	}
	x = crate::buffer::normalize(x);
	let y = crate::buffer::cross(z, x);
	let mut te = IDENTITY4;
	te[0] = x[0];
	te[4] = y[0];
	te[8] = z[0];
	te[1] = x[1];
	te[5] = y[1];
	te[9] = z[1];
	te[2] = x[2];
	te[6] = y[2];
	te[10] = z[2];
	te
}

/// `getEulerOrder(order)`: three's intrinsic order for the FBX extrinsic one (None where the JS answers undefined).
fn get_euler_order(order: &V) -> Option<&'static str> {
	const ENUMS: [&str; 6] = ["ZYX", "YZX", "XZY", "ZXY", "YXZ", "XYZ"];
	let order = if truthy(order) { order.clone() } else { V::Num(0.0) };
	if matches!(order, V::Num(n) if n == 6.0) {
		return Some(ENUMS[0]);
	}
	array_index(&js_string(&order)).and_then(|i| ENUMS.get(i as usize).copied())
}

/// `transformData` of a model (or of a geometry's geometric transform).
#[derive(Clone, Default)]
struct TransformData {
	inherit_type: Option<f64>,
	euler_order: Option<&'static str>,
	translation: Option<V>,
	pre_rotation: Option<V>,
	rotation: Option<V>,
	post_rotation: Option<V>,
	scale: Option<V>,
	scaling_offset: Option<V>,
	scaling_pivot: Option<V>,
	rotation_offset: Option<V>,
	rotation_pivot: Option<V>,
	parent_matrix: Option<Mat4>,
	parent_matrix_world: Option<Mat4>,
}

fn vec_of(v: &V) -> V3 {
	[num_at(v, 0), num_at(v, 1), num_at(v, 2)]
}

/// `array.map(MathUtils.degToRad)` then the Euler's matrix.
fn euler_matrix(v: &V, order: &str) -> Result<Mat4, String> {
	if !is_array(v) {
		return Err(format!("{}.map is not a function", js_string(v)));
	}
	let r = vec_of(v);
	Ok(make_rotation_from_euler(r[0] * DEG2RAD, r[1] * DEG2RAD, r[2] * DEG2RAD, order))
}

/// `generateTransform(transformData)`.
fn generate_transform(td: &TransformData) -> Result<Mat4, String> {
	fn given(v: &Option<V>) -> Option<&V> {
		v.as_ref().filter(|x| truthy(x))
	}
	let mut l_translation = IDENTITY4;
	let mut l_pre_rotation = IDENTITY4;
	let mut l_rotation = IDENTITY4;
	let mut l_post_rotation = IDENTITY4;
	let mut l_scaling = IDENTITY4;
	let mut l_scaling_pivot = IDENTITY4;
	let mut l_scaling_offset = IDENTITY4;
	let mut l_rotation_offset = IDENTITY4;
	let mut l_rotation_pivot = IDENTITY4;
	let mut l_parent_gx = IDENTITY4;
	let mut l_parent_lx = IDENTITY4;
	let mut l_global_t = IDENTITY4;
	let inherit_type = td.inherit_type.filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0);
	if let Some(v) = given(&td.translation) {
		set_position(&mut l_translation, vec_of(v));
	}
	let default_order = "ZYX";
	if let Some(v) = given(&td.pre_rotation) {
		l_pre_rotation = euler_matrix(v, default_order)?;
	}
	if let Some(v) = given(&td.rotation) {
		l_rotation = euler_matrix(v, td.euler_order.unwrap_or(default_order))?;
	}
	if let Some(v) = given(&td.post_rotation) {
		l_post_rotation = mat4_invert(&euler_matrix(v, default_order)?);
	}
	if let Some(v) = given(&td.scale) {
		scale_m(&mut l_scaling, vec_of(v));
	}
	if let Some(v) = given(&td.scaling_offset) {
		set_position(&mut l_scaling_offset, vec_of(v));
	}
	if let Some(v) = given(&td.scaling_pivot) {
		set_position(&mut l_scaling_pivot, vec_of(v));
	}
	if let Some(v) = given(&td.rotation_offset) {
		set_position(&mut l_rotation_offset, vec_of(v));
	}
	if let Some(v) = given(&td.rotation_pivot) {
		set_position(&mut l_rotation_pivot, vec_of(v));
	}
	if let Some(w) = td.parent_matrix_world {
		l_parent_lx = td.parent_matrix.unwrap_or(IDENTITY4);
		l_parent_gx = w;
	}
	let l_lrm = mat4_multiply(&mat4_multiply(&l_pre_rotation, &l_rotation), &l_post_rotation);
	let l_parent_grm = extract_rotation(&l_parent_gx);
	let mut l_parent_tm = IDENTITY4;
	copy_position(&mut l_parent_tm, &l_parent_gx);
	let l_parent_grsm = mat4_multiply(&mat4_invert(&l_parent_tm), &l_parent_gx);
	let l_parent_gsm = mat4_multiply(&mat4_invert(&l_parent_grm), &l_parent_grsm);
	let l_lsm = l_scaling;
	let l_global_rs = if inherit_type == 0.0 {
		mat4_multiply(&mat4_multiply(&mat4_multiply(&l_parent_grm, &l_lrm), &l_parent_gsm), &l_lsm)
	} else if inherit_type == 1.0 {
		mat4_multiply(&mat4_multiply(&mat4_multiply(&l_parent_grm, &l_parent_gsm), &l_lrm), &l_lsm)
	} else {
		let mut l_parent_lsm = IDENTITY4;
		scale_m(&mut l_parent_lsm, matrix_scale(&l_parent_lx));
		let l_parent_lsm_inv = mat4_invert(&l_parent_lsm);
		let l_parent_gsm_no_local = mat4_multiply(&l_parent_gsm, &l_parent_lsm_inv);
		mat4_multiply(&mat4_multiply(&mat4_multiply(&l_parent_grm, &l_lrm), &l_parent_gsm_no_local), &l_lsm)
	};
	let l_rotation_pivot_inv = mat4_invert(&l_rotation_pivot);
	let l_scaling_pivot_inv = mat4_invert(&l_scaling_pivot);
	let mut l_transform = l_translation;
	for m in [&l_rotation_offset, &l_rotation_pivot, &l_pre_rotation, &l_rotation, &l_post_rotation, &l_rotation_pivot_inv, &l_scaling_offset, &l_scaling_pivot, &l_scaling, &l_scaling_pivot_inv] {
		l_transform = mat4_multiply(&l_transform, m);
	}
	let mut l_local_t = IDENTITY4;
	copy_position(&mut l_local_t, &l_transform);
	let l_global_translation = mat4_multiply(&l_parent_gx, &l_local_t);
	copy_position(&mut l_global_t, &l_global_translation);
	let l_transform = mat4_multiply(&l_global_t, &l_global_rs);
	Ok(mat4_multiply(&mat4_invert(&l_parent_gx), &l_transform))
}

// ------------------------------------------------------------------------------------------------ the scene graph

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OKind {
	Group,
	Object3D,
	Bone,
	Mesh,
	SkinnedMesh,
	Line,
	Camera,
	PointLight,
	DirectionalLight,
	SpotLight,
	AmbientLight,
}

/// An `Object3D` of the tree the loader builds.
#[derive(Clone)]
struct O {
	kind: OKind,
	name: String,
	id: Option<f64>,
	position: V3,
	quaternion: Q,
	scale: V3,
	matrix: Mat4,
	world: Mat4,
	parent: Option<usize>,
	children: Vec<usize>,
	transform_data: Option<TransformData>,
	geometry: Option<usize>,
	materials: Vec<usize>,
	/// A light's `target` (DirectionalLight, SpotLight).
	target: Option<usize>,
	skin: Option<BoundSkin>,
}

#[derive(Clone)]
struct BoundSkin {
	bones: Vec<Option<usize>>,
	inverses: Vec<Mat4>,
	bind_matrix: Mat4,
}

impl O {
	fn new(kind: OKind) -> O {
		O { kind, name: String::new(), id: None, position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], matrix: IDENTITY4, world: IDENTITY4, parent: None, children: vec![], transform_data: None, geometry: None, materials: vec![], target: None, skin: None }
	}
	fn is_light(&self) -> bool {
		matches!(self.kind, OKind::PointLight | OKind::DirectionalLight | OKind::SpotLight | OKind::AmbientLight)
	}
}

/// A `BufferGeometry` the geometry parser makes (shared by every mesh that uses it, as in the JS).
#[derive(Clone, Default)]
struct Geo {
	positions: Vec<V3>,
	normals: Vec<V3>,
	uvs: Vec<Vec<[f64; 2]>>,
	colors: Vec<V3>,
	skin_index: Vec<[u32; 4]>,
	skin_weight: Vec<[f64; 4]>,
	attributes: Vec<&'static str>,
	/// (start, count, materialIndex): None is an undefined index.
	groups: Vec<(u32, u32, Option<f64>)>,
	morph: Vec<Vec<V3>>,
	morph_relative: bool,
	/// `geometry.FBX_Deformer`: the skeleton it is skinned with (an index into the skeletons).
	deformer: Option<usize>,
}

/// A material of the tree: three's class and the fields the kernel draws with.
#[derive(Clone)]
struct Mat {
	kind: &'static str,
	name: String,
	color: V3,
	emissive: V3,
	emissive_intensity: f64,
	opacity: f64,
	transparent: bool,
	map: Option<usize>,
	vertex_colors: bool,
}

impl Mat {
	fn phong(kind: &'static str) -> Mat {
		Mat { kind, name: String::new(), color: [1.0; 3], emissive: [0.0; 3], emissive_intensity: 1.0, opacity: 1.0, transparent: false, map: None, vertex_colors: false }
	}
}

/// `Color.setHex(hex)` in sRGB, to three's working (linear) space.
fn hex_color(hex: u32) -> V3 {
	[srgb_to_linear(((hex >> 16) & 255) as f64 / 255.0), srgb_to_linear(((hex >> 8) & 255) as f64 / 255.0), srgb_to_linear((hex & 255) as f64 / 255.0)]
}

/// `ColorManagement.colorSpaceToWorking(new Color().fromArray(v), SRGBColorSpace)`.
fn color_of(v: &V) -> Result<V3, String> {
	prop(v, "0")?;
	let c = vec_of(v);
	Ok([srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2])])
}

struct RawBone {
	id: f64,
	indices: Rc<Vec<f64>>,
	weights: Rc<Vec<f64>>,
	transform_link: Mat4,
}

struct Skeleton {
	id: String,
	raw_bones: Vec<RawBone>,
	bones: Vec<Option<usize>>,
}

struct RawMorphTarget {
	geo_id: f64,
}

struct MorphTarget {
	raw_targets: Option<Vec<RawMorphTarget>>,
}

#[derive(Clone)]
struct Rel {
	id: f64,
	relationship: Option<String>,
}

#[derive(Default)]
struct Conn {
	parents: Vec<Rel>,
	children: Vec<Rel>,
}

/// A picture of the file: one embedded in it (an index into the model's images) or the name of one outside it.
#[derive(Clone)]
enum ImageRef {
	Blob(usize),
	/// A file outside the model (the JS keeps its name): not read here.
	Outside,
}

/// One `getData` source: a layer element's buffer, its indices and how it maps.
struct Info {
	data_size: usize,
	buffer: Rc<Vec<f64>>,
	indices: Rc<Vec<f64>>,
	mapping_type: V,
	reference_type: V,
}

struct GeoInfo {
	vertex_positions: Rc<Vec<f64>>,
	base_vertex_positions: Option<Rc<Vec<f64>>>,
	vertex_indices: Rc<Vec<f64>>,
	color: Option<Info>,
	material: Option<Info>,
	normal: Option<Info>,
	uv: Option<Vec<Info>>,
	/// vertex index -> (bone, weight), with the skeleton the geometry is skinned with.
	weight_table: HashMap<u64, Vec<(usize, f64)>>,
	skinned: bool,
}

#[derive(Default)]
struct Buffers {
	vertex: Vec<f64>,
	normal: Vec<f64>,
	colors: Vec<f64>,
	uvs: Vec<Vec<f64>>,
	material_index: Vec<f64>,
	vertex_weights: Vec<f64>,
	weights_indices: Vec<f64>,
}

/// The loader's state while it builds one file (`fbxTree`, `connections`, `sceneGraph` and the parsers' maps).
struct Loader {
	tree: V,
	objects: V,
	connections: HashMap<u64, Conn>,
	objs: Vec<O>,
	geos: Vec<Geo>,
	mats: Vec<Mat>,
	textures: Vec<Texture>,
	images: Vec<Image>,
	skeletons: Vec<Skeleton>,
	/// `getData`'s shared output array (a stale value stays where the JS leaves it).
	data_array: Vec<f64>,
}

fn f32r(x: f64) -> f64 {
	x as f32 as f64
}

fn rel_of(v: &V) -> Option<String> {
	match v {
		V::Undef => None,
		other => Some(js_string(other)),
	}
}

impl Loader {
	fn conn(&self, id: f64) -> Result<&Conn, String> {
		self.connections.get(&map_key(id)).ok_or_else(|| format!("Cannot read properties of undefined (connections of {})", num_str(id)))
	}

	fn object_map(&self, name: &str) -> V {
		get(&self.objects, name)
	}

	// -------------------------------------------------------------------------------------------- FBXTreeParser

	/// `parseConnections()`.
	fn parse_connections(&mut self) -> Result<(), String> {
		if has(&self.tree, "Connections")? {
			let raw = prop(&prop(&self.tree, "Connections")?, "connections")?;
			for c in items(&raw)? {
				let from = to_number(&get(&c, "0"));
				let to = to_number(&get(&c, "1"));
				let relationship = rel_of(&get(&c, "2"));
				self.connections.entry(map_key(from)).or_default().parents.push(Rel { id: to, relationship: relationship.clone() });
				self.connections.entry(map_key(to)).or_default().children.push(Rel { id: from, relationship });
			}
		}
		Ok(())
	}

	/// `parseImages()`: id -> the embedded picture or the outside file's name.
	fn parse_images(&mut self) -> Result<HashMap<u64, Option<ImageRef>>, String> {
		let mut names: Vec<(f64, V)> = vec![];
		let mut blobs: HashMap<String, Option<usize>> = HashMap::new();
		if has(&self.objects, "Video")? {
			let video_nodes = self.object_map("Video");
			let keys = match &video_nodes {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				let video_node = get(&video_nodes, &node_id);
				let id = sh_assets::parse_int(&node_id);
				let relative = prop(&video_node, "RelativeFilename")?;
				let file_name = if truthy(&relative) { relative } else { get(&video_node, "Filename") };
				names.push((id, file_name.clone()));
				if has(&video_node, "Content")? {
					let content = get(&video_node, "Content");
					let usable = matches!(&content, V::Bytes(b) if !b.is_empty()) || matches!(&content, V::Str(t) if !t.is_empty());
					if usable {
						let image = self.parse_image(&video_node, &file_name, &content)?;
						blobs.insert(js_string(&file_name), image);
					}
				}
			}
		}
		// `for (const id in images)`: integer keys ascending, then the others; `images[id]` is set by key
		let mut images: HashMap<u64, Option<ImageRef>> = HashMap::new();
		let mut by_key: Vec<(String, f64, V)> = vec![];
		for (id, name) in names {
			let k = key(id);
			match by_key.iter_mut().find(|(kk, _, _)| *kk == k) {
				Some(e) => e.2 = name,
				None => by_key.push((k, id, name)),
			}
		}
		for (_, id, file_name) in by_key {
			let image = match blobs.get(&js_string(&file_name)).copied().flatten() {
				Some(i) => ImageRef::Blob(i),
				None => match &file_name {
					V::Str(_) => ImageRef::Outside,
					other => return Err(format!("{}.split is not a function", js_string(other))),
				},
			};
			images.insert(map_key(id), Some(image));
		}
		Ok(images)
	}

	/// `parseImage(videoNode)`: the embedded picture (None for a type the loader does not take).
	fn parse_image(&mut self, _video_node: &V, file_name: &V, content: &V) -> Result<Option<usize>, String> {
		let V::Str(name) = file_name else { return Err(format!("{}.slice is not a function", js_string(file_name))) };
		let extension = name.rsplit_once('.').map_or(&**name, |(_, e)| e).to_lowercase();
		let mime = match extension.as_str() {
			"bmp" => "image/bmp",
			"jpg" | "jpeg" => "image/jpeg",
			"png" => "image/png",
			"tif" => "image/tiff",
			"tga" => "image/tga",
			"webp" => "image/webp",
			_ => return Ok(None),
		};
		let bytes = match content {
			V::Str(t) => sh_assets::base64(t).unwrap_or_default(),
			V::Bytes(b) => b.to_vec(),
			_ => vec![],
		};
		self.images.push(Image { mime: mime.to_string(), bytes });
		Ok(Some(self.images.len() - 1))
	}

	/// `parseTextures(images)`: texture id -> its index in the model's textures.
	fn parse_textures(&mut self, images: &HashMap<u64, Option<ImageRef>>) -> Result<HashMap<u64, usize>, String> {
		let mut map = HashMap::new();
		if has(&self.objects, "Texture")? {
			let nodes = self.object_map("Texture");
			let keys = match &nodes {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				let texture = self.parse_texture(&get(&nodes, &node_id), images)?;
				self.textures.push(texture);
				map.insert(map_key(sh_assets::parse_int(&node_id)), self.textures.len() - 1);
			}
		}
		Ok(map)
	}

	/// `parseTexture(textureNode, images)`: wrap 1000 repeat / 1001 clamp; filters three's defaults (linear,
	/// linear mipmap linear). `image` is `usize::MAX` where the picture is not in the file.
	fn parse_texture(&self, node: &V, images: &HashMap<u64, Option<ImageRef>>) -> Result<Texture, String> {
		let image = self.load_texture(node, images)?;
		let wrap = |k: &str| -> Result<u32, String> {
			let w = prop(node, k)?;
			let value = if matches!(w, V::Undef) { V::Num(0.0) } else { get(&w, "value") };
			Ok(if matches!(value, V::Num(n) if n == 0.0) { 1000 } else { 1001 })
		};
		let mut texture = Texture { image: image.unwrap_or(usize::MAX), wrap_s: wrap("WrapModeU")?, wrap_t: wrap("WrapModeV")?, mag_filter: 1006, min_filter: 1008, repeat: [1.0, 1.0], offset: [0.0, 0.0] };
		if has(node, "Scaling")? {
			let values = prop(&get(node, "Scaling"), "value")?;
			prop(&values, "0")?;
			texture.repeat = [num_at(&values, 0), num_at(&values, 1)];
		}
		if has(node, "Translation")? {
			let values = prop(&get(node, "Translation"), "value")?;
			prop(&values, "0")?;
			texture.offset = [num_at(&values, 0), num_at(&values, 1)];
		}
		Ok(texture)
	}

	/// `loadTexture(textureNode, images)`: the embedded picture's index, or None (a placeholder texture or a
	/// picture outside the file).
	fn load_texture(&self, node: &V, images: &HashMap<u64, Option<ImageRef>>) -> Result<Option<usize>, String> {
		match prop(node, "FileName")? {
			V::Str(_) => {}
			other => return Err(format!("{}.split is not a function", js_string(&other))),
		}
		let children = &self.conn(to_number(&get(node, "id")))?.children;
		let file = children.first().and_then(|c| images.get(&map_key(c.id)).cloned().flatten());
		Ok(match file {
			Some(ImageRef::Blob(i)) => Some(i),
			_ => None,
		})
	}

	/// `parseMaterials(textureMap)`: material id -> its index.
	fn parse_materials(&mut self, texture_map: &HashMap<u64, usize>) -> Result<HashMap<u64, usize>, String> {
		let mut map = HashMap::new();
		if has(&self.objects, "Material")? {
			let nodes = self.object_map("Material");
			let keys = match &nodes {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				if let Some(m) = self.parse_material(&get(&nodes, &node_id), texture_map)? {
					self.mats.push(m);
					map.insert(map_key(sh_assets::parse_int(&node_id)), self.mats.len() - 1);
				}
			}
		}
		Ok(map)
	}

	/// `parseMaterial(materialNode, textureMap)`: None for a material no connection names.
	fn parse_material(&self, node: &V, texture_map: &HashMap<u64, usize>) -> Result<Option<Mat>, String> {
		let id = prop(node, "id")?;
		let name = get(node, "attrName");
		let mut kind = get(node, "ShadingModel");
		if matches!(kind, V::Obj(_) | V::Arr(_) | V::Nums(_) | V::Bytes(_)) {
			kind = get(&kind, "value");
		}
		let id = match id {
			V::Undef => return Ok(None),
			other => to_number(&other),
		};
		if !self.connections.contains_key(&map_key(id)) {
			return Ok(None);
		}
		let mut m = self.parse_parameters(node, texture_map, id)?;
		let V::Str(kind) = kind else { return Err(format!("{}.toLowerCase is not a function", js_string(&kind))) };
		m.kind = match kind.to_lowercase().as_str() {
			"lambert" => "MeshLambertMaterial",
			_ => "MeshPhongMaterial",
		};
		m.name = if matches!(name, V::Undef) { String::new() } else { js_string(&name) };
		Ok(Some(m))
	}

	/// `parseParameters(materialNode, textureMap, ID)` and `material.setValues(parameters)` on a new material.
	fn parse_parameters(&self, node: &V, texture_map: &HashMap<u64, usize>, id: f64) -> Result<Mat, String> {
		let mut m = Mat::phong("MeshPhongMaterial");
		let p = |k: &str| get(node, k);
		let color_type = |v: &V| matches!(get(v, "type"), V::Str(t) if &*t == "Color" || &*t == "ColorRGB");
		if truthy(&p("Diffuse")) {
			m.color = color_of(&get(&p("Diffuse"), "value"))?;
		} else if truthy(&p("DiffuseColor")) && color_type(&p("DiffuseColor")) {
			m.color = color_of(&get(&p("DiffuseColor"), "value"))?;
		}
		if truthy(&p("Emissive")) {
			m.emissive = color_of(&get(&p("Emissive"), "value"))?;
		} else if truthy(&p("EmissiveColor")) && color_type(&p("EmissiveColor")) {
			m.emissive = color_of(&get(&p("EmissiveColor"), "value"))?;
		}
		if truthy(&p("EmissiveFactor")) {
			m.emissive_intensity = parse_float_v(&get(&p("EmissiveFactor"), "value"));
		}
		let mut opacity = 1.0 - if truthy(&p("TransparencyFactor")) { parse_float_v(&get(&p("TransparencyFactor"), "value")) } else { 0.0 };
		if opacity == 1.0 || opacity == 0.0 {
			opacity = if truthy(&p("Opacity")) { parse_float_v(&get(&p("Opacity"), "value")) } else { 1.0 };
		}
		m.opacity = opacity;
		if opacity < 1.0 {
			m.transparent = true;
		}
		for child in &self.conn(id)?.children {
			match child.relationship.as_deref().unwrap_or("undefined") {
				"DiffuseColor" | "Maya|TEX_color_map" => {
					if let Some(t) = self.get_texture(texture_map, child.id)? {
						m.map = Some(t);
					}
				}
				"TransparentColor" | "TransparencyFactor" => {
					self.get_texture(texture_map, child.id)?;
					m.transparent = true;
				}
				"Bump" | "Maya|TEX_ao_map" | "DisplacementColor" | "EmissiveColor" | "NormalMap" | "Maya|TEX_normal_map" | "ReflectionColor" | "SpecularColor" => {
					self.get_texture(texture_map, child.id)?;
				}
				_ => {}
			}
		}
		Ok(m)
	}

	/// `getTexture(textureMap, id)`: a layered texture's first layer.
	fn get_texture(&self, texture_map: &HashMap<u64, usize>, id: f64) -> Result<Option<usize>, String> {
		let mut id = id;
		if has(&self.objects, "LayeredTexture")? && has(&self.object_map("LayeredTexture"), &key(id))? {
			id = self.conn(id)?.children.first().ok_or("Cannot read properties of undefined (reading 'ID')")?.id;
		}
		Ok(texture_map.get(&map_key(id)).copied())
	}

	/// `parseDeformers()`: the skins (as skeletons) and the blend shapes, each by the deformer's id key.
	fn parse_deformers(&mut self) -> Result<Vec<(String, MorphTarget)>, String> {
		let mut morph_targets = vec![];
		if has(&self.objects, "Deformer")? {
			let deformer_nodes = self.object_map("Deformer");
			let keys = match &deformer_nodes {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				let deformer_node = get(&deformer_nodes, &node_id);
				let attr_type = prop(&deformer_node, "attrType")?;
				let id = sh_assets::parse_int(&node_id);
				let relationships = self.connections.get(&map_key(id));
				if matches!(&attr_type, V::Str(t) if &**t == "Skin") {
					let relationships = relationships.ok_or("Cannot read properties of undefined (reading 'children')")?;
					let raw_bones = self.parse_skeleton(relationships, &deformer_nodes)?;
					relationships.parents.first().ok_or("Cannot read properties of undefined (reading 'ID')")?;
					self.skeletons.push(Skeleton { id: node_id.to_string(), raw_bones, bones: vec![] });
				} else if matches!(&attr_type, V::Str(t) if &**t == "BlendShape") {
					let relationships = relationships.ok_or("Cannot read properties of undefined (reading 'children')")?;
					let raw_targets = self.parse_morph_targets(relationships, &deformer_nodes)?;
					morph_targets.push((node_id.to_string(), MorphTarget { raw_targets }));
				}
			}
		}
		Ok(morph_targets)
	}

	/// `parseSkeleton(relationships, deformerNodes)`: the clusters' bones.
	fn parse_skeleton(&self, relationships: &Conn, deformer_nodes: &V) -> Result<Vec<RawBone>, String> {
		let mut raw_bones = vec![];
		for child in &relationships.children {
			let bone_node = get(deformer_nodes, &key(child.id));
			if !matches!(prop(&bone_node, "attrType")?, V::Str(t) if &*t == "Cluster") {
				continue;
			}
			let link = nums(&prop(&prop(&bone_node, "TransformLink")?, "a")?)?;
			let mut transform_link = IDENTITY4;
			for (k, e) in transform_link.iter_mut().enumerate() {
				*e = link.get(k).copied().unwrap_or(f64::NAN);
			}
			let (mut indices, mut weights) = (Rc::new(vec![]), Rc::new(vec![]));
			if has(&bone_node, "Indexes")? {
				indices = nums(&prop(&get(&bone_node, "Indexes"), "a")?)?;
				weights = nums(&prop(&prop(&bone_node, "Weights")?, "a")?)?;
			}
			raw_bones.push(RawBone { id: child.id, indices, weights, transform_link });
		}
		Ok(raw_bones)
	}

	/// `parseMorphTargets(relationships, deformerNodes)`: None where the JS returns from the middle (a child that is
	/// not a blend shape channel).
	fn parse_morph_targets(&self, relationships: &Conn, deformer_nodes: &V) -> Result<Option<Vec<RawMorphTarget>>, String> {
		let mut raw = vec![];
		for child in &relationships.children {
			let node = get(deformer_nodes, &key(child.id));
			prop(&node, "attrName")?;
			prop(&prop(&node, "FullWeights")?, "a")?;
			if !matches!(get(&node, "attrType"), V::Str(t) if &*t == "BlendShapeChannel") {
				return Ok(None);
			}
			let geo = self.conn(child.id)?.children.iter().find(|c| c.relationship.is_none()).ok_or("Cannot read properties of undefined (reading 'ID')")?.id;
			raw.push(RawMorphTarget { geo_id: geo });
		}
		Ok(Some(raw))
	}

	fn skeleton_by_key(&self, id: f64) -> Option<usize> {
		let k = key(id);
		self.skeletons.iter().position(|s| s.id == k)
	}

	// -------------------------------------------------------------------------------------------- GeometryParser

	/// `GeometryParser.parse(deformers)`: geometry id -> the geometry (None where the JS stores undefined).
	fn parse_geometries(&mut self, morphs: &[(String, MorphTarget)]) -> Result<Vec<(u64, Option<usize>)>, String> {
		let mut map: Vec<(u64, Option<usize>)> = vec![];
		if has(&self.objects, "Geometry")? {
			let geo_nodes = self.object_map("Geometry");
			let keys = match &geo_nodes {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				let id = sh_assets::parse_int(&node_id);
				let geo = self.parse_geometry(id, &get(&geo_nodes, &node_id), morphs)?;
				let k = map_key(id);
				match map.iter_mut().find(|(kk, _)| *kk == k) {
					Some(e) => e.1 = geo,
					None => map.push((k, geo)),
				}
			}
		}
		Ok(map)
	}

	fn parse_geometry(&mut self, id: f64, geo_node: &V, morphs: &[(String, MorphTarget)]) -> Result<Option<usize>, String> {
		match prop(geo_node, "attrType")? {
			V::Str(t) if &*t == "Mesh" => self.parse_mesh_geometry(id, geo_node, morphs),
			V::Str(t) if &*t == "NurbsCurve" => self.parse_nurbs_geometry(geo_node).map(Some),
			_ => Ok(None),
		}
	}

	/// `parseMeshGeometry(relationships, geoNode, deformers)`.
	fn parse_mesh_geometry(&mut self, id: f64, geo_node: &V, morphs: &[(String, MorphTarget)]) -> Result<Option<usize>, String> {
		let relationships = self.conn(id)?;
		let model_nodes: Vec<V> = relationships.parents.iter().map(|p| get(&self.object_map("Model"), &key(p.id))).collect();
		if model_nodes.is_empty() {
			return Ok(None);
		}
		let mut skeleton = None;
		for child in &relationships.children {
			if let Some(s) = self.skeleton_by_key(child.id) {
				skeleton = Some(s);
			}
		}
		let mut morph_targets = vec![];
		for child in &relationships.children {
			if let Some(i) = morphs.iter().position(|(k, _)| *k == key(child.id)) {
				morph_targets.push(i);
			}
		}
		let model_node = &model_nodes[0];
		let mut td = TransformData::default();
		if has(model_node, "RotationOrder")? {
			td.euler_order = get_euler_order(&get(&get(model_node, "RotationOrder"), "value"));
		}
		if has(model_node, "InheritType")? {
			td.inherit_type = Some(parse_int_v(&get(&get(model_node, "InheritType"), "value")));
		}
		if has(model_node, "GeometricTranslation")? {
			td.translation = Some(get(&get(model_node, "GeometricTranslation"), "value"));
		}
		if has(model_node, "GeometricRotation")? {
			td.rotation = Some(get(&get(model_node, "GeometricRotation"), "value"));
		}
		if has(model_node, "GeometricScaling")? {
			td.scale = Some(get(&get(model_node, "GeometricScaling"), "value"));
		}
		let transform = generate_transform(&td)?;
		self.gen_geometry(geo_node, skeleton, &morph_targets, morphs, &transform).map(Some)
	}

	/// `genGeometry(geoNode, skeleton, morphTargets, preTransform)`.
	fn gen_geometry(&mut self, geo_node: &V, skeleton: Option<usize>, morph_targets: &[usize], morphs: &[(String, MorphTarget)], pre_transform: &Mat4) -> Result<usize, String> {
		let geo_info = self.parse_geo_node(geo_node, skeleton)?;
		let buffers = self.gen_buffers(&geo_info)?;
		let mut geo = Geo::default();
		geo.positions = buffers.vertex.chunks_exact(3).map(|c| apply_f32(pre_transform, [c[0], c[1], c[2]])).collect();
		geo.attributes.push("position");
		if !buffers.colors.is_empty() {
			geo.colors = buffers.colors.chunks_exact(3).map(|c| [f32r(c[0]), f32r(c[1]), f32r(c[2])]).collect();
			geo.attributes.push("color");
		}
		if let Some(s) = skeleton {
			geo.skin_index = buffers.weights_indices.chunks_exact(4).map(|c| [to_uint16(c[0]), to_uint16(c[1]), to_uint16(c[2]), to_uint16(c[3])]).collect();
			geo.skin_weight = buffers.vertex_weights.chunks_exact(4).map(|c| [f32r(c[0]), f32r(c[1]), f32r(c[2]), f32r(c[3])]).collect();
			geo.attributes.push("skinIndex");
			geo.attributes.push("skinWeight");
			geo.deformer = Some(s);
		}
		if !buffers.normal.is_empty() {
			let nm = normal_matrix(pre_transform);
			geo.normals = buffers.normal.chunks_exact(3).map(|c| {
				let v = [f32r(c[0]), f32r(c[1]), f32r(c[2])];
				let n = crate::buffer::normalize(apply_mat3(&nm, v));
				[f32r(n[0]), f32r(n[1]), f32r(n[2])]
			}).collect();
			geo.attributes.push("normal");
		}
		for (i, uv) in buffers.uvs.iter().enumerate() {
			geo.uvs.push(uv.chunks_exact(2).map(|c| [f32r(c[0]), f32r(c[1])]).collect());
			geo.attributes.push(match i {
				0 => "uv",
				1 => "uv1",
				2 => "uv2",
				3 => "uv3",
				_ => "uvN",
			});
		}
		if let Some(material) = &geo_info.material {
			if !matches!(&material.mapping_type, V::Str(t) if &**t == "AllSame") {
				let mi = &buffers.material_index;
				let mut prev = mi.first().copied();
				let mut start = 0usize;
				for (i, current) in mi.iter().enumerate() {
					if !same_index(Some(*current), prev) {
						geo.groups.push((start as u32, (i - start) as u32, prev));
						prev = Some(*current);
						start = i;
					}
				}
				if let Some(last) = geo.groups.last() {
					let last_index = (last.0 + last.1) as usize;
					if last_index != mi.len() {
						geo.groups.push((last_index as u32, (mi.len() - last_index) as u32, prev));
					}
				}
				if geo.groups.is_empty() {
					geo.groups.push((0, mi.len() as u32, mi.first().copied()));
				}
			}
		}
		self.add_morph_targets(&mut geo, geo_node, morph_targets, morphs, pre_transform)?;
		self.geos.push(geo);
		Ok(self.geos.len() - 1)
	}

	/// `parseGeoNode(geoNode, skeleton)`.
	fn parse_geo_node(&mut self, geo_node: &V, skeleton: Option<usize>) -> Result<GeoInfo, String> {
		let a = |k: &str| -> Result<Rc<Vec<f64>>, String> {
			let n = get(geo_node, k);
			if matches!(n, V::Undef) {
				Ok(Rc::new(vec![]))
			} else {
				nums(&get(&n, "a"))
			}
		};
		let mut info = GeoInfo { vertex_positions: a("Vertices")?, base_vertex_positions: None, vertex_indices: a("PolygonVertexIndex")?, color: None, material: None, normal: None, uv: None, weight_table: HashMap::new(), skinned: false };
		let layer = |k: &str, i: usize| get(&get(geo_node, k), &i.to_string());
		if truthy(&get(geo_node, "LayerElementColor")) && truthy(&prop(&layer("LayerElementColor", 0), "Colors")?) {
			info.color = Some(parse_vertex_colors(&layer("LayerElementColor", 0))?);
		}
		if truthy(&get(geo_node, "LayerElementMaterial")) {
			info.material = Some(parse_material_indices(&layer("LayerElementMaterial", 0))?);
		}
		if truthy(&get(geo_node, "LayerElementNormal")) {
			info.normal = Some(parse_normals(&layer("LayerElementNormal", 0))?);
		}
		if truthy(&get(geo_node, "LayerElementUV")) {
			let mut uvs = vec![];
			let mut i = 0;
			while truthy(&layer("LayerElementUV", i)) {
				if truthy(&get(&layer("LayerElementUV", i), "UV")) {
					uvs.push(parse_uvs(&layer("LayerElementUV", i))?);
				}
				i += 1;
			}
			info.uv = Some(uvs);
		}
		if let Some(s) = skeleton {
			info.skinned = true;
			for (i, raw_bone) in self.skeletons[s].raw_bones.iter().enumerate() {
				for (j, index) in raw_bone.indices.iter().enumerate() {
					info.weight_table.entry(map_key(*index)).or_default().push((i, raw_bone.weights.get(j).copied().unwrap_or(f64::NAN)));
				}
			}
		}
		Ok(info)
	}

	/// `getData(polygonVertexIndex, polygonIndex, vertexIndex, infoObject)`: the shared output array.
	fn get_data(&mut self, polygon_vertex_index: usize, polygon_index: usize, vertex_index: f64, info: &Info) -> &[f64] {
		let mut index = match &info.mapping_type {
			V::Str(t) if &**t == "ByPolygonVertex" => polygon_vertex_index as f64,
			V::Str(t) if &**t == "ByPolygon" => polygon_index as f64,
			V::Str(t) if &**t == "ByVertice" => vertex_index,
			V::Str(t) if &**t == "AllSame" => info.indices.first().copied().unwrap_or(f64::NAN),
			_ => f64::NAN,
		};
		if matches!(&info.reference_type, V::Str(t) if &**t == "IndexToDirect") {
			index = if index >= 0.0 && index.fract() == 0.0 { info.indices.get(index as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
		}
		let from = index * info.data_size as f64;
		let to = from + info.data_size as f64;
		if from.is_finite() {
			let (mut i, mut j) = (from, 0usize);
			while i < to {
				let v = if i >= 0.0 && i.fract() == 0.0 { info.buffer.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
				if j < self.data_array.len() {
					self.data_array[j] = v;
				} else {
					self.data_array.push(v);
				}
				i += 1.0;
				j += 1;
			}
		}
		&self.data_array
	}

	fn data_at(&mut self, pvi: usize, pi: usize, vi: f64, info: &Info, k: usize) -> f64 {
		self.get_data(pvi, pi, vi, info).get(k).copied().unwrap_or(f64::NAN)
	}

	/// `genBuffers(geoInfo)`.
	fn gen_buffers(&mut self, geo_info: &GeoInfo) -> Result<Buffers, String> {
		let mut buffers = Buffers::default();
		let mut polygon_index = 0usize;
		let mut face_length = 0usize;
		let mut face_position_indexes: Vec<f64> = vec![];
		let mut face_normals: Vec<f64> = vec![];
		let mut face_colors: Vec<f64> = vec![];
		let mut face_uvs: Vec<Vec<f64>> = vec![];
		let mut face_weights: Vec<f64> = vec![];
		let mut face_weight_indices: Vec<f64> = vec![];
		let mut material_index = f64::NAN;
		let multi_material = geo_info.material.as_ref().is_some_and(|m| !matches!(&m.mapping_type, V::Str(t) if &**t == "AllSame"));
		let vertex_indices = geo_info.vertex_indices.clone();
		for (polygon_vertex_index, vi) in vertex_indices.iter().enumerate() {
			let mut vertex_index = *vi;
			let mut end_of_face = false;
			if vertex_index < 0.0 {
				vertex_index = (to_int32(vertex_index) ^ -1) as f64;
				end_of_face = true;
			}
			let mut weight_indices: Vec<f64> = vec![];
			let mut weights: Vec<f64> = vec![];
			face_position_indexes.extend([vertex_index * 3.0, vertex_index * 3.0 + 1.0, vertex_index * 3.0 + 2.0]);
			if let Some(color) = &geo_info.color {
				for k in 0..3 {
					let v = self.data_at(polygon_vertex_index, polygon_index, vertex_index, color, k);
					face_colors.push(v);
				}
			}
			if geo_info.skinned {
				if let Some(list) = geo_info.weight_table.get(&map_key(vertex_index)) {
					for (id, weight) in list {
						weights.push(*weight);
						weight_indices.push(*id as f64);
					}
				}
				if weights.len() > 4 {
					let mut w_index = [0.0f64; 4];
					let mut weight = [0.0f64; 4];
					for (wi, w) in weights.iter().enumerate() {
						let mut current_weight = *w;
						let mut current_index = weight_indices[wi];
						for k in 0..4 {
							if current_weight > weight[k] {
								let compared = weight[k];
								weight[k] = current_weight;
								current_weight = compared;
								let tmp = w_index[k];
								w_index[k] = current_index;
								current_index = tmp;
							}
						}
					}
					weight_indices = w_index.to_vec();
					weights = weight.to_vec();
				}
				while weights.len() < 4 {
					weights.push(0.0);
					weight_indices.push(0.0);
				}
				for i in 0..4 {
					face_weights.push(weights[i]);
					face_weight_indices.push(weight_indices[i]);
				}
			}
			if let Some(normal) = &geo_info.normal {
				for k in 0..3 {
					let v = self.data_at(polygon_vertex_index, polygon_index, vertex_index, normal, k);
					face_normals.push(v);
				}
			}
			if let (true, Some(material)) = (multi_material, &geo_info.material) {
				material_index = self.data_at(polygon_vertex_index, polygon_index, vertex_index, material, 0);
				if material_index < 0.0 {
					material_index = 0.0;
				}
			}
			if let Some(uvs) = &geo_info.uv {
				for (i, uv) in uvs.iter().enumerate() {
					let a = self.data_at(polygon_vertex_index, polygon_index, vertex_index, uv, 0);
					let b = self.data_at(polygon_vertex_index, polygon_index, vertex_index, uv, 1);
					if face_uvs.len() <= i {
						face_uvs.resize(i + 1, vec![]);
					}
					face_uvs[i].push(a);
					face_uvs[i].push(b);
				}
			}
			face_length += 1;
			if end_of_face {
				gen_face(&mut buffers, geo_info, &face_position_indexes, material_index, &face_normals, &face_colors, &face_uvs, &face_weights, &face_weight_indices, face_length, multi_material)?;
				polygon_index += 1;
				face_length = 0;
				face_position_indexes.clear();
				face_normals.clear();
				face_colors.clear();
				face_uvs.clear();
				face_weights.clear();
				face_weight_indices.clear();
			}
		}
		Ok(buffers)
	}

	/// `addMorphTargets(parentGeo, parentGeoNode, morphTargets, preTransform)`.
	fn add_morph_targets(&mut self, parent_geo: &mut Geo, parent_geo_node: &V, morph_targets: &[usize], morphs: &[(String, MorphTarget)], pre_transform: &Mat4) -> Result<(), String> {
		if morph_targets.is_empty() {
			return Ok(());
		}
		parent_geo.morph_relative = true;
		let mut morph_pre_transform = *pre_transform;
		set_position(&mut morph_pre_transform, [0.0; 3]);
		for &m in morph_targets {
			let raw = morphs[m].1.raw_targets.as_ref().ok_or("Cannot read properties of undefined (reading 'forEach')")?;
			for raw_target in raw {
				let morph_geo_node = get(&self.object_map("Geometry"), &key(raw_target.geo_id));
				if !matches!(morph_geo_node, V::Undef) {
					self.gen_morph_geometry(parent_geo, parent_geo_node, &morph_geo_node, &morph_pre_transform)?;
				}
			}
		}
		Ok(())
	}

	/// `genMorphGeometry(parentGeo, parentGeoNode, morphGeoNode, preTransform, name)`.
	fn gen_morph_geometry(&mut self, parent_geo: &mut Geo, parent_geo_node: &V, morph_geo_node: &V, pre_transform: &Mat4) -> Result<(), String> {
		let a = |n: &V, k: &str| -> Result<Rc<Vec<f64>>, String> {
			let v = get(n, k);
			if matches!(v, V::Undef) {
				Ok(Rc::new(vec![]))
			} else {
				nums(&get(&v, "a"))
			}
		};
		let base_positions = a(parent_geo_node, "Vertices")?;
		let base_indices = a(parent_geo_node, "PolygonVertexIndex")?;
		let sparse = a(morph_geo_node, "Vertices")?;
		let morph_indices = a(morph_geo_node, "Indexes")?;
		let length = parent_geo.positions.len() * 3;
		let mut morph_positions = vec![0.0f64; length];
		for (i, mi) in morph_indices.iter().enumerate() {
			let at = mi * 3.0;
			for k in 0..3 {
				let target = at + k as f64;
				if target >= 0.0 && target.fract() == 0.0 && (target as usize) < length {
					morph_positions[target as usize] = f32r(sparse.get(i * 3 + k).copied().unwrap_or(f64::NAN));
				}
			}
		}
		let info = GeoInfo { vertex_positions: Rc::new(morph_positions), base_vertex_positions: Some(base_positions), vertex_indices: base_indices, color: None, material: None, normal: None, uv: None, weight_table: HashMap::new(), skinned: false };
		let buffers = self.gen_buffers(&info)?;
		parent_geo.morph.push(buffers.vertex.chunks_exact(3).map(|c| apply_f32(pre_transform, [c[0], c[1], c[2]])).collect());
		Ok(())
	}

	/// `parseNurbsGeometry(geoNode)`: the curve's points as a line's positions.
	fn parse_nurbs_geometry(&mut self, geo_node: &V) -> Result<usize, String> {
		let order = parse_int_v(&get(geo_node, "Order"));
		if order.is_nan() {
			self.geos.push(Geo::default());
			return Ok(self.geos.len() - 1);
		}
		let degree = order - 1.0;
		let knots = nums(&prop(&prop(geo_node, "KnotVector")?, "a")?)?;
		let points_values = nums(&prop(&prop(geo_node, "Points")?, "a")?)?;
		let mut control_points: Vec<[f64; 4]> = vec![];
		let mut i = 0;
		while i < points_values.len() {
			let at = |k: usize| points_values.get(i + k).copied().unwrap_or(f64::NAN);
			control_points.push([at(0), at(1), at(2), at(3)]);
			i += 4;
		}
		let (mut start_knot, mut end_knot) = (None, None);
		let form = get(geo_node, "Form");
		if matches!(&form, V::Str(t) if &**t == "Closed") {
			if let Some(first) = control_points.first().copied() {
				control_points.push(first);
			}
		} else if matches!(&form, V::Str(t) if &**t == "Periodic") {
			start_knot = Some(degree);
			end_knot = Some(knots.len() as f64 - 1.0 - degree);
			let mut k = 0.0;
			while k < degree {
				let p = *control_points.get(k as usize).ok_or("Cannot read properties of undefined (reading 'x')")?;
				control_points.push(p);
				k += 1.0;
			}
		}
		let points = nurbs_points(degree, &knots, &control_points, start_knot, end_knot, control_points.len() * 12)?;
		let mut geo = Geo::default();
		geo.positions = points.iter().map(|p| [f32r(p[0]), f32r(p[1]), f32r(p[2])]).collect();
		geo.attributes.push("position");
		self.geos.push(geo);
		Ok(self.geos.len() - 1)
	}

	// -------------------------------------------------------------------------------------------- the scene

	fn add(&mut self, parent: usize, child: usize) {
		if parent == child {
			return;
		}
		if let Some(old) = self.objs[child].parent {
			self.objs[old].children.retain(|c| *c != child);
		}
		self.objs[child].parent = Some(parent);
		self.objs[parent].children.push(child);
	}

	fn update_matrix(&mut self, i: usize) {
		let o = &mut self.objs[i];
		o.matrix = compose(o.position, o.quaternion, o.scale);
	}

	/// `updateWorldMatrix(updateParents, updateChildren)`.
	fn update_world_matrix(&mut self, i: usize, parents: bool, children: bool) {
		if parents {
			if let Some(p) = self.objs[i].parent {
				self.update_world_matrix(p, true, false);
			}
		}
		self.update_matrix(i);
		self.objs[i].world = match self.objs[i].parent {
			Some(p) => mat4_multiply(&self.objs[p].world, &self.objs[i].matrix),
			None => self.objs[i].matrix,
		};
		if children {
			for c in self.objs[i].children.clone() {
				self.update_world_matrix(c, false, true);
			}
		}
	}

	/// `updateMatrixWorld(force)` (always recomputed: `updateMatrix` marks the world as needing it).
	fn update_matrix_world(&mut self, i: usize) {
		self.update_world_matrix(i, false, true);
	}

	/// `Object3D.lookAt(target)`.
	fn look_at(&mut self, i: usize, target: V3) {
		self.update_world_matrix(i, true, false);
		let w = self.objs[i].world;
		let position = [w[12], w[13], w[14]];
		let up = [0.0, 1.0, 0.0];
		let m = if self.objs[i].kind == OKind::Camera || self.objs[i].is_light() { look_at_matrix(position, target, up) } else { look_at_matrix(target, position, up) };
		self.objs[i].quaternion = from_rotation_matrix(&m);
		if let Some(p) = self.objs[i].parent {
			let q = from_rotation_matrix(&extract_rotation(&self.objs[p].world));
			let inv = [-q[0], -q[1], -q[2], q[3]];
			self.objs[i].quaternion = quat_multiply(inv, self.objs[i].quaternion);
		}
	}

	/// `Object3D.applyMatrix4(matrix)`.
	fn apply_matrix4(&mut self, i: usize, m: &Mat4) {
		self.update_matrix(i);
		let o = &mut self.objs[i];
		o.matrix = mat4_multiply(m, &o.matrix);
		let (p, q, s) = decompose(&o.matrix);
		o.position = p;
		o.quaternion = q;
		o.scale = s;
	}

	fn traverse(&self, root: usize) -> Vec<usize> {
		let mut out = vec![];
		let mut stack = vec![root];
		while let Some(i) = stack.pop() {
			out.push(i);
			for c in self.objs[i].children.iter().rev() {
				stack.push(*c);
			}
		}
		out
	}

	fn push_obj(&mut self, o: O) -> usize {
		self.objs.push(o);
		self.objs.len() - 1
	}

	/// `parseScene(deformers, geometryMap, materialMap)`: the root object.
	fn parse_scene(&mut self, geometry_map: &[(u64, Option<usize>)], material_map: &HashMap<u64, usize>) -> Result<usize, String> {
		let mut scene_graph = self.push_obj(O::new(OKind::Group));
		let model_map = self.parse_models(geometry_map, material_map)?;
		let model_nodes = self.object_map("Model");
		for &(_, model) in &model_map {
			let model_id = self.objs[model].id.unwrap_or(f64::NAN);
			let model_node = get(&model_nodes, &key(model_id));
			self.set_look_at_properties(model, &model_node, scene_graph)?;
			let parents: Vec<Rel> = self.conn(model_id)?.parents.clone();
			for connection in parents {
				if let Some(&(_, parent)) = model_map.iter().find(|(k, _)| *k == map_key(connection.id)) {
					self.add(parent, model);
				}
			}
			if self.objs[model].parent.is_none() {
				self.add(scene_graph, model);
			}
		}
		self.add_global_scene_settings(scene_graph)?;
		for node in self.traverse(scene_graph) {
			if let Some(mut td) = self.objs[node].transform_data.clone() {
				if let Some(p) = self.objs[node].parent {
					td.parent_matrix = Some(self.objs[p].matrix);
					td.parent_matrix_world = Some(self.objs[p].world);
				}
				let transform = generate_transform(&td)?;
				self.objs[node].transform_data = Some(td);
				self.apply_matrix4(node, &transform);
				self.update_world_matrix(node, false, false);
			}
		}
		// the BindPose gives the rest pose of the bones no skin cluster names
		let bind_pose_matrices = self.parse_pose_nodes()?;
		let mut cluster_bone_ids: Vec<u64> = vec![];
		for skeleton in &self.skeletons {
			for (i, _) in skeleton.raw_bones.iter().enumerate() {
				if let Some(Some(bone)) = skeleton.bones.get(i) {
					if let Some(id) = self.objs[*bone].id {
						cluster_bone_ids.push(map_key(id));
					}
				}
			}
		}
		for node in self.traverse(scene_graph) {
			let o = &self.objs[node];
			let Some(id) = o.id.filter(|_| o.kind == OKind::Bone) else { continue };
			if cluster_bone_ids.contains(&map_key(id)) {
				continue;
			}
			let Some(bind_pose) = bind_pose_matrices.get(&key(id)).copied() else { continue };
			let temp = match o.parent {
				Some(p) => mat4_multiply(&mat4_invert(&self.objs[p].world), &bind_pose),
				None => bind_pose,
			};
			let (p, q, s) = decompose(&temp);
			let o = &mut self.objs[node];
			o.position = p;
			o.quaternion = q;
			o.scale = s;
			self.update_matrix(node);
			self.objs[node].world = bind_pose;
		}
		self.bind_skeleton(geometry_map, &model_map)?;
		// if all the models were already combined in a single group, that group is the answer
		let children = &self.objs[scene_graph].children;
		if children.len() == 1 && self.objs[children[0]].kind == OKind::Group {
			scene_graph = children[0];
		}
		if has(&self.tree, "GlobalSettings")? && has(&get(&self.tree, "GlobalSettings"), "UpAxis")? {
			let up_axis = prop(&get(&get(&self.tree, "GlobalSettings"), "UpAxis"), "value")?;
			if matches!(up_axis, V::Num(n) if n == 2.0) {
				self.objs[scene_graph].quaternion = quaternion_from_euler_xyz(-std::f64::consts::PI / 2.0, 0.0, 0.0);
			}
		}
		Ok(scene_graph)
	}

	/// `parseModels(skeletons, geometryMap, materialMap)`: model id key -> object, in the order the JS's map has.
	fn parse_models(&mut self, geometry_map: &[(u64, Option<usize>)], material_map: &HashMap<u64, usize>) -> Result<Vec<(u64, usize)>, String> {
		let mut model_map: Vec<(u64, usize)> = vec![];
		let model_nodes = self.object_map("Model");
		let keys = match &model_nodes {
			V::Obj(o) => o.borrow().for_in(),
			_ => vec![],
		};
		for node_id in keys {
			let id = sh_assets::parse_int(&node_id);
			let node = get(&model_nodes, &node_id);
			let attr_name = prop(&node, "attrName")?;
			let model = match self.build_skeleton(id, &attr_name)? {
				Some(bone) => bone,
				None => {
					let attr_type = get(&node, "attrType");
					let kind = match &attr_type {
						V::Str(t) => &**t,
						_ => "",
					};
					let model = match kind {
						"Camera" => self.create_camera(id)?,
						"Light" => self.create_light(id)?,
						"Mesh" => self.create_mesh(id, geometry_map, material_map)?,
						"NurbsCurve" => self.create_curve(id, geometry_map)?,
						"LimbNode" | "Root" => self.push_obj(O::new(OKind::Bone)),
						_ => self.push_obj(O::new(OKind::Group)),
					};
					self.objs[model].name = if truthy(&attr_name) { sanitize_node_name(&js_string(&attr_name)) } else { String::new() };
					self.objs[model].id = Some(id);
					model
				}
			};
			self.get_transform_data(model, &node)?;
			let k = map_key(id);
			match model_map.iter_mut().find(|(kk, _)| *kk == k) {
				Some(e) => e.1 = model,
				None => model_map.push((k, model)),
			}
		}
		Ok(model_map)
	}

	/// `buildSkeleton(relationships, skeletons, id, name)`: the bone of a model a cluster names (a bone two skins
	/// share gets a copy of each earlier one nested under it).
	fn build_skeleton(&mut self, id: f64, name: &V) -> Result<Option<usize>, String> {
		let parents = self.conn(id)?.parents.clone();
		let mut bone: Option<usize> = None;
		for parent in parents {
			for s in 0..self.skeletons.len() {
				for i in 0..self.skeletons[s].raw_bones.len() {
					if map_key(self.skeletons[s].raw_bones[i].id) != map_key(parent.id) {
						continue;
					}
					let sub_bone = bone;
					let mut b = O::new(OKind::Bone);
					b.world = self.skeletons[s].raw_bones[i].transform_link;
					b.name = if truthy(name) { sanitize_node_name(&js_string(name)) } else { String::new() };
					b.id = Some(id);
					let b = self.push_obj(b);
					bone = Some(b);
					let bones = &mut self.skeletons[s].bones;
					if bones.len() <= i {
						bones.resize(i + 1, None);
					}
					bones[i] = Some(b);
					if let Some(sub) = sub_bone {
						self.add(b, sub);
					}
				}
			}
		}
		Ok(bone)
	}

	fn node_attribute(&self, id: f64) -> Result<Option<V>, String> {
		let attrs = self.object_map("NodeAttribute");
		let mut found = None;
		for child in &self.conn(id)?.children {
			let attr = prop(&attrs, &key(child.id))?;
			if !matches!(attr, V::Undef) {
				found = Some(attr);
			}
		}
		Ok(found)
	}

	/// `createCamera(relationships)`: a perspective camera, or a plain object (no attribute, orthographic).
	fn create_camera(&mut self, id: f64) -> Result<usize, String> {
		let kind = match self.node_attribute(id)? {
			None => OKind::Object3D,
			Some(attr) => {
				let projection = get(&attr, "CameraProjectionType");
				if !matches!(projection, V::Undef) && matches!(get(&projection, "value"), V::Num(n) if n == 1.0) {
					OKind::Object3D
				} else {
					OKind::Camera
				}
			}
		};
		Ok(self.push_obj(O::new(kind)))
	}

	/// `createLight(relationships)`: a point, directional or spot light (a directional or spot light has a target).
	fn create_light(&mut self, id: f64) -> Result<usize, String> {
		let kind = match self.node_attribute(id)? {
			None => OKind::Object3D,
			Some(attr) => {
				let light_type = get(&attr, "LightType");
				let t = if matches!(light_type, V::Undef) { V::Num(0.0) } else { get(&light_type, "value") };
				match t {
					V::Num(n) if n == 1.0 => OKind::DirectionalLight,
					V::Num(n) if n == 2.0 => OKind::SpotLight,
					_ => OKind::PointLight,
				}
			}
		};
		let light = self.push_obj(O::new(kind));
		if matches!(kind, OKind::DirectionalLight | OKind::SpotLight) {
			let target = self.push_obj(O::new(OKind::Object3D));
			self.objs[light].target = Some(target);
		}
		Ok(light)
	}

	/// `createMesh(relationships, geometryMap, materialMap)`.
	fn create_mesh(&mut self, id: f64, geometry_map: &[(u64, Option<usize>)], material_map: &HashMap<u64, usize>) -> Result<usize, String> {
		let mut geometry: Option<Option<usize>> = None;
		let mut materials: Vec<usize> = vec![];
		for child in &self.conn(id)?.children {
			if let Some(&(_, g)) = geometry_map.iter().find(|(k, _)| *k == map_key(child.id)) {
				geometry = Some(g);
			}
			if let Some(&m) = material_map.get(&map_key(child.id)) {
				materials.push(m);
			}
		}
		if materials.is_empty() {
			self.mats.push(Mat { name: "__DEFAULT".into(), color: hex_color(0xcccccc), ..Mat::phong("MeshPhongMaterial") });
			materials.push(self.mats.len() - 1);
		}
		let geo = match geometry {
			Some(Some(g)) => g,
			_ => return Err("Cannot read properties of null (reading 'attributes')".into()),
		};
		if self.geos[geo].attributes.contains(&"color") {
			for &m in &materials {
				self.mats[m].vertex_colors = true;
			}
		}
		if !self.geos[geo].groups.is_empty() {
			let mut needs_default = false;
			let count = materials.len() as f64;
			for group in self.geos[geo].groups.iter_mut() {
				if let Some(mi) = group.2 {
					if mi < 0.0 || mi >= count {
						group.2 = Some(count);
						needs_default = true;
					}
				}
			}
			if needs_default {
				self.mats.push(Mat::phong("MeshPhongMaterial"));
				materials.push(self.mats.len() - 1);
			}
		}
		let skinned = self.geos[geo].deformer.is_some();
		let mut o = O::new(if skinned { OKind::SkinnedMesh } else { OKind::Mesh });
		o.geometry = Some(geo);
		o.materials = materials;
		if skinned {
			normalize_skin_weights(&mut self.geos[geo]);
		}
		Ok(self.push_obj(o))
	}

	/// `createCurve(relationships, geometryMap)`: a line with the loader's blue line material.
	fn create_curve(&mut self, id: f64, geometry_map: &[(u64, Option<usize>)]) -> Result<usize, String> {
		let mut geometry = None;
		for child in &self.conn(id)?.children {
			if let Some(&(_, g)) = geometry_map.iter().find(|(k, _)| *k == map_key(child.id)) {
				geometry = g;
			}
		}
		self.mats.push(Mat { name: "__DEFAULT".into(), color: hex_color(0x3300ff), ..Mat::phong("LineBasicMaterial") });
		let mut o = O::new(OKind::Line);
		o.geometry = geometry;
		o.materials = vec![self.mats.len() - 1];
		Ok(self.push_obj(o))
	}

	/// `getTransformData(model, modelNode)`.
	fn get_transform_data(&mut self, model: usize, node: &V) -> Result<(), String> {
		let value = |k: &str| -> Result<Option<V>, String> { Ok(if has(node, k)? { Some(get(&get(node, k), "value")) } else { None }) };
		let mut td = TransformData::default();
		if has(node, "InheritType")? {
			td.inherit_type = Some(parse_int_v(&get(&get(node, "InheritType"), "value")));
		}
		td.euler_order = if has(node, "RotationOrder")? { get_euler_order(&get(&get(node, "RotationOrder"), "value")) } else { get_euler_order(&V::Num(0.0)) };
		td.translation = value("Lcl_Translation")?;
		td.pre_rotation = value("PreRotation")?;
		td.rotation = value("Lcl_Rotation")?;
		td.post_rotation = value("PostRotation")?;
		td.scale = value("Lcl_Scaling")?;
		td.scaling_offset = value("ScalingOffset")?;
		td.scaling_pivot = value("ScalingPivot")?;
		td.rotation_offset = value("RotationOffset")?;
		td.rotation_pivot = value("RotationPivot")?;
		self.objs[model].transform_data = Some(td);
		Ok(())
	}

	/// `setLookAtProperties(model, modelNode)`.
	fn set_look_at_properties(&mut self, model: usize, node: &V, scene_graph: usize) -> Result<(), String> {
		if !has(node, "LookAtProperty")? {
			return Ok(());
		}
		let id = self.objs[model].id.unwrap_or(f64::NAN);
		let children = self.conn(id)?.children.clone();
		for child in children {
			if child.relationship.as_deref() != Some("LookAtProperty") {
				continue;
			}
			let target_node = get(&self.object_map("Model"), &key(child.id));
			if has(&target_node, "Lcl_Translation")? {
				let pos = vec_of(&get(&get(&target_node, "Lcl_Translation"), "value"));
				match self.objs[model].target {
					Some(t) => {
						self.objs[t].position = pos;
						self.add(scene_graph, t);
					}
					None => self.look_at(model, pos),
				}
			}
		}
		Ok(())
	}

	/// `bindSkeleton(skeletons, geometryMap, modelMap)`: inverses from each cluster's TransformLink, the mesh's world
	/// matrix as its bind matrix.
	fn bind_skeleton(&mut self, geometry_map: &[(u64, Option<usize>)], model_map: &[(u64, usize)]) -> Result<(), String> {
		for s in 0..self.skeletons.len() {
			let skeleton = &self.skeletons[s];
			let inverses: Vec<Mat4> = (0..skeleton.bones.len()).map(|i| if skeleton.bones[i].is_some() && i < skeleton.raw_bones.len() { mat4_invert(&skeleton.raw_bones[i].transform_link) } else { IDENTITY4 }).collect();
			let bones = skeleton.bones.clone();
			let parents = self.conn(sh_assets::parse_int(&skeleton.id))?.parents.clone();
			for parent in parents {
				if !geometry_map.iter().any(|(k, _)| *k == map_key(parent.id)) {
					continue;
				}
				let geo_parents = self.conn(parent.id)?.parents.clone();
				for geo_parent in geo_parents {
					if let Some(&(_, model)) = model_map.iter().find(|(k, _)| *k == map_key(geo_parent.id)) {
						self.update_matrix_world(model);
						if !matches!(self.objs[model].kind, OKind::SkinnedMesh) {
							return Err("model.bind is not a function".into());
						}
						self.objs[model].skin = Some(BoundSkin { bones: bones.clone(), inverses: inverses.clone(), bind_matrix: self.objs[model].world });
					}
				}
			}
		}
		Ok(())
	}

	/// `parsePoseNodes()`: node id key -> its bind matrix.
	fn parse_pose_nodes(&self) -> Result<HashMap<String, Mat4>, String> {
		let mut out = HashMap::new();
		if has(&self.objects, "Pose")? {
			let pose = self.object_map("Pose");
			let keys = match &pose {
				V::Obj(o) => o.borrow().for_in(),
				_ => vec![],
			};
			for node_id in keys {
				let p = get(&pose, &node_id);
				let is_bind = matches!(prop(&p, "attrType")?, V::Str(t) if &*t == "BindPose") && to_number(&get(&p, "NbPoseNodes")) > 0.0;
				if !is_bind {
					continue;
				}
				let pose_nodes = get(&p, "PoseNode");
				let list = if is_array(&pose_nodes) { items(&pose_nodes)? } else { vec![pose_nodes] };
				for pose_node in list {
					let a = nums(&prop(&prop(&pose_node, "Matrix")?, "a")?)?;
					let mut m = IDENTITY4;
					for (k, e) in m.iter_mut().enumerate() {
						*e = a.get(k).copied().unwrap_or(f64::NAN);
					}
					out.insert(js_string(&prop(&pose_node, "Node")?), m);
				}
			}
		}
		Ok(out)
	}

	/// `addGlobalSceneSettings()`: an ambient light where the file's ambient colour is not black.
	fn add_global_scene_settings(&mut self, scene_graph: usize) -> Result<(), String> {
		if has(&self.tree, "GlobalSettings")? {
			let settings = get(&self.tree, "GlobalSettings");
			if has(&settings, "AmbientColor")? {
				let c = prop(&get(&settings, "AmbientColor"), "value")?;
				let (r, g, b) = (get(&c, "0"), get(&c, "1"), get(&c, "2"));
				let zero = |v: &V| matches!(v, V::Num(n) if *n == 0.0);
				if !zero(&r) || !zero(&g) || !zero(&b) {
					let light = self.push_obj(O::new(OKind::AmbientLight));
					self.add(scene_graph, light);
				}
			}
		}
		Ok(())
	}

	/// The built tree as the kernel's model: nodes in `traverse` order from `root`.
	fn into_model(self, root: usize) -> Model {
		let order = self.traverse(root);
		let mut index = vec![usize::MAX; self.objs.len()];
		for (n, &i) in order.iter().enumerate() {
			index[i] = n;
		}
		let mats: Vec<Material> = self.mats.iter().map(material_of).collect();
		let mut nodes = Vec::with_capacity(order.len());
		for &i in &order {
			let o = &self.objs[i];
			let kind = match o.kind {
				OKind::Group => Kind::Group,
				OKind::Bone => Kind::Bone,
				OKind::Mesh => Kind::Mesh,
				OKind::SkinnedMesh => Kind::SkinnedMesh,
				OKind::Line => Kind::Line,
				_ => Kind::Object3D,
			};
			let geometry = o.geometry.map(|g| geometry_of(&self.geos[g]));
			let skin = o.skin.as_ref().map(|s| Skin { bones: s.bones.iter().map(|b| b.map_or(usize::MAX, |b| index[b])).collect(), inverses: s.inverses.clone(), bind_matrix: Some(s.bind_matrix) });
			nodes.push(Node {
				name: o.name.clone(),
				kind,
				local: compose(o.position, o.quaternion, o.scale),
				trs: Some((o.position, o.quaternion, o.scale)),
				children: o.children.iter().map(|c| index[*c]).collect(),
				parent: if i == root { None } else { o.parent.map(|p| index[p]) },
				geometry: if matches!(o.kind, OKind::Mesh | OKind::SkinnedMesh | OKind::Line) { geometry } else { None },
				materials: o.materials.iter().map(|m| mats[*m].clone()).collect(),
				skin,
			});
		}
		Model { nodes, textures: self.textures, images: self.images }
	}
}

/// `Vector3.applyMatrix4` on an f32 store, stored back as f32 (`Float32BufferAttribute.applyMatrix4`).
fn apply_f32(m: &Mat4, v: V3) -> V3 {
	let p = apply_mat4_point(m, [f32r(v[0]), f32r(v[1]), f32r(v[2])]);
	[f32r(p[0]), f32r(p[1]), f32r(p[2])]
}

/// ToInt32.
fn to_int32(x: f64) -> i32 {
	if !x.is_finite() {
		return 0;
	}
	let m = x.trunc().rem_euclid(4294967296.0);
	(m as u64 as u32) as i32
}

/// The `Uint16Array` store of a number.
fn to_uint16(x: f64) -> u32 {
	if !x.is_finite() {
		return 0;
	}
	x.trunc().rem_euclid(65536.0) as u32
}

/// `currentIndex !== prevMaterialIndex` (undefined only equals undefined).
fn same_index(a: Option<f64>, b: Option<f64>) -> bool {
	match (a, b) {
		(Some(x), Some(y)) => x == y,
		(None, None) => true,
		_ => false,
	}
}

/// `SkinnedMesh.normalizeSkinWeights()` on the f32 store.
fn normalize_skin_weights(geo: &mut Geo) {
	for w in geo.skin_weight.iter_mut() {
		let manhattan = w[0].abs() + w[1].abs() + w[2].abs() + w[3].abs();
		let scale = 1.0 / manhattan;
		*w = if scale != f64::INFINITY { [f32r(w[0] * scale), f32r(w[1] * scale), f32r(w[2] * scale), f32r(w[3] * scale)] } else { [1.0, 0.0, 0.0, 0.0] };
	}
}

/// `genFace(...)`: a polygon of more than three corners is cut into triangles on its Newell plane.
#[allow(clippy::too_many_arguments)]
fn gen_face(buffers: &mut Buffers, geo_info: &GeoInfo, face_position_indexes: &[f64], material_index: f64, face_normals: &[f64], face_colors: &[f64], face_uvs: &[Vec<f64>], face_weights: &[f64], face_weight_indices: &[f64], face_length: usize, multi_material: bool) -> Result<(), String> {
	let at = |a: &[f64], i: f64| -> f64 { if i >= 0.0 && i.fract() == 0.0 { a.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN } };
	let triangles: Vec<[usize; 3]> = if face_length > 3 {
		let positions = geo_info.base_vertex_positions.as_ref().unwrap_or(&geo_info.vertex_positions);
		let vertices: Vec<V3> = face_position_indexes.chunks(3).map(|c| [at(positions, c[0]), at(positions, c[1]), at(positions, c[2])]).collect();
		let (tangent, bitangent) = normal_tangent_and_bitangent(&vertices);
		let input: Vec<[f64; 2]> = vertices.iter().map(|v| [dot(*v, tangent), dot(*v, bitangent)]).collect();
		crate::three_extrude::triangulate_shape(&input, &[])?
	} else {
		vec![[0, 1, 2]]
	};
	let vp = &geo_info.vertex_positions;
	let fpi = |k: usize| face_position_indexes.get(k).copied().unwrap_or(f64::NAN);
	let get = |a: &[f64], k: usize| a.get(k).copied().unwrap_or(f64::NAN);
	for [i0, i1, i2] in triangles {
		for i in [i0, i1, i2] {
			for k in 0..3 {
				buffers.vertex.push(at(vp, fpi(i * 3 + k)));
			}
		}
		if geo_info.skinned {
			for i in [i0, i1, i2] {
				for k in 0..4 {
					buffers.vertex_weights.push(get(face_weights, i * 4 + k));
				}
			}
			for i in [i0, i1, i2] {
				for k in 0..4 {
					buffers.weights_indices.push(get(face_weight_indices, i * 4 + k));
				}
			}
		}
		if geo_info.color.is_some() {
			for i in [i0, i1, i2] {
				for k in 0..3 {
					buffers.colors.push(get(face_colors, i * 3 + k));
				}
			}
		}
		if multi_material {
			buffers.material_index.extend([material_index; 3]);
		}
		if geo_info.normal.is_some() {
			for i in [i0, i1, i2] {
				for k in 0..3 {
					buffers.normal.push(get(face_normals, i * 3 + k));
				}
			}
		}
		if let Some(uvs) = &geo_info.uv {
			for j in 0..uvs.len() {
				if buffers.uvs.len() <= j {
					buffers.uvs.resize(j + 1, vec![]);
				}
				let face = face_uvs.get(j).map(Vec::as_slice).unwrap_or(&[]);
				for i in [i0, i1, i2] {
					buffers.uvs[j].push(get(face, i * 2));
					buffers.uvs[j].push(get(face, i * 2 + 1));
				}
			}
		}
	}
	Ok(())
}

fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `getNormalTangentAndBitangent(vertices)` (with `getNormalNewell`): the tangent and bitangent.
fn normal_tangent_and_bitangent(vertices: &[V3]) -> (V3, V3) {
	let mut normal = [0.0f64; 3];
	for i in 0..vertices.len() {
		let current = vertices[i];
		let next = vertices[(i + 1) % vertices.len()];
		normal[0] += (current[1] - next[1]) * (current[2] + next[2]);
		normal[1] += (current[2] - next[2]) * (current[0] + next[0]);
		normal[2] += (current[0] - next[0]) * (current[1] + next[1]);
	}
	let normal = crate::buffer::normalize(normal);
	let up = if normal[2].abs() > 0.5 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
	let tangent = crate::buffer::normalize(crate::buffer::cross(up, normal));
	let bitangent = crate::buffer::normalize(crate::buffer::cross(normal, tangent));
	(tangent, bitangent)
}

fn info_of(node: &V, data_size: usize, data_key: &str, index_keys: &[&str]) -> Result<Info, String> {
	let mapping_type = get(node, "MappingInformationType");
	let reference_type = get(node, "ReferenceInformationType");
	let buffer = nums(&prop(&prop(node, data_key)?, "a")?)?;
	let mut indices = Rc::new(vec![]);
	if matches!(&reference_type, V::Str(t) if &**t == "IndexToDirect") {
		for k in index_keys {
			if has(node, k)? || index_keys.len() == 1 {
				indices = nums(&prop(&prop(node, k)?, "a")?)?;
				break;
			}
		}
	}
	Ok(Info { data_size, buffer, indices, mapping_type, reference_type })
}

/// `parseNormals(NormalNode)`.
fn parse_normals(node: &V) -> Result<Info, String> {
	info_of(node, 3, "Normals", &["NormalIndex", "NormalsIndex"])
}

/// `parseUVs(UVNode)`.
fn parse_uvs(node: &V) -> Result<Info, String> {
	info_of(node, 2, "UV", &["UVIndex"])
}

/// `parseVertexColors(ColorNode)`: the colours to three's working space.
fn parse_vertex_colors(node: &V) -> Result<Info, String> {
	let mut info = info_of(node, 4, "Colors", &["ColorIndex"])?;
	let mut buffer = (*info.buffer).clone();
	let mut i = 0;
	while i < buffer.len() {
		for k in 0..3 {
			if let Some(v) = buffer.get_mut(i + k) {
				*v = srgb_to_linear(*v);
			}
		}
		i += 4;
	}
	info.buffer = Rc::new(buffer);
	Ok(info)
}

/// `parseMaterialIndices(MaterialNode)`.
fn parse_material_indices(node: &V) -> Result<Info, String> {
	let mapping_type = prop(node, "MappingInformationType")?;
	let reference_type = get(node, "ReferenceInformationType");
	if matches!(&mapping_type, V::Str(t) if &**t == "NoMappingInformation") {
		return Ok(Info { data_size: 1, buffer: Rc::new(vec![0.0]), indices: Rc::new(vec![0.0]), mapping_type: s("AllSame"), reference_type });
	}
	let buffer = nums(&prop(&prop(node, "Materials")?, "a")?)?;
	let indices = Rc::new((0..buffer.len()).map(|i| i as f64).collect());
	Ok(Info { data_size: 1, buffer, indices, mapping_type, reference_type })
}

/// `PropertyBinding.sanitizeNodeName(name)`.
fn sanitize_node_name(name: &str) -> String {
	name.chars().filter(|c| !matches!(c, '[' | ']' | '.' | ':' | '/')).map(|c| if js_ws(c) { '_' } else { c }).collect()
}

/// `new NURBSCurve(degree, knots, controlPoints, startKnot, endKnot).getPoints(divisions)`.
fn nurbs_points(degree: f64, knots: &[f64], control_points: &[[f64; 4]], start_knot: Option<f64>, end_knot: Option<f64>, divisions: usize) -> Result<Vec<V3>, String> {
	let knot = |i: f64| if i >= 0.0 && i.fract() == 0.0 { knots.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
	let start = start_knot.filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0);
	let knots_length = if knots.is_empty() { 0.0 } else { knots.len() as f64 - 1.0 };
	let end = end_knot.filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(knots_length);
	let p = degree;
	let mut out = Vec::with_capacity(divisions + 1);
	for d in 0..=divisions {
		let t = d as f64 / divisions as f64;
		let u = knot(start) + t * (knot(end) - knot(start));
		// findSpan
		let n = knots.len() as f64 - p - 1.0;
		let span = if u >= knot(n) {
			n - 1.0
		} else if u <= knot(p) {
			p
		} else {
			let (mut low, mut high) = (p, n);
			let mut mid = ((low + high) / 2.0).floor();
			let mut guard = 0;
			while u < knot(mid) || u >= knot(mid + 1.0) {
				if u < knot(mid) {
					high = mid;
				} else {
					low = mid;
				}
				mid = ((low + high) / 2.0).floor();
				guard += 1;
				if guard > 4096 {
					return Err("NURBS span search did not end".into());
				}
			}
			mid
		};
		// calcBasisFunctions
		let pu = if p >= 0.0 { p as usize } else { 0 };
		let mut basis = vec![f64::NAN; pu + 1];
		let mut left = vec![f64::NAN; pu + 1];
		let mut right = vec![f64::NAN; pu + 1];
		basis[0] = 1.0;
		for j in 1..=pu {
			left[j] = u - knot(span + 1.0 - j as f64);
			right[j] = knot(span + j as f64) - u;
			let mut saved = 0.0;
			for r in 0..j {
				let rv = right[r + 1];
				let lv = left[j - r];
				let temp = basis[r] / (rv + lv);
				basis[r] = saved + rv * temp;
				saved = lv * temp;
			}
			basis[j] = saved;
		}
		// calcBSplinePoint
		let mut c = [0.0f64; 4];
		for j in 0..=pu {
			let index = span - p + j as f64;
			let point = if index >= 0.0 && index.fract() == 0.0 { control_points.get(index as usize) } else { None };
			let point = point.ok_or("Cannot read properties of undefined (reading 'w')")?;
			let nj = basis[j];
			let w_nj = point[3] * nj;
			c[0] += point[0] * w_nj;
			c[1] += point[1] * w_nj;
			c[2] += point[2] * w_nj;
			c[3] += point[3] * nj;
		}
		if c[3] != 1.0 {
			let inv = 1.0 / c[3];
			c = [c[0] * inv, c[1] * inv, c[2] * inv, c[3] * inv];
		}
		out.push([c[0], c[1], c[2]]);
	}
	Ok(out)
}

fn material_of(m: &Mat) -> Material {
	Material {
		kind: m.kind,
		name: m.name.clone(),
		color: m.color,
		opacity: m.opacity,
		transparent: m.transparent,
		depth_write: true,
		alpha_test: 0.0,
		double_sided: false,
		// MeshLambertMaterial has no roughness: it draws as a fully rough surface
		roughness: 1.0,
		metalness: 0.0,
		emissive: m.emissive,
		emissive_intensity: m.emissive_intensity,
		map: m.map,
		vertex_colors: m.vertex_colors,
		flat_shading: false,
		transmission: 0.0,
		thickness: 0.0,
		ior: 1.5,
	}
}

fn geometry_of(g: &Geo) -> Geometry {
	Geometry {
		positions: g.positions.clone(),
		normals: g.normals.clone(),
		uvs: g.uvs.first().cloned().unwrap_or_default(),
		colors: g.colors.clone(),
		index: None,
		attributes: g.attributes.clone(),
		bounding_box: None,
		morph: g.morph.clone(),
		morph_relative: g.morph_relative,
		skin_index: g.skin_index.clone(),
		skin_weight: g.skin_weight.clone(),
		groups: g.groups.iter().map(|(s, c, m)| (*s, *c, m.map_or(u32::MAX, |x| if x >= 0.0 && x.is_finite() { x as u32 } else { u32::MAX }))).collect(),
	}
}

// ------------------------------------------------------------------------------------------------ the entry

/// `new FBXLoader().parse(buffer, "")`: the object tree, or the error the loader throws.
pub fn parse(buffer: &[u8]) -> Result<Model, String> {
	let tree = if is_fbx_format_binary(buffer) {
		parse_binary(buffer)?
	} else {
		let text = decode_text(buffer);
		if !is_fbx_format_ascii(&text) {
			return Err("THREE.FBXLoader: Unknown format.".into());
		}
		let version = get_fbx_version(&text)?;
		if version < 7000.0 {
			return Err(format!("THREE.FBXLoader: FBX version not supported, FileVersion: {}", num_str(version)));
		}
		TextParser::parse(&text)?
	};
	let objects = get(&tree, "Objects");
	if matches!(objects, V::Undef) {
		return Err("Cannot use 'in' operator to search for 'Video' in undefined".into());
	}
	let mut loader = Loader { tree, objects, connections: HashMap::new(), objs: vec![], geos: vec![], mats: vec![], textures: vec![], images: vec![], skeletons: vec![], data_array: vec![] };
	loader.parse_connections()?;
	let images = loader.parse_images()?;
	let textures = loader.parse_textures(&images)?;
	let materials = loader.parse_materials(&textures)?;
	let morphs = loader.parse_deformers()?;
	let geometry_map = loader.parse_geometries(&morphs)?;
	let root = loader.parse_scene(&geometry_map, &materials)?;
	Ok(loader.into_model(root))
}

/// The objects that carry a geometry, as the drawn-shape measures read a loaded file (`model_import::Scene`): world
/// matrices after `updateMatrixWorld(true)` on the root, the loader's materials (Phong and Lambert have no
/// transmission or roughness).
pub fn scene_of(model: &Model) -> crate::model_import::Scene {
	use crate::model_import::{Kind as K, Material as M, Object, Scene, Skin as S};
	let worlds = model.worlds(&model.nodes[0].local);
	let mut objects = vec![];
	for i in model.traverse() {
		let n = &model.nodes[i];
		let Some(g) = &n.geometry else { continue };
		let kind = match n.kind {
			Kind::Mesh | Kind::SkinnedMesh => K::Mesh,
			Kind::Line | Kind::LineLoop | Kind::LineSegments => K::Line,
			Kind::Points => K::Points,
			_ => continue,
		};
		let skin = match (&n.skin, n.kind) {
			(Some(s), Kind::SkinnedMesh) => Some(S {
				joints: g.skin_index.iter().map(|j| [j[0] as f64, j[1] as f64, j[2] as f64, j[3] as f64]).collect(),
				weights: g.skin_weight.clone(),
				bones: Some(s.bones.iter().enumerate().map(|(b, node)| match (worlds.get(*node), s.inverses.get(b)) {
					(Some(w), Some(inv)) => mat4_multiply(w, inv),
					_ => [f64::NAN; 16],
				}).collect()),
				bind: s.bind_matrix,
			}),
			_ => None,
		};
		objects.push(Object {
			kind,
			world: worlds[i],
			positions: g.positions.clone(),
			index: g.index.clone(),
			bounding_box: g.bounding_box,
			morph: g.morph.clone(),
			morph_relative: g.morph_relative,
			materials: n.materials.iter().map(|m| M { transmission: None, color: Some(m.color), roughness: None, transparent: m.transparent, opacity: m.opacity }).collect(),
			instances: None,
			skin,
		});
	}
	let root_position = model.nodes[0].trs.map_or([model.nodes[0].local[12], model.nodes[0].local[13], model.nodes[0].local[14]], |t| t.0);
	Scene { root_position, objects }
}

#[cfg(test)]
mod tests;
