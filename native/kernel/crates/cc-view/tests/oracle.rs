//! The screen oracle check (PORT-screen.md): every recorded case replayed through cc-view and compared with the JS
//! page's output on one part.
//!
//!   CC_VIEW_CASES=<corpus>/cases CC_VIEW_ORACLE=<corpus>/js-a CC_VIEW_PART=camera [CC_VIEW_MODE=step|whole]
//!   [CC_VIEW_ONLY=<id prefix>] cargo test -j 2 -p cc-view --test oracle -- --nocapture
//!
//! Prints `part P (mode M): C of N cases the same, S of T steps the same` and the first differences; passes when
//! every case is the same. Without CC_VIEW_CASES it checks nothing (the workspace's tests stay quiet).
use cc_view::page::replay::{run_case, Mode, Report};
use std::path::PathBuf;

#[test]
fn screen_oracle() {
	let (Ok(cases), Ok(js)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE")) else {
		eprintln!("screen oracle: CC_VIEW_CASES and CC_VIEW_ORACLE not set, nothing checked");
		return;
	};
	let part = std::env::var("CC_VIEW_PART").unwrap_or_else(|_| "all".into());
	let mode = if std::env::var("CC_VIEW_MODE").as_deref() == Ok("whole") { Mode::Whole } else { Mode::Step };
	let only = std::env::var("CC_VIEW_ONLY").unwrap_or_default();
	let mut names: Vec<String> = std::fs::read_dir(&cases)
		.expect("CC_VIEW_CASES")
		.filter_map(|e| e.ok()?.file_name().into_string().ok())
		.filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only))
		.collect();
	names.sort();
	let mut report = Report::default();
	for name in &names {
		let js_file = PathBuf::from(&js).join(name);
		if !js_file.exists() {
			continue;
		}
		run_case(&PathBuf::from(&cases).join(name), &js_file, &part, mode, &mut report);
	}
	println!("part {part} (mode {mode:?}): {} of {} cases the same, {} of {} steps the same", report.cases_same, report.cases, report.steps_same, report.steps);
	for (case, step, path, a, b) in report.differ.iter().take(30) {
		println!("  {case} step {step}: {path}: js {a} | rust {b}");
	}
	assert_eq!(report.cases_same, report.cases, "cases differ from the JS page");
}

/// The harness itself: every JS state read into the shared types and written back equals the JS state by the rule
/// (so a difference the oracle check reports is the port's, not the reader's).
#[test]
fn oracle_states_read_back() {
	use cc_doc::json::Value;
	use cc_view::oracle::{diff, parse_state, read_json, state_part, state_value};
	let Ok(js) = std::env::var("CC_VIEW_ORACLE") else { return };
	let (mut states, mut same) = (0, 0);
	for entry in std::fs::read_dir(&js).expect("CC_VIEW_ORACLE") {
		let path = entry.unwrap().path();
		let name = path.file_name().unwrap().to_string_lossy().to_string();
		if !name.ends_with(".json") || name.starts_with("log-") {
			continue;
		}
		let out = read_json(&path);
		let mut raw = vec![out.get("start").cloned().unwrap()];
		raw.extend(out.get("steps").and_then(Value::as_arr).unwrap().iter().map(|s| s.get("state").cloned().unwrap()));
		let mut before = None;
		for r in raw {
			let s = parse_state(&r, before.as_ref());
			let mut want = r.clone();
			if want.get("doc").and_then(Value::as_str) == Some("same") {
				want.set("doc", before.as_ref().map(|b: &cc_view::types::ViewState| b.doc.clone()).unwrap());
			}
			states += 1;
			match diff(&state_part(&want, "all"), &state_part(&state_value(&s), "all"), "state", 0.0) {
				None => same += 1,
				Some(d) => println!("  {name}: {d:?}"),
			}
			before = Some(s);
		}
	}
	println!("states read back: {same} of {states}");
	assert_eq!(same, states);
}
