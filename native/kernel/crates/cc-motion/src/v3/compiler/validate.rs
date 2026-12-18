//! src/motion3/compiler/validate.js: strict motion spec validation with exact messages, run before every compile.
//! Every problem found is listed at once, one per line (problems that differ only in their first index share a line),
//! so the agent fixes them in one edit.
use super::compile::{entries, truthy};
use super::seam;
use super::skeleton::Skeleton;
use super::validate_common::{is_finite, is_integer, is_object, is_plain, keys_of, merge_problems, text, Errs};
use super::validate_mend::mend_spec;
use super::validate_parts::{validate_parts, PartsOpts};
use super::vocab::{conventions, did_you_mean, fmt, is_map_channel, is_num_channel, is_pole_channel, is_vec3, is_vec_channel, map_channels, num_channels, range_of, suggest_field, vec_channels, FINGER_PRESETS};
use crate::js::JsVal;
use crate::math as jm;

const MAX_ERRORS: usize = 12;
const MAX_FOUND: usize = 60;

/// Channels other than the body's own: hinge channels, visible and level channels, channels a check names, spec.channels.
pub fn custom_channels(spec: &JsVal) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	let mut add = |s: String| {
		if !out.contains(&s) {
			out.push(s);
		}
	};
	for c in spec.get("channels").arr().unwrap_or(&[]) {
		add(text(c));
	}
	for (_, o) in entries(spec.get("objects")) {
		for f in ["channel", "visible", "level"] {
			if let Some(s) = o.get(f).str().filter(|s| !s.is_empty()) {
				add(s.to_string());
			}
		}
	}
	let c = spec.get("checks");
	let list = |v: &JsVal| -> Vec<JsVal> { v.arr().unwrap_or(&[]).iter().filter(|k| is_object(k)).cloned().collect() };
	for name in ["contacts", "orient", "below", "clearance"] {
		for k in list(c.get(name)) {
			if let Some(w) = k.get("when").str() {
				add(w.to_string());
			}
		}
	}
	for k in list(c.get("appear")) {
		if let Some(ch) = k.get("channel").str() {
			add(ch.to_string());
		}
	}
	out
}

fn check_value(errs: &mut Errs, at: &str, ch: &str, v: &JsVal) {
	if is_vec_channel(ch) {
		if !is_vec3(v) {
			return errs.err(format!("{at} {ch} must be [x, y, z] (3 finite numbers), got {}", fmt(v)));
		}
		let [x, y, z] = v.v3().unwrap();
		if is_pole_channel(ch) {
			let l = jm::hypot3(x, y, z);
			if l < 1e-6 {
				return errs.err(format!("{at} {ch} = {} has no direction; a pole is a {}", fmt(v), conventions::POLE));
			}
			if ch.starts_with("knee") && z < -0.7 * l {
				errs.err(format!("{at} {ch} = {} points backward; knees bend toward +z. A pole is a {}", fmt(v), conventions::POLE));
			}
		}
		if ch.starts_with("foot") && y < 0.04 {
			errs.err(format!("{at} {ch} y = {} puts the ankle into the floor; foot_* is the {}", jm::num_str(y), conventions::FOOT));
		}
		return;
	}
	if is_map_channel(ch) {
		if !is_plain(v) {
			return errs.err(format!("{at} {ch} must be {{ preset: weight }}, presets {}; got {}", FINGER_PRESETS.join(", "), fmt(v)));
		}
		for (p, w) in entries(v) {
			if !FINGER_PRESETS.contains(&p.as_str()) {
				errs.err(format!("{at} {ch} preset \"{p}\" is unknown{} (presets: {})", did_you_mean(&p, &FINGER_PRESETS), FINGER_PRESETS.join(", ")));
			} else if !w.num().is_some_and(|x| x.is_finite() && (0.0..=1.0).contains(&x)) {
				errs.err(format!("{at} {ch}.{p} must be a weight within 0..1, got {}", fmt(&w)));
			}
		}
		return;
	}
	let Some(x) = v.num().filter(|x| x.is_finite()) else {
		let conv = if ch == "yaw" {
			format!(" (degrees; {})", conventions::YAW)
		} else if ch.starts_with("fyaw") {
			format!(" ({})", conventions::FYAW)
		} else {
			String::new()
		};
		return errs.err(format!("{at} {ch} must be a finite number{conv}, got {}", fmt(v)));
	};
	if let Some((lo, hi, conv)) = range_of(ch) {
		if x < lo || x > hi {
			errs.err(format!("{at} {ch} = {} is outside {}..{} ({conv})", jm::num_str(x), jm::num_str(lo), jm::num_str(hi)));
		}
	}
}

