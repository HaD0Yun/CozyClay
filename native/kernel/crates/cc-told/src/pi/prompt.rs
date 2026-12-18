//! src/lowvis/pi/prompt.mjs (187 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_prompt
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): OFF, BODY_SCALE, VARIANTS.
//! specFormat, systemPrompt and sectionsOf were left to the host at first; they are ported at the end of this file
//! (spec_format, system_prompt, sections_of), so the motion writer's session reads its prompt from the kernel.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

/// The engine's manual (engine-manual.txt: the SPEC FORMAT block and its ON USE paragraphs), read as prompt.mjs read the
/// header comment of the JS engine.
const ENGINE_JS: &str = include_str!("engine-manual.txt");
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

// ---- the system prompt (prompt.mjs specFormat, systemPrompt, sectionsOf) ----

// The balance assist (cc-motion m/balance.rs, LOWVIS_BALANCE_ASSIST=1): with it on, the SPEC's sentence of what moves a
// body to keep its balance says what the assist does and leaves alone. The caller says whether it is on (`assist`), as
// the engine that compiles reads it.
const HELD: &str = "only a held mass or the reach assist moves a body to keep its balance (where";
const ASSISTED: &str = "a held mass or the reach assist moves a body to keep its balance, and a body that stands still on the floor with its centre of mass outside its supports (soles on the floor, a hand on a target there) has its pelvis moved toward over them, less where a hand would leave its target; not with a hand, elbow or foot on a prop, a world point or another body, a prop riding it, in a push, a tilt or a deep crouch (where";

/// specFormat(): the engine's SPEC FORMAT block without the comment marks (assist: the balance assist is on).
pub fn spec_format(assist: bool) -> Res<String> {
	let lines: Vec<&str> = ENGINE_JS.split('\n').collect();
	let from = lines.iter().position(|l| l.starts_with("// SPEC FORMAT"));
	let to = from.and_then(|f| lines.iter().enumerate().position(|(i, l)| i > f && (!l.starts_with("//") || l.starts_with("// ON USE"))));
	let (Some(from), Some(to)) = (from, to) else {
		return throw("engine.js: the SPEC FORMAT header comment was not found".into());
	};
	let text = lines[from..to].iter().map(|l| l.strip_prefix("// ").or_else(|| l.strip_prefix("//")).unwrap_or(l)).collect::<Vec<_>>().join("\n");
	Ok(if assist { text.replacen(HELD, ASSISTED, 1) } else { text })
}

