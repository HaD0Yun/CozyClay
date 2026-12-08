//! The lane's reading of the whole measure (lane screen-page): every case run through the session in mode Whole, and
//! per case its first differing step with the gesture that step was and the path where it differs, then a count of
//! the differences by gesture and by path. The pass/fail judge stays `tests/oracle.rs screen_oracle`; this only sorts
//! its differences into kinds.
//!
//!   CC_VIEW_CASES=<corpus>/cases CC_VIEW_ORACLE=<corpus>/js-a [CC_VIEW_PART=all] [CC_VIEW_MODE=whole|step|picks]
//!   cargo test -j 2 -p cc-view --lib page_whole_reading -- --ignored --nocapture

#[cfg(test)]
mod tests {
	use crate::oracle;
	use crate::page::replay::{run_case, Mode, Report};
	use cc_doc::json::Value;
	use std::collections::BTreeMap;
	use std::path::PathBuf;

	/// A difference's path without indices and ids, so differences of one kind count together.
	fn kind_of(path: &str) -> String {
		let mut out = String::new();
		let mut skip = false;
		for c in path.chars() {
			match c {
				'[' => skip = true,
				']' => {
					skip = false;
					out.push_str("[]");
				}
				_ if !skip => out.push(c),
				_ => {}
			}
		}
		out
	}

	#[test]
	#[ignore]
	fn page_whole_reading() {
		let (Ok(cases), Ok(js)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE")) else { return };
		let part = std::env::var("CC_VIEW_PART").unwrap_or_else(|_| "all".into());
		let mode = match std::env::var("CC_VIEW_MODE").as_deref() {
			Ok("step") => Mode::Step,
			Ok("picks") => Mode::WholePicks,
			_ => Mode::Whole,
		};
		let only = std::env::var("CC_VIEW_ONLY").unwrap_or_default();
		let mut names: Vec<String> = std::fs::read_dir(&cases)
			.unwrap()
			.filter_map(|e| e.ok()?.file_name().into_string().ok())
			.filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only))
			.collect();
		names.sort();
		let (mut by_gesture, mut by_path): (BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
		let mut total = Report::default();
		let started = std::time::Instant::now();
		for name in &names {
			let js_file = PathBuf::from(&js).join(name);
			if !js_file.exists() {
				continue;
			}
			let case = oracle::read_case(&PathBuf::from(&cases).join(name));
			let mut r = Report::default();
			run_case(&PathBuf::from(&cases).join(name), &js_file, &part, mode, &mut r);
			total.cases += r.cases;
			total.cases_same += r.cases_same;
			total.steps += r.steps;
			total.steps_same += r.steps_same;
			for (id, step, path, a, b) in &r.differ {
				let g = if *step < 0 {
					"start draw".to_string()
				} else {
					let g = &case.gestures[*step as usize];
					let k = g.get("kind").and_then(Value::as_str).unwrap_or("?").to_string();
					match g.get("key").and_then(Value::as_str) {
						Some(key) => format!("{k} {key}"),
						None => k,
					}
				};
				*by_gesture.entry(g.clone()).or_default() += 1;
				*by_path.entry(kind_of(path)).or_default() += 1;
				println!("  {id} step {step} ({g}): {path}: js {a} | rust {b}");
			}
		}
		println!("page reading, part {part} (mode {mode:?}): {} of {} cases the same, {} of {} steps the same, {:.2} s", total.cases_same, total.cases, total.steps_same, total.steps, started.elapsed().as_secs_f64());
		println!("differences by gesture: {by_gesture:?}");
		println!("differences by path: {by_path:?}");
	}

	/// The Rust start draw of case CC_VIEW_ONLY at its first recorded frame, written to CC_VIEW_DUMP (a lane tool).
	#[test]
	#[ignore]
	fn page_dump_draw() {
		let (Ok(cases), Ok(js), Ok(only), Ok(out)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE"), std::env::var("CC_VIEW_ONLY"), std::env::var("CC_VIEW_DUMP")) else { return };
		let case = oracle::read_case(&PathBuf::from(&cases).join(format!("{only}.json")));
		let j = oracle::read_json(&PathBuf::from(&js).join(format!("{only}.json")));
		let start = oracle::parse_state(j.get("start").unwrap(), None);
		let frame = j.get("draws").and_then(Value::as_arr).and_then(|d| d.first()).and_then(|d| d.get("frame")).and_then(Value::as_f64).unwrap_or(0.0) as u32;
		let mut s = crate::page::session::Studio::seeded(&case.setup, &start);
		s.frame = frame;
		std::fs::write(out, s.draw().to_json()).unwrap();
	}
}
