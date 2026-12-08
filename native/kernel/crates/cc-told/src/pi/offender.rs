//! src/lowvis/pi/offender.mjs (53 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_offender
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::js::{FromJs, ToJs};
use cc_motion::rig::rig;
use cc_motion::types::{Aux, Clip, Def, Spec};

// ---- clip.js serializeClip and validateClip ----

const CLIP_SCHEMA: &str = "lowvis.clip.v1";
fn round5(v: f32) -> JsVal {
	let x = round(v as f64 * 1e5) / 1e5;
	JsVal::Num(x)
}
fn rounded(v: &[f32]) -> JsVal {
	JsVal::array(v.iter().map(|x| round5(*x)).collect())
}
fn u8s(v: &[u8]) -> JsVal {
	JsVal::array(v.iter().map(|x| n(*x as f64)).collect())
}
/// The clip as serializeClip writes it (a JS value whose JSON text is the clip file), stats as given.
pub fn serialized(clip: &Clip, stats: &JsVal) -> JsVal {
	let mut f: Vec<(String, JsVal)> = vec![
		("schema".into(), s(clip.schema.clone())),
		("demo".into(), s(clip.demo.clone())),
		("engine".into(), s(clip.engine.clone())),
		("fps".into(), n(clip.fps)),
		("frameCount".into(), n(clip.frame_count as f64)),
		("joints".into(), strs(&clip.joints)),
	];
	f.push(("characters".into(), arr(clip.characters.iter().map(|c| {
		let mut o = vec![("id", s(c.id.clone()))];
		if let Some(sc) = c.scale {
			if sc != 1.0 {
				o.push(("scale", n(sc)));
			}
		}
		if let Some(t) = &c.tint {
			if !t.is_empty() {
				o.push(("tint", s(t.clone())));
			}
		}
		o.push(("pos", rounded(&c.pos)));
		o.push(("quat", rounded(&c.quat)));
		if let Some(h) = &c.holds {
			o.push(("holds", u8s(h)));
		}
		if let Some(t) = &c.turns {
			if !t.is_nullish() {
				o.push(("turns", t.clone()));
			}
		}
		if let Some(t) = &c.touches {
			if !t.is_nullish() {
				o.push(("touches", t.clone()));
			}
		}
		obj(o)
	}).collect())));
	f.push(("props".into(), arr(clip.props.iter().map(|p| {
		let mut o = vec![("id", s(p.id.clone())), ("size", nums(&p.size))];
		if let Some(sh) = &p.shape {
			if !sh.is_empty() {
				o.push(("shape", s(sh.clone())));
			}
		}
		o.push(("pos", rounded(&p.pos)));
		o.push(("quat", rounded(&p.quat)));
		if let Some(by) = &p.by {
			o.push(("by", by.to_js()));
		}
		if let Some(sh) = &p.shown {
			o.push(("shown", u8s(sh)));
		}
		obj(o)
	}).collect())));
	f.push(("stats".into(), stats.clone()));
	f.push(("notes".into(), strs(&clip.notes)));
	if let Some(lines) = &clip.lines {
		f.push(("lines".into(), arr(lines.iter().map(|l| {
			let mut o = vec![("id", s(l.id.clone())), ("length", n(l.length)), ("thick", n(l.thick)), ("segments", n(l.segments as f64)), ("points", rounded(&l.points)), ("by", l.by.to_js())];
			if let Some(sh) = &l.shown {
				o.push(("shown", u8s(sh)));
			}
			obj(o)
		}).collect())));
	}
	JsVal::object(f)
}
/// serializeClip(clip): its JSON text.
pub fn serialize_clip(clip: &Clip, stats: &JsVal) -> String {
	json(&serialized(clip, stats))
}
/// validateClip(parsed): (ok, errors, stretch).
pub fn validate_clip(clip: &JsVal) -> (bool, Vec<String>, f64) {
	let mut errors: Vec<String> = Vec::new();
	let r = rig();
	let schema = get(clip, "schema");
	if !same(&schema, &s(CLIP_SCHEMA)) {
		errors.push(format!("schema is {}, want {CLIP_SCHEMA}", text(&schema)));
	}
	let fv = get(clip, "frameCount");
	let ff = num(&fv);
	if !is_int(&fv) || ff < 1.0 {
		errors.push(format!("frameCount {}", text(&fv)));
	}
	let joints = items(&get(clip, "joints")).iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(",");
	if get(clip, "joints").is_nullish() || joints != r.joints.join(",") {
		errors.push("joints differ from rig17.js JOINTS".into());
	}
	let chars = items(&get(clip, "characters"));
	if chars.is_empty() {
		errors.push("no characters".into());
	}
	let mut stretch: f64 = 0.0;
	for c in &chars {
		let id = text(&get(c, "id"));
		let (pos, quat) = (get(c, "pos"), get(c, "quat"));
		let (pl, ql) = (alen(&pos) as f64, alen(&quat) as f64);
		let len_text = |v: &JsVal| if matches!(v, JsVal::Arr(_)) { ns(alen(v) as f64) } else { "undefined".into() };
		if pl != ff * 51.0 {
			errors.push(format!("{id}: pos length {}, want {}", len_text(&pos), ns(ff * 51.0)));
			continue;
		}
		if ql != ff * 68.0 {
			errors.push(format!("{id}: quat length {}, want {}", len_text(&quat), ns(ff * 68.0)));
			continue;
		}
		if !items(&pos).iter().all(is_finite) || !items(&quat).iter().all(is_finite) {
			errors.push(format!("{id}: non-finite value"));
			continue;
		}
		let sc = get(c, "scale");
		if sc != JsVal::Undef && !(is_finite(&sc) && num(&sc) > 0.0) {
			errors.push(format!("{id}: scale {}", text(&sc)));
			continue;
		}
		let holds = get(c, "holds");
		if holds != JsVal::Undef && (alen(&holds) as f64 != ff || !items(&holds).iter().all(|v| [0.0, 1.0, 2.0, 3.0].iter().any(|k| same(v, &n(*k))))) {
			errors.push(format!("{id}: holds wants {} entries of 0 to 3", ns(ff)));
			continue;
		}
		let mut i = 0;
		while i < alen(&quat) {
			let nq = hypot(&[at_n(&quat, i), at_n(&quat, i + 1), at_n(&quat, i + 2), at_n(&quat, i + 3)]);
			if (nq - 1.0).abs() > 1e-3 {
				errors.push(format!("{id}: quaternion {} has length {}", i / 4, to_fixed(nq, 4)));
				break;
			}
			i += 4;
		}
		let scale = num_or(&sc, 1.0);
		for f in 0..ff as usize {
			for jn in 1..17 {
				let pj = r.parent[jn] as usize;
				let a = (f * 17 + jn) * 3;
				let bq = (f * 17 + pj) * 3;
				let d = hypot(&[at_n(&pos, a) - at_n(&pos, bq), at_n(&pos, a + 1) - at_n(&pos, bq + 1), at_n(&pos, a + 2) - at_n(&pos, bq + 2)]);
				let rest = hypot(&[r.rest[jn][0] - r.rest[pj][0], r.rest[jn][1] - r.rest[pj][1], r.rest[jn][2] - r.rest[pj][2]]) * scale;
				stretch = max_of(&[stretch, (d - rest).abs()]);
			}
		}
	}
	if stretch > 0.005 {
		errors.push(format!("bone stretch {} m is over 0.005 m", to_fixed(stretch, 4)));
	}
	for p in items(&get(clip, "props")) {
		let pos = get(&p, "pos");
		let nn = alen(&pos) as f64 / 3.0;
		let by = get(&p, "by");
		if alen(&get(&p, "size")) != 3 || (nn != 1.0 && nn != ff) || alen(&get(&p, "quat")) as f64 != nn * 4.0 || (by != JsVal::Undef && (!matches!(by, JsVal::Arr(_)) || alen(&by) as f64 != nn)) {
			errors.push(format!("prop {}: size/pos/quat/by lengths", text(&get(&p, "id"))));
		}
		let shown = get(&p, "shown");
		if shown != JsVal::Undef && (alen(&shown) as f64 != ff || !items(&shown).iter().all(|v| same(v, &n(0.0)) || same(v, &n(1.0)))) {
			errors.push(format!("prop {}: shown wants {} entries of 0 or 1", text(&get(&p, "id")), ns(ff)));
		}
	}
	for l in items(&get(clip, "lines")) {
		let seg = get(&l, "segments");
		let nn = num(&seg);
		let points = get(&l, "points");
		if !(is_int(&seg) && nn > 0.0 && fnum(&l, "length") > 0.0 && fnum(&l, "thick") > 0.0) || alen(&points) as f64 != ff * (nn + 1.0) * 3.0 || !items(&points).iter().all(is_finite) {
			errors.push(format!("line {}: wants length, thick, segments and {} * (segments + 1) * 3 finite points", text(&get(&l, "id")), ns(ff)));
		}
		let (by, shown) = (get(&l, "by"), get(&l, "shown"));
		if (by != JsVal::Undef && alen(&by) as f64 != ff) || (shown != JsVal::Undef && (alen(&shown) as f64 != ff || !items(&shown).iter().all(|v| same(v, &n(0.0)) || same(v, &n(1.0))))) {
			errors.push(format!("line {}: by / shown want {} entries", text(&get(&l, "id")), ns(ff)));
		}
	}
	(errors.is_empty(), errors, stretch)
}