const REACH: &str = "\n- hand, foot, elbow off its target: how far a wrist (where its target is on a surface, the point of the hand that meets it), an ankle or an elbow is from the point its action gave it, on the frames after that action's blend has ended, told when over 10 mm (an elbow only its wrist's own target holds: once, and again when that has changed by over 10 mm); the note names the side, the action, on how many frames it is over 10 mm off, and what holds the limb on its worst frame, from what the engine knows there, the largest part of the miss first. A reason that starts with \"why:\" lies in the spec (where the body, the target or the timing is, or another target of the same arm); one that starts with \"engine limit:\" is a miss, or most of one, that nothing the engine knows accounts for.";
const REPEAT: &str = "\nAny list: repeat {len, times}   the actions of this id from this frame up to len frames later play times times in a row: the engine copies them to +len, +2 * len and so on. Write the span once.";
const TILT: &str = "\nIn pose: tilt: [pitch, roll], about: \"hips\" | \"feet\" | [x,y,z], shift: [x,y,z]   turns the whole figure, as it is posed, about one point, then moves it by shift (world metres). pitch > 0 tips it forward (90 = face down, 180 = upside down), roll > 0 tips it toward its own left (detail on use).";
const MASS: &str = " mass: its kilograms (detail on use).";
const TURN: &str = " turn: degrees about Y; at 0 its d side lies along Z, at 90 along X.";
fn body_short() -> String {
	format!(" A character's scale is the size of its body, from {} to {}, at 1 the figure of CONVENTIONS; tint is its colour, \"#rrggbb\" (detail on use).", ns(BODY_SCALE_MIN), ns(BODY_SCALE_MAX))
}
/// m(v): v.toFixed(2).
fn m2(v: f64) -> String {
	fixed(v, 2)
}
/// The reference figure's sizes (rig17.js): hips, shoulder, arm, head.
fn figure_sizes() -> (f64, f64, f64, f64) {
	use cc_motion::rig::{j, rig};
	let r = rig();
	(r.rest[j::HIPS][1], r.rest[j::LEFT_ARM][1], (r.rest[j::LEFT_HAND][0] - r.rest[j::LEFT_ARM][0]).abs(), r.tip("Head")[1])
}
fn sizes(b: f64) -> String {
	let (hips, shoulder, arm, head) = figure_sizes();
	format!("It stands {} m tall, Hips joint {} m and shoulders {} m over the floor, {} m from shoulder to wrist. That is the engine's reference figure ({} m tall) times {}: every length the SPEC text and the tool's lines give as the engine's own is the reference figure's, and the engine multiplies it by {}, as it does every length of the body.", m2(head * b), m2(hips * b), m2(shoulder * b), m2(arm * b), m2(head), ns(b), ns(b))
}
const PARTS: &str = " parts (told by the Studio's scene and the tool, not written by you): the shape the Studio draws for a prop when it is not its box, as boxes { name, at: centre from the prop's centre, size, turn?: [x, y, z] degrees } in the prop's own frame; the tool sets them on your scene on every call and tells you when they change.";
/// r3(v): Number((|v| < 5e-4 ? 0 : v).toFixed(3)) as a JS number's text.
fn r3(v: f64) -> String {
	let x = if v.abs() < 5e-4 { 0.0 } else { v };
	ns(fixed(x, 3).parse::<f64>().unwrap_or(f64::NAN))
}
/// BODY_PARTS(look): a body's drawn parts of the look, at scale 1.
fn body_parts_text(look: &JsVal) -> String {
	let list = cc_motion::m::body_parts::parts_of(look);
	let b = crate::studio::figure::look_body_n(look);
	let bx = |p: &cc_motion::m::body_parts::Part| format!("[{}] [{}]", p.c.iter().map(|v| r3(v * b)).collect::<Vec<_>>().join(", "), p.h.iter().map(|v| r3(2.0 * v * b)).collect::<Vec<_>>().join(", "));
	let mirror = |p: &cc_motion::m::body_parts::Part| {
		let left = p.name.strip_prefix("Right").map(|r| format!("Left{r}")).unwrap_or_else(|| p.name.clone());
		match list.iter().find(|q| q.name == left) {
			Some(l) => p.name.starts_with("Right") && (0..3).all(|k| (l.c[k] * if k > 0 { 1.0 } else { -1.0 } - p.c[k]).abs() * b < 5e-4 && (l.h[k] - p.h[k]).abs() * b < 5e-4),
			None => false,
		}
	};
	let told: Vec<&cc_motion::m::body_parts::Part> = list.iter().filter(|p| !mirror(p)).collect();
	let mirrored = told.len() < list.len();
	format!(" A body's drawn parts, named for their joints, each as its centre from the joint and its size in the joint's frame (as {{joint, at}}), at scale 1 (times the body's scale; hands are no parts): {}{}.", told.iter().map(|p| format!("{} {}", p.name, bx(p))).collect::<Vec<_>>().join("; "), if mirrored { "; a Right part is its Left one with x negated" } else { "" })
}
const TOPS: &str = "\nsit {height}: sits at that height over the floor, about 0.33 m behind where the figure stands, with no prop; with on as well: at that height instead of the prop's top.";
fn inside_rows() -> String {
	format!("\n- inside: how deep a body (its drawn parts, the hands left out) or a prop with moves: true is inside another prop, told when deeper than 25 mm (times the body's scale) on {} frames or more, or on the clip's first or last frame. The first answer with such a line says what it measures and leaves out.", ns(seen(CLIP_FPS)))
}
fn gaps_rows() -> String {
	let k = ns(seen(CLIP_FPS));
	format!("\n- to the drawn: a hand, a foot, standing feet or a seat your spec puts on a prop with parts, told when it ends more than 30 mm (times the body's scale) from the nearest part on {k} frames or more, with that part; a seat floats over or sinks into the part top under the hips.\n- on a drawn body: a hand or foot your spec puts on a body, or a prop riding a joint, inside a drawn part past 25 mm or off the body past 30 mm, and an arm through its own body or a body through another past 25 mm (times the body's scale), on {k} frames or more, with the part.")
}
const HOLLOW: &str = " hollow: true marks a prop that things may be inside: it is left out of the inside numbers.";
fn kinds() -> String {
	format!(" A prop the Studio lists with kind is a Studio object that has no box of its own (an effect, a light, a group of objects; kind says which): a {} m box centred on its place, hollow. A motion moves it as any prop (a hand holds it, ride puts it on a joint or a prop, keys move it) and the Studio object goes with the box's centre on every frame, keeping its kind and its own turn against the box. Every prop you add is a plain box, ball or line.", ns(crate::studio::scene::POINT))
}
/// Math.round as JS rounds (half up).
fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}
fn bal() -> String {
	format!("\n- at rest: centre of mass outside its supports: on the frames where a body is at rest, how far its centre of mass, dropped to the floor, lies outside the area its supports span, told when over {} mm times its scale. The first answer with such a line says what counts as rest and as a support.", ns(js_round(crate::pi::balance::BALANCE.outside * 1000.0)))
}
fn jumps() -> String {
	use crate::lowvis::jumps::{JUMP, RIDE_TURN};
	format!("\n- jump between two frames: a body's Hips joint or a moving prop, within a frame of a key (its frame or the frame its over ends), steps far from its steps before and after (a stop of one frame inside a move, a hop): told over {} cm (times the body's scale), not for a key of its own with over 0 or 1. A ride's way to its at: its own row, over {} cm or {} deg a frame on the carrier.", ns(JUMP * 100.0), ns(JUMP * 100.0), ns(RIDE_TURN))
}
const PACE: &str = "\n- travel: for every stretch of walk, run or push, the distance, the speed and the steps per minute it came out as.";
fn air() -> String {
	let a = cc_doc::json::parse(cc_motion::m::air_told::AIR_JSON).expect("AIR_JSON parses");
	let k = |name: &str| ns(a.get(name).and_then(|v| v.as_f64()).unwrap_or(f64::NAN));
	format!("\n- air: for every launch, the frames in the air, how high the hips rose, their speed as they left and came down and where, the push before it, from the hips' lowest point in the 0.6 s before (a human's in captured jumps: about {} m/s2), and the most their upward speed changes in one frame over that push and over the give after it, where over {} m/s (a human's: up to {}); the same but the push for every other stretch with both feet over {} m off the floor and every prop's box where the hips rise over {} m and that speed changes by over {} m/s in one frame as they leave or come down (these three times the body's scale).", ns(js_round(cc_motion::m::air::PUSH)), k("most"), k("most"), k("off"), k("rise"), k("jolt"))
}
const WORDS: &str = "\n\nTHE REQUEST\nIt starts with two marked texts. USER'S WORDS is the user's message exactly as they typed it: the user judges the motion against it. STUDIO AGENT'S NOTE is from the agent that called you: which characters and objects, what to keep. Either may be missing. The lines after them come from the Studio itself: pictures, the scene, your last motion.";
const EDIT: &str = " To change actions or scene entries send edit, not spec: { <id>: [[frame, verb, options], ...] } replaces the action of that id that has the same frame and verb, or adds it; [frame, verb, null] removes it; several of one frame and verb in their order. { <id>: { field: value } } sets fields of that character or prop (or adds it); <id>: null takes it out; frames: n sets the length.";
const EACH: &str = "Each has the frame of its worst value, after \"also\" the other times it happens, and, after the first compile, the previous value of that same time ([new] when it was not there) and a mark when it got worse; a spike (a value past the check's own limit) that was a spike before also says for how many compiles in a row it has been one (a call that only looks, with the scene and spec unchanged, does not count). Numbers and pictures are information, not a gate.";
fn numbers(text_: &str) -> String {
	if text_ == "base" {
		format!("{EACH}\n- foot slide: how far a planted foot drifts; near 0 is right.\n- lowest foot point, lowest joint: below 0 is under the floor.\n- carry: wrist to the surface of a carried or pushed prop; about 30 mm is a hand on it, more is a gap, below 0 is inside.\n- prop in one hand: how much it slips in the grip. cut: blade to target at the frame a keyed prop starts to move. release: speed and jumps when a prop is let go into a roll.\n- fastest head turn, elbow, wrist: a high value is a snap; right for a strike, wrong in a calm move.")
	} else {
		format!("Only where the result differs from what you asked; a call with no such difference has no numbers. {EACH}\n- carry: wrist to the surface of a carried or pushed prop; about 30 mm is a hand on it, more is a gap, below 0 is inside.\n- prop in one hand: how much it slips in the grip. cut: blade to target at the frame a keyed prop starts to move. place: how far from its target a prop is let go.")
	}
}
fn work(text_: &str) -> &'static str {
	if text_ == "base" {
		"1. Send the scene and the spec. Read the numbers and the pictures. Fix what is wrong or does not read, and change only that.\n2. Stop when the action reads and you can name no defect in it. Fix a defect you can name; when two fixes have not removed it, it is the engine's: leave it and name it in the Missing line."
	} else {
		"1. Send the scene and the spec. Read the numbers and the pictures. Fix what came out different from what you asked or does not read, and change only that.\n2. Stop when the action reads. A difference that two fixes have not removed (a spike says 3 compiles in a row) is the engine's: leave it and name it in the Missing line."
	}
}
const ON_USE: &str = " A word marked (detail on use) has its detail told once: with the request when the scene or the motion you start from has it, else in the answer to the first call whose scene or spec has it.";
const REPORT: &str = "3. Then send report, missing and install with your last call (the tool says what each is).";
const GATE: &str = "Numbers and pictures are information, not a gate.";
const FIELDS_GATE: &str = "Numbers and pictures are information; the one gate is the report's (its field says when it is taken).";

