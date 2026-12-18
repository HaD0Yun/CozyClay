//! src/qa-label.js, the part the motion modules read: `qaProblems(qa)`. The labels (qaLabel and the receipt phrases)
//! are the page's text and stay with the page.
use super::edit_vals::{get, truthy};
use cc_doc::json::Value;

/// `qaProblems(qa)`: `qa.problems`, else the number of groups; when that is 0, 0 for a clean QA and `qa.total` (0 when
/// absent) for one that failed. A non-number `problems` reads NaN.
pub fn qa_problems(qa: &Value) -> f64 {
	let n = match get(qa, "problems") {
		Value::Null => match get(qa, "groups") {
			Value::Arr(groups) => groups.len() as f64,
			_ => 0.0,
		},
		v => v.as_f64().unwrap_or(f64::NAN),
	};
	if n != 0.0 && !n.is_nan() {
		return n;
	}
	if truthy(get(qa, "ok")) {
		0.0
	} else {
		get(qa, "total").as_f64().unwrap_or(if get(qa, "total").is_null() { 0.0 } else { f64::NAN })
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn problems_then_groups_then_total() {
		let q = |s: &str| qa_problems(&parse(s).unwrap());
		assert_eq!(q(r#"{"problems":3,"groups":[1]}"#), 3.0);
		assert_eq!(q(r#"{"groups":[1,2]}"#), 2.0);
		assert_eq!(q(r#"{"ok":true,"total":5}"#), 0.0);
		assert_eq!(q(r#"{"ok":false,"total":5}"#), 5.0);
		assert_eq!(q(r#"{"ok":false}"#), 0.0);
		assert_eq!(q("null"), 0.0);
	}
}