// ---- where an engine refusal is thrown: the JS file and line of its `new Error` template ----

const SOURCES: [(&str, &str); 10] = [
	("engine-simple/body-parts.js", include_str!("../../../../../../src/lowvis/engine-simple/body-parts.js")),
	("engine-simple/floor-place.js", include_str!("../../../../../../src/lowvis/engine-simple/floor-place.js")),
	("engine-simple/hand-touch.js", include_str!("../../../../../../src/lowvis/engine-simple/hand-touch.js")),
	("engine-simple/line.js", include_str!("../../../../../../src/lowvis/engine-simple/line.js")),
	("engine-simple/own-body.js", include_str!("../../../../../../src/lowvis/engine-simple/own-body.js")),
	("engine-simple/parts.js", include_str!("../../../../../../src/lowvis/engine-simple/parts.js")),
	("engine-simple/ride.js", include_str!("../../../../../../src/lowvis/engine-simple/ride.js")),
	("engine-simple/share.js", include_str!("../../../../../../src/lowvis/engine-simple/share.js")),
	("engine-simple/spec-layers.js", include_str!("../../../../../../src/lowvis/engine-simple/spec-layers.js")),
	("engine-simple/take.js", include_str!("../../../../../../src/lowvis/engine-simple/take.js")),
];
/// A template literal's pieces: text, or None for a `${...}`.
fn template_at(line: &str, start: usize) -> Option<Vec<Option<String>>> {
	let c: Vec<char> = line[start..].chars().collect();
	let mut out: Vec<Option<String>> = Vec::new();
	let mut lit = String::new();
	let mut i = 0;
	while i < c.len() {
		match c[i] {
			'`' => {
				if !lit.is_empty() {
					out.push(Some(lit));
				}
				return Some(out);
			}
			'\\' if i + 1 < c.len() => {
				lit.push(match c[i + 1] {
					'n' => '\n',
					't' => '\t',
					x => x,
				});
				i += 2;
			}
			'$' if i + 1 < c.len() && c[i + 1] == '{' => {
				if !lit.is_empty() {
					out.push(Some(std::mem::take(&mut lit)));
				}
				out.push(None);
				// skip the expression: braces, strings and nested templates
				let mut depth = 1;
				i += 2;
				let mut stack: Vec<char> = Vec::new();
				while i < c.len() && depth > 0 {
					let ch = c[i];
					if let Some(&q) = stack.last() {
						if ch == '\\' {
							i += 2;
							continue;
						}
						if q == '`' && ch == '$' && i + 1 < c.len() && c[i + 1] == '{' {
							stack.push('{');
							i += 2;
							continue;
						}
						if ch == q {
							stack.pop();
						} else if q == '{' && ch == '}' {
							stack.pop();
						} else if q == '{' && (ch == '"' || ch == '\'' || ch == '`') {
							stack.push(ch);
						}
						i += 1;
						continue;
					}
					match ch {
						'"' | '\'' | '`' => stack.push(ch),
						'{' => depth += 1,
						'}' => depth -= 1,
						_ => {}
					}
					i += 1;
				}
			}
			x => {
				lit.push(x);
				i += 1;
			}
		}
	}
	None
}
fn templates() -> &'static Vec<(String, Vec<Option<String>>)> {
	static T: std::sync::OnceLock<Vec<(String, Vec<Option<String>>)>> = std::sync::OnceLock::new();
	T.get_or_init(|| {
		let mut out = Vec::new();
		for (file, src) in SOURCES {
			for (k, line) in src.split('\n').enumerate() {
				let mut from = 0;
				while let Some(i) = line[from..].find("new Error(`").map(|x| x + from) {
					if let Some(t) = template_at(line, i + "new Error(`".len()) {
						out.push((format!("src/lowvis/{file}:{}", k + 1), t));
					}
					from = i + 1;
				}
			}
		}
		out
	})
}
fn glob(msg: &[char], pieces: &[Option<String>]) -> bool {
	match pieces.first() {
		None => msg.is_empty(),
		Some(Some(lit)) => {
			let l: Vec<char> = lit.chars().collect();
			msg.len() >= l.len() && msg[..l.len()] == l[..] && glob(&msg[l.len()..], &pieces[1..])
		}
		Some(None) => (0..=msg.len()).any(|k| glob(&msg[k..], &pieces[1..])),
	}
}
/// Where the JS throws an engine refusal of these words: `src/lowvis/<file>:<line>` of the template it matches with the
/// most literal text, or None.
pub fn where_of(message: &str) -> Option<String> {
	let msg: Vec<char> = message.chars().collect();
	let mut best: Option<(usize, String)> = None;
	for (at, t) in templates() {
		if glob(&msg, t) {
			let lit: usize = t.iter().map(|p| p.as_ref().map(|x| x.chars().count()).unwrap_or(0)).sum();
			if best.as_ref().is_none_or(|b| lit > b.0) {
				best = Some((lit, at.clone()));
			}
		}
	}
	best.map(|b| b.1)
}

