//! src/motion3/compiler/validate-common.js: the checks every part of the validator shares (a bone, a scene object, a
//! check point), the problem list, and the JS-value helpers the validator and its mending read the spec with. Messages
//! are exact; problems that differ only in their first index share a line (mergeProblems).
use super::compile::entries;
use super::overlap::prop_key;
use super::seam;
use super::skeleton::Skeleton;
use super::vocab::did_you_mean;
use crate::js::JsVal;

/// The problems found (validate.js errors): err adds one (up to MAX_FOUND), unknown adds one unless lenient.
pub struct Errs {
	pub errors: Vec<String>,
	pub lenient: bool,
	pub max_found: usize,
}
impl Errs {
	pub fn err(&mut self, m: String) {
		if self.errors.len() < self.max_found {
			self.errors.push(m);
		}
	}
	pub fn unknown(&mut self, m: String) {
		if !self.lenient {
			self.err(m);
		}
	}
}

/// Object.keys of a plain object (none for anything else).
pub fn keys_of(v: &JsVal) -> Vec<String> {
	entries(v).into_iter().map(|(k, _)| k).collect()
}
/// A plain object: an object that is no array.
pub fn is_plain(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_))
}
/// typeof v === "object" && v !== null (arrays, objects, typed arrays, maps, sets).
pub fn is_object(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_) | JsVal::Arr(_) | JsVal::Typed(..) | JsVal::Map(_) | JsVal::Set(_))
}
/// Number.isInteger
pub fn is_integer(v: &JsVal) -> bool {
	v.num().is_some_and(|x| x.is_finite() && x.fract() == 0.0)
}
/// Number.isFinite
pub fn is_finite(v: &JsVal) -> bool {
	v.num().is_some_and(f64::is_finite)
}
/// `${v}`: a value in a template literal.
pub fn text(v: &JsVal) -> String {
	match v {
		JsVal::Arr(a) => a.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(","),
		JsVal::Obj(_) => "[object Object]".into(),
		other => prop_key(other),
	}
}

pub fn bone_ok(errs: &mut Errs, sk: Option<&Skeleton>, at: &str, bone: &JsVal) -> bool {
	let Some(sk) = sk else { return true };
	if bone.str().is_some_and(|b| sk.idx(b).is_some()) {
		return true;
	}
	let b = text(bone);
	errs.err(format!("{at} names unknown bone \"{b}\"{}", did_you_mean(&b, &sk.names)));
	false
}

/// A scene object id; a group (an Empty) passes only with `groups`, elsewhere the message lists its parts.
pub fn object_ok(errs: &mut Errs, scene: &JsVal, at: &str, id: &JsVal, groups: bool) -> bool {
	let ids = keys_of(scene.get("objects"));
	if ids.is_empty() || id.str().is_some_and(|i| ids.iter().any(|x| x == i)) {
		return true;
	}
	let key = prop_key(id);
	let parts = seam::env().parts_of(scene, &key);
	if !parts.is_empty() && groups {
		return true;
	}
	let shown = text(id);
	if !parts.is_empty() {
		errs.err(format!("{at} names \"{shown}\", a group (Empty) with no body of its own; its parts are {}. Name one part", parts.join(", ")));
	} else if super::compile::truthy(scene.get("others").get(&key)) {
		let r = scene.get("others").get(&key).get("renderer");
		let renderer = if r.is_nullish() { "record".to_string() } else { text(r) };
		errs.err(format!("{at} names \"{shown}\", a {renderer} with no body (no size to stand on, hold or hit); name a scene body{}", did_you_mean(&shown, &ids)));
	} else {
		let mut all: Vec<String> = Vec::new();
		let mut add = |x: String| {
			if !all.contains(&x) {
				all.push(x);
			}
		};
		for i in &ids {
			add(i.clone());
		}
		for i in &ids {
			for a in scene.get("objects").get(i).get("ancestors").arr().unwrap_or(&[]) {
				add(text(a));
			}
		}
		for i in keys_of(scene.get("others")) {
			add(i);
		}
		errs.err(format!("{at} names object \"{shown}\", which is not in the scene{}", did_you_mean(&shown, &all)));
	}
	false
}

