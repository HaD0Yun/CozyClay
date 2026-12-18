//! `src/sculpt-refusal-path.js` (21 lines). Lane shapes-recipe.

/// `str.replace(/\[[^\]]*\]/g, "[]")`.
fn fold_brackets(text: &str) -> String {
	let mut out = String::new();
	let mut rest = text;
	while let Some(open) = rest.find('[') {
		match rest[open + 1..].find(']') {
			Some(close) => {
				out.push_str(&rest[..open]);
				out.push_str("[]");
				rest = &rest[open + 1 + close + 1..];
			}
			None => break,
		}
	}
	out.push_str(rest);
	out
}

/// `step.replace(/(\[\])+$/, "")`.
fn strip_brackets(step: &str) -> &str {
	let mut s = step;
	while let Some(t) = s.strip_suffix("[]") {
		s = t;
	}
	s
}

/// `sculptRefusalPath(path)`: a recipe refusal's path as the tool's argument path (`$.args.recipe.parts[]...`).
pub fn sculpt_refusal_path(path: Option<&str>) -> String {
	let mut words = vec!["recipe", "parts", "edits", "set", "add", "remove", "version"];
	words.extend(crate::recipe::part_keys());
	let folded = fold_brackets(path.unwrap_or(""));
	let mut kept: Vec<&str> = Vec::new();
	for step in folded.split('.') {
		if !words.contains(&strip_brackets(step)) {
			break;
		}
		kept.push(step);
	}
	if kept.is_empty() {
		return "$.args".into();
	}
	let head = strip_brackets(kept[0]);
	format!("$.args.{}{}", if head == "parts" { "recipe." } else { "" }, kept.join("."))
}
