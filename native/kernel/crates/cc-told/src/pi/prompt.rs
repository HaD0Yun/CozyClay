//! src/lowvis/pi/prompt.mjs (187 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_prompt
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): OFF, BODY_SCALE, VARIANTS.
//! Left to the host (not ported, PORT-told.md "Not ported"): specFormat, systemPrompt, sectionsOf.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

/// engine-simple/engine.js, read for its ON USE paragraphs as prompt.mjs reads the file.
const ENGINE_JS: &str = include_str!("../../../../../../src/lowvis/engine-simple/engine.js");
/// The frames a second has in a clip (clip.js CLIP_FPS).
pub const CLIP_FPS: f64 = 24.0;
/// BODY_SCALE: the Studio's limits of a character's scale (src/studio-elements.js character.scale).
pub const BODY_SCALE_MIN: f64 = 0.2;
pub const BODY_SCALE_MAX: f64 = 3.0;
/// The flags that can be switched off by name.
pub const OFF: [&str; 7] = ["pace", "turn", "tops", "body", "balance", "inside", "kinds"];
const VARIANTS: [&str; 9] = ["base", "lean", "patch", "reach", "noassist", "repeat", "kept", "tilt", "studio"];
/// FEATURES[variant] as (key, value) pairs in the JS's order.
fn features_of(variant: &str) -> Option<Vec<(&'static str, JsVal)>> {
	let t = |x: bool| JsVal::Bool(x);
	let lean = || ("text", s("lean"));
	Some(match variant {
		"base" => vec![("text", s("base")), ("inside", t(true))],
		"lean" => vec![lean()],
		"patch" => vec![lean(), ("edit", t(true))],
		"reach" => vec![lean(), ("edit", t(true)), ("reach", t(true))],
		"noassist" => vec![lean(), ("edit", t(true)), ("assist", t(false))],
		"repeat" | "kept" => vec![lean(), ("edit", t(true)), ("repeat", t(true))],
		"tilt" => vec![lean(), ("edit", t(true)), ("repeat", t(true)), ("tilt", t(true))],
		"studio" => vec![lean(), ("edit", t(true)), ("repeat", t(true)), ("tilt", t(true)), ("reach", t(true)), ("pace", t(true)), ("turn", t(true)), ("tops", t(true)), ("body", t(true)), ("balance", t(true)), ("words", t(true)), ("inside", t(true)), ("kinds", t(true))],
		_ => return None,
	})
}
/// The ON USE paragraphs of engine.js: (name, text).
fn on_use() -> Vec<(String, String)> {
	let lines: Vec<&str> = ENGINE_JS.split('\n').collect();
	let from = lines.iter().position(|l| l.starts_with("// ON USE"));
	let mut out: Vec<(String, String)> = Vec::new();
	let Some(from) = from else { return out };
	let mut name: Option<String> = None;
	for l in &lines[from + 1..] {
		if !l.starts_with("//") {
			break;
		}
		let head = l.strip_prefix("// ").and_then(|r| {
			let w: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
			if w.is_empty() {
				return None;
			}
			let rest = &r[w.len()..];
			rest.strip_prefix(": ").filter(|x| !x.contains(['\r', '\u{2028}', '\u{2029}'])).map(|x| (w.clone(), x.to_string()))
		});
		match head {
			Some((w, x)) if !l.starts_with("//  ") => {
				match out.iter_mut().find(|(k, _)| *k == w) {
					Some(e) => e.1 = x,
					None => out.push((w.clone(), x)),
				}
				name = Some(w);
			}
			_ => {
				if let Some(nm) = &name {
					let tail = l.strip_prefix("// ").or_else(|| l.strip_prefix("//")).unwrap_or(l);
					if let Some(e) = out.iter_mut().find(|(k, _)| k == nm) {
						e.1.push('\n');
						e.1.push_str(tail);
					}
				}
			}
		}
	}
	out
}
/// The first match of `\n<lead>[^\n]*\n[^\n]*` cut out of a text.
fn cut_two_lines(t: &str, lead: &str) -> String {
	let pat = format!("\n{lead}");
	let mut from = 0;
	while let Some(i) = t[from..].find(&pat).map(|k| k + from) {
		let a = i + pat.len();
		if let Some(e1) = t[a..].find('\n').map(|k| k + a) {
			let e2 = t[e1 + 1..].find('\n').map(|k| k + e1 + 1).unwrap_or(t.len());
			return format!("{}{}", &t[..i], &t[e2..]);
		}
		from = i + 1;
	}
	t.to_string()
}
/// noParts(text).
fn no_parts(t: &str) -> String {
	let t = cut_two_lines(t, "    A prop with parts (its drawn shape)");
	let t = cut_two_lines(&t, &format!("{}| {{on:propId, part, at?}}", " ".repeat(19)));
	let t = cut_two_lines(&t, &format!("{}| {{on:characterId, part, at?}}", " ".repeat(19)));
	t.replacen("{on, part?, at?, pitch:deg} (a place on a prop or a body as for a hand)", "{on, at?, pitch:deg} (a place on a prop as for a hand)", 1)
		.replacen("ride {on:propId, part?}", "ride {on:propId}", 1)
		.replacen("`to`: {on: propId, part?, at?}", "`to`: {on: propId, at?}", 1)
		.replacen("\n    (their drawn parts), and", ",\n    and", 1)
}
fn strip_lead(t: &str) -> String {
	t.trim_start_matches(is_space).to_string()
}
const LINE: &str = "\n- lines: per span between two fastened points of a line, taut (how much further apart they are than the line between them) or slack (its sag); a fastening that moved its point over 0.05 m in one frame; a point fastened under the floor; the line inside a prop.";
const TILT_DETAIL: &str = "\nIn pose: tilt: [pitch, roll], about: \"hips\" | \"feet\" | [x,y,z], shift: [x,y,z]   turns the whole figure, as it is posed, about one point, then moves it by shift (world metres). pitch > 0 tips it forward (90 = face down, 180 = upside down), roll > 0 tips it toward its own left; an angle may pass 360 for a full turn. about is the point that stays in place: the Hips joint (default), the floor between the feet, or a world point. Hand and foot targets given as world points or on props keep their place; body-frame targets and the feet of the body layer turn with the figure. tilt, about and shift keep their values until a later tilt or shift (a shift alone keeps the tilt and about); tilt: [0, 0] stands it up again. The floor does not hold a tilted figure: place it with shift.";
const MASS_DETAIL: &str = " mass: its kilograms. Held, it rests in the hand before it rises, comes nearer the body as mass x distance nears what the body carries (not where a pose places the hands) and leans the body away.";
fn body_detail() -> String {
	format!(" A character's scale is the size of its body, from {} to {}; at 1 it is the figure of CONVENTIONS. The engine multiplies every length that belongs to that body by it: its joints and feet, its steps, where it sits and lies, the space between a wrist and what the hand holds, the points of a hand that meet a surface, the most a hand moves per frame, every length the SPEC text gives as the engine's own. Lengths you write stay metres of the world, in the body frame too. tint is its colour, \"#rrggbb\". Left out, a character keeps the scale and tint it has; a new one has scale 1 and the default grey. The sheets draw each body at its scale, and in its tint when it has one (else in a colour of the sheet's own); the tool's bodies line says both.", ns(BODY_SCALE_MIN), ns(BODY_SCALE_MAX))
}
/// features(variant, off) on Rust values: the flags as a JS object, or the JS's Error.
pub fn feature_flags(variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	let v = if *variant == JsVal::Undef { s("base") } else { variant.clone() };
	let Some(f) = features_of(&text(&v)).filter(|_| matches!(v, JsVal::Str(_))) else {
		return throw(format!("variant: want one of {}, got {}", VARIANTS.join(", "), text(&v)));
	};
	let off: Vec<JsVal> = if *off == JsVal::Undef { Vec::new() } else { items(off) };
	let bad: Vec<String> = off.iter().filter(|k| !OFF.iter().any(|o| same(&s(*o), k))).map(text).collect();
	if !bad.is_empty() {
		return throw(format!("off: want any of {}, got {}", OFF.join(", "), bad.join(", ")));
	}
	Ok(obj(f.into_iter().filter(|(k, _)| !includes(&off, &s(*k))).collect()))
}
/// seenFrames(fps).
pub fn seen(fps: f64) -> f64 {
	(0.1 * fps - 1e-9).ceil()
}