pub fn ref_ok(spec: &JsVal, errs: &mut Errs, sk: Option<&Skeleton>, at: &str, reference: &JsVal) -> bool {
	let r = text(reference);
	let (kind, rest) = match r.find(':') {
		Some(i) => (&r[..i], Some(&r[i + 1..])),
		None => (r.as_str(), None),
	};
	match kind {
		"joint" => bone_ok(errs, sk, at, &rest.map(|s| JsVal::Str(s.into())).unwrap_or(JsVal::Undef)),
		"anchor" => {
			if super::compile::truthy(spec.get("anchors").get(rest.unwrap_or("undefined"))) {
				true
			} else {
				errs.err(format!("{at} \"{r}\" names no anchor"));
				false
			}
		}
		"prop" => {
			let rest = rest.unwrap_or("");
			let mut it = rest.split('.');
			let p = it.next().unwrap_or("");
			let pt = it.next();
			let has = pt.is_some_and(|pt| super::compile::truthy(spec.get("props").get(p).get("points").get(pt)));
			if has || pt == Some("origin") {
				true
			} else {
				errs.err(format!("{at} \"{r}\" names no prop point"));
				false
			}
		}
		_ => {
			errs.err(format!("{at} \"{r}\" must be joint:<Bone>, prop:<prop>.<point> or anchor:<name>"));
			false
		}
	}
}

/// /\[(\d+)\]( \(f(\d+)\))?/ on a line: (start, length, index, frame).
fn index_match(line: &str) -> Option<(usize, usize, String, Option<String>)> {
	let b = line.as_bytes();
	let mut i = 0;
	while i < b.len() {
		if b[i] == b'[' {
			let d = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
			if d > 0 && b.get(i + 1 + d) == Some(&b']') {
				let idx = line[i + 1..i + 1 + d].to_string();
				let mut end = i + 2 + d;
				let mut frame = None;
				if line[end..].starts_with(" (f") {
					let fd = b[end + 3..].iter().take_while(|c| c.is_ascii_digit()).count();
					if fd > 0 && b.get(end + 3 + fd) == Some(&b')') {
						frame = Some(line[end + 3..end + 3 + fd].to_string());
						end = end + 4 + fd;
					}
				}
				return Some((i, end - i, idx, frame));
			}
		}
		i += 1;
	}
	None
}

/// Problems that differ only in their first index (and its key frame) said once.
pub fn merge_problems(lines: &[String]) -> Vec<String> {
	struct Group {
		key: String,
		line: String,
		idx: Vec<String>,
		fs: Vec<String>,
	}
	let mut groups: Vec<Group> = Vec::new();
	for line in lines {
		let m = index_match(line);
		let key = match &m {
			Some((s, l, _, fr)) => format!("{}[#]{}{}", &line[..*s], if fr.is_some() { " (f#)" } else { "" }, &line[s + l..]),
			None => line.clone(),
		};
		let gi = match groups.iter().position(|g| g.key == key) {
			Some(i) => i,
			None => {
				groups.push(Group { key: key.clone(), line: line.clone(), idx: Vec::new(), fs: Vec::new() });
				groups.len() - 1
			}
		};
		if let Some((_, _, idx, fr)) = m {
			groups[gi].idx.push(idx);
			if let Some(fr) = fr {
				groups[gi].fs.push(format!("f{fr}"));
			}
		}
	}
	groups
		.into_iter()
		.map(|g| if g.idx.len() > 1 { g.key.replacen("[#]", &format!("[{}]", g.idx.join(",")), 1).replacen(" (f#)", &format!(" ({})", g.fs.join(", ")), 1) } else { g.line })
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn merges_lines() {
		let lines = vec!["keys[0] (f3) yaw must be a finite number".to_string(), "keys[4] (f9) yaw must be a finite number".to_string(), "spec.frames bad".to_string()];
		assert_eq!(merge_problems(&lines), vec!["keys[0,4] (f3, f9) yaw must be a finite number".to_string(), "spec.frames bad".to_string()]);
		let one = vec!["objects.box.keys[2].rot must be".to_string()];
		assert_eq!(merge_problems(&one), one);
	}
}