/// The variant names (VARIANTS), in the JS's order.
pub fn variants() -> &'static [&'static str] {
	&VARIANTS
}

/// `systemPrompt(variant = "base", off = [], body = 1, look = null)`: the system prompt of a variant without the flags
/// in off. body: the figure at scale 1 as a share of the rig's own body (any value that is not a number over 0 is 1);
/// look: the look the Studio draws (its drawn parts, with tops). assist: the balance assist is on (specFormat).
pub fn system_prompt(variant: &JsVal, off: &JsVal, body: &JsVal, look: &JsVal, assist: bool) -> Res<String> {
	let f = feature_flags(variant, off)?;
	let on = |k: &str| truthy(&get(&f, k));
	let b = match body {
		JsVal::Num(x) if x.is_finite() && *x > 0.0 => *x,
		JsVal::Undef => 1.0,
		_ => 1.0,
	};
	let ftext = text(&get(&f, "text"));
	let (hips, shoulder, arm, head) = figure_sizes();
	let conventions = if b == 1.0 { format!("It stands {} m tall, Hips joint {} m and shoulders {} m over the floor, {} m from shoulder to wrist.", m2(head), m2(hips), m2(shoulder), m2(arm)) } else { sizes(b) };
	let spec = if on("tops") { spec_format(assist)?.replacen("sit {on:propId}", "sit {on:propId} | sit {height}", 1) } else { no_parts(&spec_format(assist)?) };
	let opt = |c: bool, t: &str| if c { t.to_string() } else { String::new() };
	let scene_props = format!("{}{}{}{}{}", opt(on("inside"), HOLLOW), opt(on("turn"), TURN), if on("body") { body_short() } else { String::new() }, if on("kinds") { kinds() } else { String::new() }, if on("tops") { format!("{PARTS}{}", body_parts_text(look)) } else { String::new() });
	let numbers_text = if on("words") { numbers(&ftext).replacen(GATE, FIELDS_GATE, 1) } else { numbers(&ftext) };
	let rows = format!("{}{}{}{}{}{}", jumps(), opt(on("reach"), REACH), if on("inside") { inside_rows() } else { String::new() }, if on("tops") { gaps_rows() } else { String::new() }, if on("pace") { format!("{PACE}{}", air()) } else { String::new() }, if on("balance") { bal() } else { String::new() });
	let how = if on("words") { format!("{}\n{REPORT}", work(&ftext).replacen("in the Missing line", "in missing", 1)) } else { format!("{}\n3. Then report in 2 or 3 sentences in the user's language, and end with one line:\nMissing: <what the engine could not express, or none>", work(&ftext)) };
	Ok(format!(
		"You block previs motion for a box figure with 17 joints. One tool, motion, compiles your scene and motion spec with a small deterministic engine, measures the result and shows contact sheets. You have no files and no other tools.

Make the action read at a glance. Weight, anticipation and contacts matter more than detail: where the weight is, what winds up before a fast move, what touches what and when, how the body settles after.{words}

CONVENTIONS
Metres, Y up, floor at y = 0, 24 fps. Heading is degrees about Y: 0 faces +Z, 90 faces +X. At heading 0 the figure's left is +X. {conventions}
In a sheet: 1 m floor grid; from the world origin a red line runs 0.5 m along +X and a blue one along +Z; the face has a dark visor; the figure's right arm and leg are darker than its left. The three-quarter camera of the sheet looks down from the +X, +Z side, so a figure that faces +Z or +X shows its face.

SCENE (you define it)
{{ frames, characters: [{{ id, at: [x, z], heading{body_fields} }}], props: [{{ id, size: [w, h, d], at: [x, y, z], {turn_field}moves?, mass?, shape?{hollow_field} }}] }}
A prop is a box, w along X, h along Y, d along Z; at is its CENTRE, so a box standing on the floor has y = h / 2. moves: true for a prop that is carried, held, pushed or keyed. shape: \"sphere\" is a ball of diameter w.{MASS} A prop with line: {{ length, thick }} in place of size is a line (SPEC, Lines).{scene_props}

SPEC (the engine's own description; leave out demo, the scene is yours)
{spec}{repeat}{tilt}{tops}
ease names: {eases}.

THE TOOL
motion({{ scene, spec }}). A later call may send only what changed: the tool keeps the last scene and spec; a scene before any spec is placed, not compiled.{edit}{ON_USE} After every change you get the overview sheet (up to 8 frames at your action boundaries, three-quarter view, the whole scene in frame) and the frames around each spike of a check. look: {{ frames: [...], view: \"three\" | \"side\" | \"front\" | \"top\", focus: \"<id>\" | {{ joint, of: \"<characterId>\" }}, props: \"outline\" }} adds a sheet of other frames, another view, a close framing on one character, prop or joint (joints as for a hand target), or every prop drawn as its edges alone (a body inside or behind it shows), in the same call or alone. Only the images of your latest call stay visible to you; the text of every call stays.

THE NUMBERS
{numbers_text}{rows}

HOW TO WORK
{how}",
		words = opt(on("words"), WORDS),
		body_fields = if on("body") { ", scale?, tint?" } else { "" },
		turn_field = if on("turn") { "turn?, " } else { "" },
		hollow_field = if on("inside") { ", hollow?" } else { "" },
		repeat = opt(on("repeat"), REPEAT),
		tilt = opt(on("tilt"), TILT),
		tops = opt(on("tops"), TOPS),
		eases = cc_motion::math::Ease::NAMES.join(", "),
		edit = opt(on("edit"), EDIT),
	))
}

/// sectionsOf(text): the characters of each section of a system prompt (a heading is a line in capitals), the text
/// before the first as "role", in the order first met (UTF-16 lengths, as the JS counts).
pub fn sections_of(text_: &str) -> Vec<(String, usize)> {
	let mut out: Vec<(String, usize)> = Vec::new();
	let mut at = "role".to_string();
	for line in text_.split('\n') {
		if let Some(head) = heading_of(line) {
			at = head;
		}
		let k = line.encode_utf16().count() + 1;
		match out.iter_mut().find(|(n, _)| *n == at) {
			Some(e) => e.1 += k,
			None => out.push((at.clone(), k)),
		}
	}
	out
}
/// The heading a line is (`/^[A-Z][A-Z' ]+[A-Z](?: \(.*\))?$/`, the part before " (" when it has one), or None.
fn heading_of(line: &str) -> Option<String> {
	let caps = |t: &str| {
		let c: Vec<char> = t.chars().collect();
		c.len() >= 3 && c[0].is_ascii_uppercase() && c[c.len() - 1].is_ascii_uppercase() && c.iter().all(|x| x.is_ascii_uppercase() || *x == '\'' || *x == ' ')
	};
	if caps(line) {
		return Some(line.to_string());
	}
	let i = line.find(" (")?;
	let (head, rest) = (&line[..i], &line[i + 2..]);
	(rest.ends_with(')') && !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']) && caps(head)).then(|| head.to_string())
}