// ---- compile and the offender search ----

/// One compile: the clip built and validated, or the engine's error.
#[derive(Clone)]
pub enum Compiled {
	Ok { clip: Box<Clip>, aux: Box<Aux>, aux_js: JsVal, parsed: JsVal, stretch: f64, build_ms: f64 },
	Err { error: String, where_: Option<String> },
}
impl Compiled {
	pub fn error(&self) -> Option<&str> {
		match self {
			Compiled::Err { error, .. } => Some(error),
			_ => None,
		}
	}
}
fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
	p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_default()
}
/// compile(spec, def, name).
pub fn compile_r(spec: &JsVal, def: &JsVal, name: &str) -> Compiled {
	let t0 = std::time::Instant::now();
	let written = spread(spec, vec![("demo", s(name))]);
	let built = std::panic::catch_unwind(|| cc_motion::m::engine::build_clip(&Spec::from_js(&written), &Def::from_js(def)));
	let built = match built {
		Ok(Ok(b)) => b,
		Ok(Err(Thrown::Refusal(m))) => {
			let w = where_of(&m);
			return Compiled::Err { error: m, where_: w };
		}
		Ok(Err(Thrown::Other(m))) => return Compiled::Err { error: m, where_: None },
		Err(p) => return Compiled::Err { error: format!("panicked: {}", panic_text(p)), where_: None },
	};
	let build_ms = round(t0.elapsed().as_secs_f64() * 1000.0 * 10.0) / 10.0;
	let parsed = cc_motion::js::parse(&serialize_clip(&built.clip, &built.clip.stats)).unwrap_or(JsVal::Undef);
	let (ok, errors, stretch) = validate_clip(&parsed);
	if !ok {
		return Compiled::Err { error: format!("the clip is not valid: {}", errors.join("; ")), where_: None };
	}
	let aux_js = built.aux.to_js();
	Compiled::Ok { clip: Box::new(built.clip), aux: Box::new(built.aux), aux_js, parsed, stretch, build_ms }
}
const SEARCH_MS: f64 = 3000.0;
const SEARCH_BUILDS: f64 = 60.0;
fn words_of(t: &str) -> Vec<String> {
	// /[a-z_][\w-]*/g on the lower-cased text
	let c: Vec<char> = t.to_lowercase().chars().collect();
	let mut out = Vec::new();
	let mut i = 0;
	while i < c.len() {
		if c[i].is_ascii_lowercase() || c[i] == '_' {
			let a = i;
			i += 1;
			while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '-') {
				i += 1;
			}
			out.push(c[a..i].iter().collect());
		} else {
			i += 1;
		}
	}
	out
}
fn frames_named(t: &str) -> Vec<f64> {
	// /\bframe (\d+)/g
	let c: Vec<char> = t.chars().collect();
	let mut out = Vec::new();
	let w = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
	let mut i = 0;
	while i + 6 <= c.len() {
		if c[i..i + 6].iter().collect::<String>() == "frame " && (i == 0 || !w(c[i - 1])) {
			let a = i + 6;
			let mut z = a;
			while z < c.len() && c[z].is_ascii_digit() {
				z += 1;
			}
			if z > a {
				out.push(c[a..z].iter().collect::<String>().parse::<f64>().unwrap_or(f64::NAN));
				i = z;
				continue;
			}
		}
		i += 1;
	}
	out
}
/// offender(spec, def, name, failed): the line naming the likely cause of an engine error.
pub fn offender_r(spec: &JsVal, def: &JsVal, name: &str, failed: Option<&Compiled>) -> String {
	let t0 = std::time::Instant::now();
	let elapsed = || t0.elapsed().as_secs_f64() * 1000.0;
	let mut builds = 0.0;
	let mut last = 0.0;
	let own;
	let failed = match failed {
		Some(f) => f,
		None => {
			own = compile_r(spec, def, name);
			builds += 1.0;
			last = elapsed();
			&own
		}
	};
	struct E {
		key: String,
		i: usize,
		a: JsVal,
	}
	let mut all: Vec<E> = Vec::new();
	for (key, acts) in entries(spec) {
		if let JsVal::Arr(list) = acts {
			for (i, a) in list.iter().enumerate() {
				all.push(E { key: key.clone(), i, a: a.clone() });
			}
		}
	}
	let show = |e: &E| format!("{}[{}] = {}", e.key, e.i, json(&e.a));
	let keys: Vec<String> = {
		let mut k: Vec<String> = Vec::new();
		for e in &all {
			if !k.contains(&e.key) {
				k.push(e.key.clone());
			}
		}
		k
	};
	let only = |list: &[usize]| -> JsVal {
		let mut sp = spread(spec, vec![]);
		for key in &keys {
			jsv::set(&mut sp, key, arr(list.iter().filter(|x| all[**x].key == *key).map(|x| all[*x].a.clone()).collect()));
		}
		sp
	};
	let (err_text, where_) = match failed {
		Compiled::Err { error, where_ } => (error.clone(), where_.clone().unwrap_or_default()),
		_ => (String::new(), String::new()),
	};
	let words = words_of(&err_text);
	let frames = frames_named(&err_text);
	let file: Vec<String> = {
		let lastp = where_.split('/').next_back().unwrap_or("");
		// .replace(/\.\w+:\d+$/, "")
		let mut base = lastp.to_string();
		if let Some(colon) = lastp.rfind(':') {
			let digits = &lastp[colon + 1..];
			if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
				let before = &lastp[..colon];
				if let Some(dot) = before.rfind('.') {
					let ext = &before[dot + 1..];
					if !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
						base = before[..dot].to_string();
					}
				}
			}
		}
		base.to_lowercase().split(['-', '_', '.']).map(|x| x.to_string()).collect()
	};
	let verb = |e: &E| { let v = jsv::at(&e.a, 1); if v.is_nullish() { String::new() } else { text(&v).to_lowercase() } };
	let named = |e: &E| -> f64 {
		let v = verb(e);
		(if frames.iter().any(|f| same(&n(*f), &jsv::at(&e.a, 0))) { 4.0 } else { 0.0 }) + (if !v.is_empty() && words.contains(&v) { 2.0 } else { 0.0 }) + (if !v.is_empty() && file.contains(&v) { 1.0 } else { 0.0 })
	};
	let mut ranked: Vec<(usize, f64, f64)> = all.iter().enumerate().map(|(nn, e)| (nn, named(e), if words.contains(&e.key.to_lowercase()) { 1.0 } else { 0.0 })).collect();
	sort_by(&mut ranked, |x, y| {
		let d = y.1 - x.1;
		if d != 0.0 { return d; }
		let d = y.2 - x.2;
		if d != 0.0 { return d; }
		x.0 as f64 - y.0 as f64
	});
	let mut order: Vec<usize> = (0..all.len()).collect();
	sort_by(&mut order, |x, y| num(&jsv::at(&all[*x].a, 0)) - num(&jsv::at(&all[*y].a, 0)));
	let reserve = ((order.len() as f64 + 1.0).log2()).ceil() + if ranked.first().is_some_and(|r| r.1 != 0.0) { 3.0 } else { 1.0 };
	let mut fails = |sp: &JsVal, builds: &mut f64, last: &mut f64| -> bool {
		let t = std::time::Instant::now();
		let r = compile_r(sp, def, name);
		*builds += 1.0;
		*last = t.elapsed().as_secs_f64() * 1000.0;
		r.error().is_some()
	};
	let room = |builds: f64, last: f64, extra: f64| builds + 1.0 + extra <= SEARCH_BUILDS && elapsed() + last * (1.0 + extra) <= SEARCH_MS;
	let mut single: Vec<(usize, f64, f64)> = Vec::new();
	let (mut tried, mut cut) = (0usize, false);
	for r in ranked.iter() {
		if single.len() >= 3 || (!single.is_empty() && r.1 < single[0].1) {
			break;
		}
		let extra = if !single.is_empty() || (tried == 0 && r.1 != 0.0) { 0.0 } else { reserve };
		if !room(builds, last, extra) {
			cut = true;
			break;
		}
		tried += 1;
		let without: Vec<usize> = (0..all.len()).filter(|k| *k != r.0).collect();
		if !fails(&only(&without), &mut builds, &mut last) {
			single.push(*r);
		}
	}
	let limit = format!("its limit ({} s or {} builds)", ns(SEARCH_MS / 1000.0), ns(SEARCH_BUILDS));
	let rest = |said: bool| -> String {
		if tried < all.len() {
			format!("; the spec was built without each of {tried} of the {} actions{}; the other {} were not tried{}", all.len(), if !cut && tried > 0 && ranked[tried - 1].1 != 0.0 { ", those the error's text or file names first" } else { "" }, all.len() - tried, if cut { format!(", to keep the search within {}", if said { "its limit".to_string() } else { limit.clone() }) } else { String::new() })
		} else {
			String::new()
		}
	};
	if !single.is_empty() {
		return format!("offending action (the spec compiles without it): {}{}", single.iter().map(|r| show(&all[r.0])).collect::<Vec<_>>().join(" | "), rest(false));
	}
	if !room(builds, last, 0.0) {
		return format!("offending action: not found; the search stopped at {limit} before the frame-order search{}", rest(true));
	}
	if fails(&only(&[]), &mut builds, &mut last) {
		return "offending action: none; the scene alone does not compile".into();
	}
	let at = if ranked.first().is_some_and(|r| r.1 != 0.0) { order.iter().position(|x| *x == ranked[0].0).map(|x| x as i64).unwrap_or(-1) } else { -1 };
	let mut first: Vec<i64> = if at < 0 { vec![] } else { vec![at + 1, at] };
	let (mut lo, mut hi) = (0i64, order.len() as i64);
	while hi - lo > 1 && room(builds, last, 0.0) {
		while !first.is_empty() && !(first[0] > lo && first[0] < hi) {
			first.remove(0);
		}
		let mid = if !first.is_empty() { first.remove(0) } else { (lo + hi) >> 1 };
		let list: Vec<usize> = order[..mid as usize].to_vec();
		if fails(&only(&list), &mut builds, &mut last) {
			hi = mid;
		} else {
			lo = mid;
		}
	}
	if hi - lo > 1 {
		return format!("offending action: not found; in frame order the first {lo} actions compile and the first {hi} do not; the search stopped at {limit} before it told which of {} to {} breaks the build{}", show(&all[order[lo as usize]]), show(&all[order[hi as usize - 1]]), rest(true));
	}
	format!("first offending action in frame order (the actions before it compile; later ones may fail the same way): {}{}", show(&all[order[hi as usize - 1]]), rest(false))
}