fn list(v: &JsVal) -> Vec<JsVal> {
	v.arr().unwrap_or(&[]).to_vec()
}
fn last_of(r: &JsVal) -> JsVal {
	match r {
		JsVal::Arr(a) => a.get(1).cloned().unwrap_or(JsVal::Undef),
		other => other.clone(),
	}
}

/// The advice an "outside 0..frames-1" message ends with: the length every frame the spec names needs, and
/// frames: "auto" when that covers it.
fn past_end_advice(spec: &JsVal, frames: f64) -> String {
	let mut counted: Vec<f64> = list(spec.get("keys")).iter().map(|k| k.get("f").clone()).chain(list(spec.get("generators")).iter().map(|g| g.get("f0").clone())).filter(is_integer).map(|v| v.num().unwrap()).collect();
	let c = spec.get("checks");
	let mut windows: Vec<JsVal> = Vec::new();
	for n in ["contacts", "orient", "below"] {
		windows.extend(list(c.get(n)).iter().map(|k| last_of(k.get("when"))));
	}
	windows.extend(list(c.get("clearance")).iter().map(|k| last_of(k.get("frames"))));
	windows.extend(list(spec.get("goals")).iter().map(|g| last_of(g.get("at"))));
	let windows: Vec<f64> = windows.into_iter().filter(is_integer).map(|v| v.num().unwrap()).collect();
	let mut all = vec![frames - 1.0];
	all.extend(counted.iter().copied());
	all.extend(windows);
	let need = jm::max_of(&all) + 1.0;
	counted.insert(0, 0.0);
	let auto = jm::max_of(&counted) + 1.0 >= need;
	format!("; set frames >= {}{}", jm::num_str(need), if auto { " or frames: \"auto\"" } else { "" })
}

fn validate_keys(spec: &JsVal, errs: &mut Errs, frames: f64, past: &str) {
	let keys = spec.get("keys");
	if !matches!(keys, JsVal::Undef) && keys.arr().is_none() {
		return errs.err("spec.keys must be an array of { f, set, step? }".into());
	}
	let env = seam::env();
	let key_fields = env.fields("KEY_FIELDS");
	let key_fields_ref: Vec<&str> = key_fields.iter().map(String::as_str).collect();
	let anchors = keys_of(spec.get("anchors"));
	let custom = custom_channels(spec);
	let mut known: Vec<String> = vec_channels();
	known.extend(num_channels());
	known.extend(map_channels());
	known.extend(custom.iter().cloned());
	known.extend(anchors.iter().flat_map(|a| [format!("w_{a}_l"), format!("w_{a}_r")]));
	for (i, key) in list(keys).iter().enumerate() {
		let src = key.get("src");
		let name = if truthy(src) {
			let s = text(src);
			if s.starts_with("keys[") {
				s
			} else {
				format!("{s} key")
			}
		} else {
			format!("keys[{i}]")
		};
		if !truthy(key) || !is_object(key) {
			errs.err(format!("{name} must be {{ f, set, step? }}"));
			continue;
		}
		for field in keys_of(key) {
			if !key_fields.contains(&field) {
				errs.unknown(format!("{name} has unknown field \"{field}\"{}; a key is {{ f, set, step? }}", suggest_field(&field, &key_fields_ref)));
			}
		}
		if !is_integer(key.get("f")) {
			errs.err(format!("{name}.f must be an integer frame, got {}", fmt(key.get("f"))));
			continue;
		}
		let f = key.get("f").num().unwrap();
		if f < 0.0 || f > frames - 1.0 {
			errs.err(format!("{name}.f = {} is outside 0..{} (spec.frames {}){}", jm::num_str(f), jm::num_str(frames - 1.0), jm::num_str(frames), if f > 0.0 { past } else { "" }));
		}
		let at = format!("{name} (f{})", jm::num_str(f));
		let set = key.get("set");
		if !truthy(set) || !is_plain(set) {
			errs.err(format!("{at} needs set: {{ channel: value }}"));
			continue;
		}
		for (ch, v) in entries(set) {
			let w = ch.strip_prefix("w_").and_then(|r| r.strip_suffix("_l").or_else(|| r.strip_suffix("_r"))).filter(|n| !n.is_empty());
			if let Some(an) = w {
				if !anchors.iter().any(|a| a == an) {
					errs.err(format!("{at} sets {ch}, but there is no anchor \"{an}\"{}", did_you_mean(&ch, &known)));
				} else {
					check_value(errs, &at, &ch, &v);
				}
			} else if is_vec_channel(&ch) || is_num_channel(&ch) || is_map_channel(&ch) {
				check_value(errs, &at, &ch, &v);
			} else if custom.contains(&ch) || ch.ends_with("_vis") {
				if !is_finite(&v) {
					errs.err(format!("{at} {ch} must be a finite number, got {}", fmt(&v)));
				}
			} else {
				errs.err(format!("{at} sets unknown channel \"{ch}\"{}", did_you_mean(&ch, &known)));
			}
		}
		let step = key.get("step");
		let names: Vec<String> = match step {
			JsVal::Arr(a) => a.iter().map(text).collect(),
			JsVal::Str(s) => s.chars().map(|c| c.to_string()).collect(),
			_ => Vec::new(),
		};
		let set_keys = keys_of(set);
		for ch in names {
			if !set_keys.contains(&ch) {
				errs.err(format!("{at} step names \"{ch}\", which this key does not set"));
			}
		}
		if !matches!(step, JsVal::Undef) && step.arr().is_none() {
			errs.err(format!("{at} step must be an array of channel names"));
		}
	}
}

