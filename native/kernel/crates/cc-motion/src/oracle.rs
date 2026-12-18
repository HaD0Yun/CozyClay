//! The whole-engine oracle's Rust side: the same files oracle.mjs writes for the JS engine, from this crate's engine,
//! so tools/oracle/compare.mjs holds the two to each other pair by pair (PORT-MOTION.md). The checks and told lines
//! read the clip as the motion tool does: serialized by clip.js serializeClip (5 decimals) and parsed again.
use std::fmt::Write as _;
use std::path::Path;

use crate::js::{self, FromJs, JsVal, ToJs};
use crate::math::round;
use crate::types::{Built, Clip, Def, Spec, Thrown};

/// clip.js serializeClip then JSON.parse: tracks rounded to 5 decimals (`Math.round(v * 1e5) / 1e5` of the float32),
/// a scale of 1 left out, typed arrays as plain arrays; JSON writes -0 as 0 and a value that is not finite as null.
pub fn parsed_clip(clip: &Clip) -> JsVal {
	let r = |v: &[f32]| JsVal::array(v.iter().map(|x| json_num(round(*x as f64 * 1e5) / 1e5)).collect());
	let nums = |v: &[u8]| JsVal::array(v.iter().map(|x| JsVal::Num(*x as f64)).collect());
	let mut f: Vec<(String, JsVal)> = Vec::new();
	let full = clip.to_js();
	for (k, v) in match &full {
		JsVal::Obj(x) => x.to_vec(),
		_ => Vec::new(),
	} {
		if !["characters", "props", "lines"].contains(&k.as_str()) {
			f.push((k, plain(&v)));
		}
	}
	f.push(("characters".into(), JsVal::array(clip.characters.iter().map(|c| {
		let mut o = vec![("id".to_string(), c.id.to_js())];
		if let Some(s) = c.scale.filter(|s| *s != 1.0) {
			o.push(("scale".into(), json_num(s)));
		}
		if let Some(t) = &c.tint {
			o.push(("tint".into(), t.to_js()));
		}
		o.push(("pos".into(), r(&c.pos)));
		o.push(("quat".into(), r(&c.quat)));
		if let Some(h) = &c.holds {
			o.push(("holds".into(), nums(h)));
		}
		if let Some(t) = &c.turns {
			o.push(("turns".into(), plain(t)));
		}
		if let Some(t) = &c.touches {
			o.push(("touches".into(), plain(t)));
		}
		JsVal::object(o)
	}).collect())));
	f.push(("props".into(), JsVal::array(clip.props.iter().map(|p| {
		let mut o = vec![("id".to_string(), p.id.to_js()), ("size".into(), plain(&p.size.to_js()))];
		if let Some(s) = &p.shape {
			o.push(("shape".into(), s.to_js()));
		}
		o.push(("pos".into(), r(&p.pos)));
		o.push(("quat".into(), r(&p.quat)));
		if let Some(b) = &p.by {
			o.push(("by".into(), b.to_js()));
		}
		if let Some(s) = &p.shown {
			o.push(("shown".into(), nums(s)));
		}
		JsVal::object(o)
	}).collect())));
	if let Some(lines) = &clip.lines {
		f.push(("lines".into(), JsVal::array(lines.iter().map(|l| {
			let mut o = vec![("id".to_string(), l.id.to_js()), ("length".into(), json_num(l.length)), ("thick".into(), json_num(l.thick)), ("segments".into(), JsVal::Num(l.segments as f64)), ("points".into(), r(&l.points)), ("by".into(), l.by.to_js())];
			if let Some(s) = &l.shown {
				o.push(("shown".into(), nums(s)));
			}
			JsVal::object(o)
		}).collect())));
	}
	JsVal::object(f)
}

/// A number as JSON.parse(JSON.stringify(x)) gives it back.
fn json_num(x: f64) -> JsVal {
	if !x.is_finite() {
		JsVal::Null
	} else if x == 0.0 {
		JsVal::Num(0.0)
	} else {
		JsVal::Num(x)
	}
}
/// A value as JSON.parse(JSON.stringify(v)) gives it back.
fn plain(v: &JsVal) -> JsVal {
	match v {
		JsVal::Num(x) => json_num(*x),
		JsVal::Arr(a) => JsVal::array(a.iter().map(|x| if *x == JsVal::Undef { JsVal::Null } else { plain(x) }).collect()),
		JsVal::Typed(_, values) => JsVal::object(values.iter().enumerate().map(|(i, x)| (i.to_string(), json_num(*x))).collect()),
		JsVal::Obj(f) => JsVal::object(f.iter().filter(|(_, x)| !matches!(x, JsVal::Undef | JsVal::Fn(..))).map(|(k, x)| (k.clone(), plain(x))).collect()),
		JsVal::Map(_) | JsVal::Set(_) => JsVal::object(Vec::new()),
		other => other.clone(),
	}
}

