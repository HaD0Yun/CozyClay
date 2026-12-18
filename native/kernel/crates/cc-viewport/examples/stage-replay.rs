//! The recorded presses and drags on route and crane marks (tools/oracle/bind/stage-record.mjs: `<dir>/<doc>/<case>.json`,
//! `{ setup, start, steps: [{ input, state }] }`) replayed through the viewport session alone (`Studio::input`, with
//! cc-shape's meshes bound): the route and crane handlers run where the session's DOM order puts them. Each step's
//! document and history, hierarchy selection and route mark are compared with the JS page's.
//!
//!   cargo run -j 2 --release -p cc-viewport --example stage-replay -- <cases dir> [<report.json>]
use cc_doc::json::Value;
use cc_view::oracle::{diff, parse_input, parse_setup, parse_state, read_json, state_part, state_value};
use cc_view::page::session::Studio;

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let dir = std::path::Path::new(&args[0]);
	cc_viewport::list::bind();
	let mut docs: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
	docs.sort();
	let (mut cases, mut same_cases, mut steps, mut same_steps) = (0, 0, 0, 0);
	let mut rows = Vec::new();
	let t0 = std::time::Instant::now();
	for d in docs {
		let mut files: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
		files.sort();
		for f in files {
			let case = read_json(&f);
			let mut s = Studio::seeded(&parse_setup(case.get("setup").unwrap()), &parse_state(case.get("start").unwrap(), None));
			let mut first = None;
			let mut ok = true;
			for (i, step) in case.get("steps").and_then(Value::as_arr).unwrap_or(&[]).iter().enumerate() {
				let mut input = step.get("input").cloned().unwrap();
				let kind = input.get("kind").cloned().unwrap_or(Value::Null);
				input.set("type", kind);
				s.input(&parse_input(&input));
				s.settle();
				let mine = state_value(&s.state());
				let js = step.get("state").unwrap();
				let pick = |v: &Value| Value::obj(vec![("selection", v.get("selection").cloned().unwrap_or(Value::Null)), ("pathPointIndex", v.get("pathPointIndex").cloned().unwrap_or(Value::Null)), ("objectPathOwnerId", v.get("objectPathOwnerId").cloned().unwrap_or(Value::Null))]);
				let d = diff(&state_part(js, "doc"), &state_part(&mine, "doc"), "doc", 1e-5).or_else(|| diff(&pick(js), &pick(&mine), "selection", 1e-5));
				steps += 1;
				match d {
					None => same_steps += 1,
					Some((p, a, b)) => {
						ok = false;
						if first.is_none() {
							first = Some(format!("step {i} {p}: js {} / rust {}", &a[..a.len().min(160)], &b[..b.len().min(160)]));
						}
					}
				}
			}
			cases += 1;
			if ok {
				same_cases += 1;
			}
			rows.push(Value::obj(vec![("case", Value::str(format!("{}/{}", d.file_name().unwrap().to_string_lossy(), f.file_name().unwrap().to_string_lossy()))), ("same", Value::Bool(ok)), ("first", first.map_or(Value::Null, Value::Str))]));
		}
	}
	let report = Value::obj(vec![("cases", Value::Num(cases as f64)), ("sameCases", Value::Num(same_cases as f64)), ("steps", Value::Num(steps as f64)), ("sameSteps", Value::Num(same_steps as f64)), ("ms", Value::Num(t0.elapsed().as_millis() as f64)), ("rows", Value::Arr(rows))]);
	if let Some(out) = args.get(1) {
		std::fs::write(out, report.to_json_pretty(1)).unwrap();
	}
	println!("stage-replay: {same_cases}/{cases} cases, {same_steps}/{steps} steps, {} ms", t0.elapsed().as_millis());
}