/// spec.flow: false, or { smooth?, lag?, overlap?, headLead? }.
fn validate_flow(flow: &JsVal, errs: &mut Errs) {
	if matches!(flow, JsVal::Undef | JsVal::Bool(false)) {
		return;
	}
	if !is_plain(flow) {
		return errs.err(format!("spec.flow must be false or {{ smooth?, lag?, overlap?, headLead? }}, got {}", fmt(flow)));
	}
	for k in keys_of(flow) {
		if !["smooth", "lag", "overlap", "headLead"].contains(&k.as_str()) {
			errs.unknown(format!("spec.flow has unknown field \"{k}\" (fields: smooth, lag, overlap, headLead)"));
		}
	}
	let smooth = flow.get("smooth");
	if !matches!(smooth, JsVal::Undef | JsVal::Bool(_)) {
		errs.err(format!("spec.flow.smooth must be true or false, got {}", fmt(smooth)));
	}
	let o = flow.get("overlap");
	if !matches!(o, JsVal::Undef | JsVal::Bool(_)) && !o.num().is_some_and(|x| x.is_finite() && (0.0..=2.0).contains(&x)) {
		errs.err(format!("spec.flow.overlap must be true, false or a scale 0..2, got {}", fmt(o)));
	}
	let h = flow.get("headLead");
	if !matches!(h, JsVal::Undef | JsVal::Bool(_)) && !(is_integer(h) && (0.0..=12.0).contains(&h.num().unwrap())) {
		errs.err(format!("spec.flow.headLead must be true, false or 0..12 whole frames, got {}", fmt(h)));
	}
	let frames_ok = |v: &JsVal| v.num().is_some_and(|x| x.is_finite() && (0.0..=6.0).contains(&x));
	let lag = flow.get("lag");
	if matches!(lag, JsVal::Undef | JsVal::Bool(false)) || frames_ok(lag) {
		return;
	}
	if !is_plain(lag) {
		return errs.err(format!("spec.flow.lag must be false, 0..6 frames or {{ spine?, head?, arms? }}, got {}", fmt(lag)));
	}
	for (k, v) in entries(lag) {
		if !["spine", "head", "arms"].contains(&k.as_str()) {
			errs.unknown(format!("spec.flow.lag has unknown field \"{k}\" (fields: spine, head, arms)"));
		} else if !frames_ok(&v) {
			errs.err(format!("spec.flow.lag.{k} must be 0..6 frames, got {}", fmt(&v)));
		}
	}
}