/// One pair's output record, as oracle.mjs writes it: { id, clip, aux, checks, told } or { id, error, thrown }.
pub fn run_pair(id: &str, def: &JsVal, spec: &JsVal) -> JsVal {
	let mut written = spec.clone();
	if let JsVal::Obj(f) = &mut written {
		f.retain(|(k, _)| k != "demo");
		f.push(("demo".into(), JsVal::Str(id.to_string())));
	}
	let built = std::panic::catch_unwind(|| crate::m::engine::build_clip(&Spec::from_js(&written), &Def::from_js(def)));
	let record = |r: Result<JsVal, Thrown>| -> JsVal {
		match r {
			Ok(v) => v,
			Err(Thrown::Refusal(m)) => JsVal::object(vec![("id".into(), JsVal::Str(id.into())), ("error".into(), JsVal::Str(m)), ("thrown".into(), JsVal::Str("Error".into()))]),
			Err(Thrown::Other(m)) => JsVal::object(vec![("id".into(), JsVal::Str(id.into())), ("error".into(), JsVal::Str(m)), ("thrown".into(), JsVal::Str("Rust".into()))]),
		}
	};
	let built: Built = match built {
		Ok(Ok(b)) => b,
		Ok(Err(e)) => return record(Err(e)),
		Err(p) => return record(Err(Thrown::Other(format!("panicked: {}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())))),
	};
	let parsed = parsed_clip(&built.clip);
	let after = std::panic::catch_unwind(|| -> Result<JsVal, Thrown> {
		let checks = crate::m::checks::check_clip(&parsed, &built.aux)?;
		let air = crate::m::air_told::air_lines(&parsed, &built.aux)?;
		let legs = crate::m::legs_told::leg_lines(&parsed, &built.aux)?;
		let lines = crate::m::line_told::line_lines(&parsed, &built.aux)?;
		Ok(JsVal::object(vec![
			("id".into(), JsVal::Str(id.into())),
			("clip".into(), built.clip.to_js()),
			("aux".into(), built.aux.to_js()),
			("checks".into(), checks.to_js()),
			("told".into(), JsVal::object(vec![("air".into(), air.to_js()), ("legs".into(), legs.to_js()), ("lines".into(), lines.to_js())])),
		]))
	});
	match after {
		Ok(r) => record(r),
		Err(_) => record(Err(Thrown::Other("panicked in the checks or told lines".into()))),
	}
}

/// Runs a corpus (pairs.jsonl: { id, def, spec } a line) into an out dir oracle.mjs's way: pairs/<k>.json (typed arrays
/// inline, so no .bin) and index.json. -> (pairs, errors).
pub fn run_corpus(pairs: &Path, out: &Path, only: Option<&str>) -> Result<(usize, usize), String> {
	let text = std::fs::read_to_string(pairs).map_err(|e| format!("{}: {e}", pairs.display()))?;
	std::fs::create_dir_all(out.join("pairs")).map_err(|e| e.to_string())?;
	let mut index = String::from("[");
	let (mut n, mut errors) = (0, 0);
	for (k, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
		let pair = js::parse(line)?;
		let id = pair.get("id").str().unwrap_or("").to_string();
		if only.is_some_and(|o| match o.strip_prefix('@').and_then(|r| r.split_once('-')) {
			Some((a, b)) => k < a.parse().unwrap_or(0) || k >= b.parse().unwrap_or(usize::MAX),
			None => !id.contains(o),
		}) {
			continue;
		}
		let rec = run_pair(&id, pair.get("def"), pair.get("spec"));
		let name = format!("{k:05}");
		std::fs::write(out.join("pairs").join(format!("{name}.json")), js::to_json(&rec).to_json()).map_err(|e| e.to_string())?;
		let error = rec.get("error").str().map(|s| s.chars().take(200).collect::<String>());
		if n > 0 {
			index.push(',');
		}
		let frames = pair.get("def").get("frames").num().unwrap_or(0.0);
		let _ = write!(index, "{}", cc_doc::json::Value::Obj(vec![("k".into(), cc_doc::json::Value::str(name)), ("id".into(), cc_doc::json::Value::str(id)), ("frames".into(), cc_doc::json::Value::num(frames))].into_iter().chain(error.clone().map(|e| ("error".to_string(), cc_doc::json::Value::str(e)))).collect()).to_json());
		n += 1;
		if error.is_some() {
			errors += 1;
		}
	}
	index.push(']');
	std::fs::write(out.join("index.json"), index).map_err(|e| e.to_string())?;
	Ok((n, errors))
}
