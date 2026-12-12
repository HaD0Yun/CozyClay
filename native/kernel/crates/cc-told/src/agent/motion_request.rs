//! bin/agent/motion-request.mjs (45 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_request
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use super::motion_left::left_text_of;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const WORDS_TURN: &str = "USER'S WORDS (the user's message of this turn, exactly as typed):";
const WORDS_TASK: &str = "USER'S WORDS (the user's last message to the Studio, exactly as typed; this task may do only part of it):";
const NOTE: &str = "STUDIO AGENT'S NOTE (the Studio agent's own text: which characters and objects, what to keep):";
const ADDED: &str = "What your scene adds becomes Studio content: a new character a figure, a new prop a plain object named by its id, at the place, size and turn you give.";
const PLAIN: &str = "A new prop is only ever a plain box, ball or line, never an object of another kind: when the request needs one the scene does not list with its kind, say so in missing.";
const BODIES: &str = "A character's scale and tint are the Studio character's own scale and tint: the ones your scene gives are set on it, one it leaves out stays as the Studio has it.";
const DRESSED: &str = "After you, the Studio agent gives your props a look over the same box and adds what the body does not touch (background, light, camera); it keeps their place, size and turn.";

/// requestOf({ words, wordsOf, note }, pictures, studio, before, body, kinds): the request the motion writer reads.
pub fn request_of_v(asked: &JsVal, pictures: f64, studio: &JsVal, before: &JsVal, body: bool, kinds: bool) -> String {
	let (words, note) = (asked.get("words"), asked.get("note"));
	let mut parts: Vec<String> = Vec::new();
	if truthy(words) {
		let label = match asked.get("wordsOf").str() { Some("task") => WORDS_TASK, _ => WORDS_TURN };
		parts.push(format!("{label}\n{}", js_string(words)));
	}
	if truthy(note) {
		parts.push(format!("{NOTE}\n{}", js_string(note)));
	}
	if pictures != 0.0 && !pictures.is_nan() {
		parts.push(format!("The user attached {} picture{}.", ns(pictures), if pictures == 1.0 { "" } else { "s" }));
	}
	let (chars, props) = (studio.get("characters"), studio.get("props"));
	if !arr(chars).is_empty() || !arr(props).is_empty() {
		parts.push(format!("The Studio scene already has these (the user or an earlier step put them there). Use them in your scene with the same id, size and place, and add others only when the request needs them. A prop the request does not ask to move stays where it is.\n{}", stringify(&o(vec![("characters", chars.clone()), ("props", props.clone())]))));
	}
	let left = arr(studio.get("left"));
	if !left.is_empty() {
		parts.push(format!("The Studio scene has {} more object{}, not given here: {}. A request that names one gives it whole: name any you need in missing.", left.len(), if left.len() == 1 { "" } else { "s" }, left.iter().map(js_string).collect::<Vec<_>>().join(", ")));
	}
	let attached = arr(studio.get("attached"));
	if !attached.is_empty() {
		let each = attached
			.iter()
			.map(|x| {
				let what = if x.get("kind").is_nullish() { format!("size {}", stringify(x.get("size"))) } else { js_string(x.get("kind")) };
				format!("{} ({what}) on {}'s {}{}", js_string(x.get("id")), js_string(x.get("on")), js_string(x.get("bone")), if truthy(x.get("place")) { format!(" {}", js_string(x.get("place"))) } else { String::new() })
			})
			.collect::<Vec<_>>()
			.join(", ");
		parts.push(format!("These objects ride a bone of a character (attached in the Studio, so they go with that bone and are not props above), each with the size of its box or, when it has no box of its own, its kind: {each}. A prop of your scene with such an id is that object: one bone carrying it the whole clip keeps it attached, anything else takes it off the body.{}", if attached.iter().any(|x| truthy(x.get("place"))) { " One set by hand keeps that place and turn while your clip keeps it on that bone: your clip's place for it is not drawn." } else { "" }));
	}
	if truthy(studio.get("studioIds")) {
		let tilted = arr(studio.get("tilted"));
		parts.push(format!("The objects a take already moves or a bone carries, as your ids and the Studio's: {}.", entries(studio.get("studioIds")).iter().map(|(id, sid)| format!("{id} = {}{}", js_string(sid), if tilted.iter().any(|t| t.str() == Some(id.as_str())) { " (tilted in the Studio, upright here about the same centre)" } else { "" })).collect::<Vec<_>>().join(", ")));
	}
	let others = arr(studio.get("others"));
	if !others.is_empty() {
		parts.push(format!("These characters cannot be animated by the engine and stand as they are: {}.", others.iter().map(|x| format!("{} ({})", js_string(x.get("id")), js_string(x.get("why")))).collect::<Vec<_>>().join(", ")));
	}
	parts.push(format!("{ADDED}{}{}{}", if kinds { format!(" {PLAIN}") } else { String::new() }, if body { format!(" {BODIES}") } else { String::new() }, if truthy(note) { format!(" {DRESSED}") } else { String::new() }));
	if truthy(before) {
		let since = arr(before.get("since"));
		let held_t = format!("The motion tool already holds them, as if you had sent them: a call may send only edit, scene or look.{}", if !since.is_empty() { format!(" The scene it holds is your last scene as the Studio has it now; since it: {}.", since.iter().map(js_string).collect::<Vec<_>>().join("; ")) } else { String::new() });
		let on_bone: Vec<JsVal> = arr(studio.get("attached")).iter().map(|x| x.get("id").clone()).collect();
		let held = before.get("held");
		let mut scene = Ob::new().spread(held).with("figure", U);
		let hp = held.get("props");
		let props_v = if hp.is_nullish() {
			U
		} else {
			a(arr(hp)
				.iter()
				.map(|p| {
					let drawn = p.get("parts").clone();
					let mut rest = p.clone();
					del(&mut rest, "parts");
					if truthy(&drawn) && on_bone.iter().any(|x| crate::studio::attach::same_key(x, p.get("id"))) {
						Ob::new().spread(&rest).with("parts", drawn).done()
					} else {
						rest
					}
				})
				.collect())
		};
		scene.set("props", props_v);
		parts.push(format!("Your last scene and spec (the Studio plays them now). {held_t} When the request changes or continues that motion, start from them and keep what it does not mention.\nscene: {}\nspec: {}", stringify(&scene.done()), stringify(before.get("spec"))));
		if truthy(before.get("left")) {
			parts.push(left_text_of(before.get("left")));
		}
	}
	parts.join("\n\n")
}
/// `requestOf({ words, wordsOf, note }, pictures, studio, before, body = false, kinds = false)`.
pub fn request_of(arg0: &JsVal, pictures: &JsVal, studio: &JsVal, before: &JsVal, body: &JsVal, kinds: &JsVal) -> Res<JsVal> {
	Ok(s(request_of_v(arg0, to_number(pictures), studio, before, truthy(body), truthy(kinds))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("requestOf", |call: &mut Call| {
		let arg0: JsVal = call.arg(0);
		let pictures: JsVal = call.arg(1);
		let studio: JsVal = call.arg(2);
		let before: JsVal = call.arg(3);
		let body: JsVal = call.arg(4);
		let kinds: JsVal = call.arg(5);
		let result_ = request_of(&arg0, &pictures, &studio, &before, &body, &kinds);
		call.done(result_)
	})]
}