/// `compile(spec, def, name)`.
pub fn compile(spec: &JsVal, def: &JsVal, name: &JsVal) -> Res<JsVal> {
	Ok(match compile_r(spec, def, &text(name)) {
		Compiled::Ok { aux_js, parsed, stretch, build_ms, .. } => obj(vec![("aux", aux_js), ("parsed", parsed), ("valid", obj(vec![("ok", b(true)), ("errors", arr(vec![])), ("stretch", n(stretch))])), ("buildMs", n(build_ms))]),
		Compiled::Err { error, where_ } => obj(vec![("error", s(error)), ("where", where_.map(s).unwrap_or(JsVal::Undef))]),
	})
}

/// `offender(spec, def, name, failed)`.
pub fn offender(spec: &JsVal, def: &JsVal, name: &JsVal, failed: &JsVal) -> Res<JsVal> {
	let f = if truthy(failed) { Some(Compiled::Err { error: text(&get(failed, "error")), where_: get(failed, "where").str().map(|x| x.to_string()) }) } else { None };
	Ok(s(offender_r(spec, def, &text(name), f.as_ref())))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("compile", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let def: JsVal = call.arg(1);
			let name: JsVal = call.arg(2);
			let result_ = compile(&spec, &def, &name);
			call.done(result_)
		}),
		("offender", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let def: JsVal = call.arg(1);
			let name: JsVal = call.arg(2);
			let failed: JsVal = call.arg(3);
			let result_ = offender(&spec, &def, &name, &failed);
			call.done(result_)
		}),
	]
}