/// spec.look [{ f, at }] and spec.auto.
fn validate_auto(spec: &JsVal, errs: &mut Errs) {
	let a = spec.get("auto");
	if !matches!(a, JsVal::Undef | JsVal::Bool(false)) {
		if !is_plain(a) {
			errs.err(format!("spec.auto must be false or {{ knee?, foot?, arms?, look? }} (each true or false), got {}", fmt(a)));
		} else {
			for (k, v) in entries(a) {
				if !["knee", "foot", "arms", "look"].contains(&k.as_str()) {
					errs.unknown(format!("spec.auto has unknown field \"{k}\" (fields: knee, foot, arms, look)"));
				} else if !matches!(v, JsVal::Bool(_)) {
					errs.err(format!("spec.auto.{k} must be true or false, got {}", fmt(&v)));
				}
			}
		}
	}
	let look = spec.get("look");
	if matches!(look, JsVal::Undef) {
		return;
	}
	let Some(looks) = look.arr() else {
		return errs.err(format!("spec.look must be [{{ f, at }}] (or set look in a key), got {}", fmt(look)));
	};
	for (i, l) in looks.iter().enumerate() {
		if !truthy(l) || !is_object(l) || !is_integer(l.get("f")) {
			errs.err(format!("spec.look[{i}] must be {{ f: frame, at }}, got {}", fmt(l)));
			continue;
		}
		let at = l.get("at");
		let named = at.str().is_some_and(|s| ["object:", "anchor:"].iter().any(|p| s.starts_with(p) && s.len() > p.len()));
		let ok = matches!(at, JsVal::Null) || is_vec3(at) || named;
		if !ok {
			errs.err(format!("spec.look[{i}].at must be \"object:<id>\", \"anchor:<name>\", [x, y, z] or null, got {}", fmt(at)));
		} else if let Some(name) = at.str().and_then(|s| s.strip_prefix("anchor:")) {
			if !truthy(spec.get("anchors").get(name)) {
				errs.err(format!("spec.look[{i}].at names anchor \"{name}\", which spec.anchors does not have"));
			}
		}
	}
}

/// validateSpec's options: the rig and scene (checked when given), lenient (unknown fields ignored), problems found
/// before (listed first), notes (the slips mended in place, one line each; without notes every slip is refused).
pub struct SpecOpts<'a> {
	pub sk: Option<&'a Skeleton>,
	pub scene: &'a JsVal,
	pub lenient: bool,
	pub problems: Vec<String>,
	pub notes: Option<&'a mut Vec<String>>,
}

/// Err("MOTION_SPEC_INVALID: ...") listing every problem.
pub fn validate_spec(spec: &mut JsVal, opts: SpecOpts) -> Result<(), String> {
	let mut errs = Errs { errors: opts.problems, lenient: opts.lenient, max_found: MAX_FOUND };
	if !truthy(spec) || !is_object(spec) {
		return Err("MOTION_SPEC_INVALID: spec must be an object".into());
	}
	if let Some(notes) = opts.notes {
		mend_spec(spec, notes);
	}
	let spec: &JsVal = spec;
	let env = seam::env();
	if spec.get("schema").str() != Some("cozyclay.motion-spec.v1") {
		errs.err(format!("spec.schema must be \"cozyclay.motion-spec.v1\", got {}", fmt(spec.get("schema"))));
	}
	let spec_fields = env.fields("SPEC_FIELDS");
	for k in keys_of(spec) {
		if !spec_fields.contains(&k) {
			errs.unknown(format!("spec.{k} is not a spec field{} (fields: {})", did_you_mean(&k, &spec_fields), spec_fields.join(", ")));
		}
	}
	let fps = spec.get("fps");
	if !matches!(fps, JsVal::Undef) && fps.num() != Some(24.0) {
		errs.err(format!("spec.fps must be 24, the timeline rate, got {}", fmt(fps)));
	}
	validate_flow(spec.get("flow"), &mut errs);
	validate_auto(spec, &mut errs);
	let fill = spec.get("fill");
	if !matches!(fill, JsVal::Undef | JsVal::Bool(_)) {
		errs.err(format!("spec.fill must be true or false (false: motion.compile does not fill between key poses with MotionBricks), got {}", fmt(fill)));
	}
	let frames = spec.get("frames");
	let whole = is_integer(frames);
	if !whole || frames.num().unwrap() < 1.0 || frames.num().unwrap() > 20000.0 {
		errs.err(format!("spec.frames must be an integer 1..20000 or \"auto\", got {}", fmt(frames)));
	}
	let n = if whole { frames.num().unwrap() } else { 20000.0 };
	let past = if whole { past_end_advice(spec, n) } else { String::new() };
	validate_keys(spec, &mut errs, n, &past);
	validate_parts(spec, &mut errs, &PartsOpts { sk: opts.sk, scene: opts.scene, frames: n, past: &past });
	if errs.errors.is_empty() {
		return Ok(());
	}
	let lines = merge_problems(&errs.errors);
	let more = lines.len() > MAX_ERRORS || errs.errors.len() >= MAX_FOUND;
	let shown = lines.iter().take(MAX_ERRORS).cloned().collect::<Vec<_>>().join("\n");
	let tail = if more {
		format!("\n({}{} more problems not listed)", if lines.len() > MAX_ERRORS { (lines.len() - MAX_ERRORS).to_string() } else { "more".into() }, if errs.errors.len() >= MAX_FOUND { "+" } else { "" })
	} else {
		String::new()
	};
	Err(format!("MOTION_SPEC_INVALID: {shown}{tail}"))
}
