//! Port of `src/prompt-cast.js` (19 lines at a72278a3), lane tr-cast: the studio's generation prompt describes every
//! visible character. This maps the cast to composePrompt's `subjects` list, with what it runs of
//! `src/character-name.js` (`promptDescription`) and `src/poses.js` (`DEFAULT_POSE`, `poses::default_pose`).
//! The page asks it through the viewport module (`cast.promptSubjects`, cc-viewport cast.rs).
use super::poses::default_pose;
use cc_doc::json::Value;

/// JS `String.prototype.trim`: white space and line terminators, the byte order mark among them.
fn js_trim(text: &str) -> &str {
	text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// character-name.js `promptDescription(subject)`: the subject as written when it is a string with something besides
/// white space in it, else "a person".
pub fn prompt_description(subject: Option<&Value>) -> Value {
	match subject {
		Some(Value::Str(s)) if !js_trim(s).is_empty() => Value::Str(s.clone()),
		_ => Value::str("a person"),
	}
}

/// `promptSubject(character)`: { description, posePhrase } (`(character?.pose ?? DEFAULT_POSE).prompt ?? ""`).
fn prompt_subject(character: Option<&Value>) -> Value {
	let pose = match character.and_then(|c| c.get("pose")) {
		Some(p) if !p.is_null() => p.clone(),
		_ => default_pose(),
	};
	let phrase = match pose.get("prompt") {
		Some(p) if !p.is_null() => p.clone(),
		_ => Value::str(""),
	};
	Value::obj(vec![("description", prompt_description(character.and_then(|c| c.get("subject")))), ("posePhrase", phrase)])
}

/// `promptSubjects(characters, fallback)`: one { description, posePhrase } per visible character (`hidden !== true`),
/// in cast order. With no visible character the list is `fallback` alone (None: undefined).
pub fn prompt_subjects(characters: &[Value], fallback: Option<&Value>) -> Value {
	let visible: Vec<&Value> = characters.iter().filter(|c| c.get("hidden") != Some(&Value::Bool(true))).collect();
	if visible.is_empty() {
		return Value::Arr(vec![prompt_subject(fallback)]);
	}
	Value::Arr(visible.into_iter().map(|c| prompt_subject(Some(c))).collect())
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	// expected values: the JS (prompt-cast.js, character-name.js) run once in Node on the same inputs
	#[test]
	fn subjects_as_the_js() {
		let cast = parse(r#"[{"id":"a","subject":"a tall man","pose":{"prompt":"sitting"}},{"id":"b","hidden":true,"subject":"x"},{"id":"c","subject":"  "},{"id":"d","pose":{"id":"p"}}]"#).unwrap();
		let out = prompt_subjects(cast.as_arr().unwrap(), None);
		assert_eq!(out.to_json(), r#"[{"description":"a tall man","posePhrase":"sitting"},{"description":"a person","posePhrase":"standing relaxed with arms hanging naturally at their sides"},{"description":"a person","posePhrase":""}]"#);
	}

	#[test]
	fn fallback_when_none_is_visible() {
		let cast = parse(r#"[{"id":"b","hidden":true,"subject":"x"}]"#).unwrap();
		let fallback = parse(r#"{"subject":"a dog"}"#).unwrap();
		assert_eq!(prompt_subjects(cast.as_arr().unwrap(), Some(&fallback)).to_json(), r#"[{"description":"a dog","posePhrase":"standing relaxed with arms hanging naturally at their sides"}]"#);
		assert_eq!(prompt_subjects(&[], None).to_json(), r#"[{"description":"a person","posePhrase":"standing relaxed with arms hanging naturally at their sides"}]"#);
	}
}