/// `features(variant = "base", off = [])`.
pub fn features(variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	feature_flags(variant, off)
}

/// `manualPart(name, variant = "base", off = [])`.
pub fn manual_part(name: &JsVal, variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	let f = feature_flags(variant, off)?;
	let spec = on_use();
	let get_use = |k: &str| spec.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
	let parts = |t: &str| if truthy(&get(&f, "tops")) { t.to_string() } else { no_parts(t) };
	let name = text(name);
	Ok(match name.as_str() {
		"launch" => get_use("launch").map(s).unwrap_or(JsVal::Null),
		"line" => match get_use("line") {
			Some(l) => s(format!("{}\nIts rows (THE NUMBERS):{LINE}", parts(&l))),
			None => return throw("Cannot read properties of undefined (reading 'replace')".into()),
		},
		"mass" => s(strip_lead(MASS_DETAIL)),
		"tilt" => if truthy(&get(&f, "tilt")) { s(strip_lead(TILT_DETAIL)) } else { JsVal::Null },
		"body" => if truthy(&get(&f, "body")) { s(strip_lead(&body_detail())) } else { JsVal::Null },
		_ => JsVal::Null,
	})
}

/// `seenFrames(fps = CLIP_FPS)`.
pub fn seen_frames(fps: &JsVal) -> Res<JsVal> {
	Ok(n(seen(if *fps == JsVal::Undef { CLIP_FPS } else { num(fps) })))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("features", |call: &mut Call| {
			let variant: JsVal = call.arg(0);
			let off: JsVal = call.arg(1);
			let result_ = features(&variant, &off);
			call.done(result_)
		}),
		("manualPart", |call: &mut Call| {
			let name: JsVal = call.arg(0);
			let variant: JsVal = call.arg(1);
			let off: JsVal = call.arg(2);
			let result_ = manual_part(&name, &variant, &off);
			call.done(result_)
		}),
		("seenFrames", |call: &mut Call| {
			let fps: JsVal = call.arg(0);
			let result_ = seen_frames(&fps);
			call.done(result_)
		}),
	]
}
