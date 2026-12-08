//! The lane's measure (tests only): for every recorded show of the bind corpus (`<corpus>/<doc>/<show>.json`
//! `{ setup, state, draw }`), the session the recorded state shows, and what each stage furniture kind draws there,
//! written as the oracle's item records (`<out>/<doc>/<show>.json`). `tools/oracle/bind/stage-compare.mjs` compares
//! them with the JS draw's items of the same kinds.
//!
//!   CC_STAGE_CORPUS=<bind corpus>/furniture CC_STAGE_OUT=<dir> cargo test -j 2 -p cc-view --lib stage_oracle -- --ignored
use super::stage_graph::Stage;
use crate::furniture::{crane_marks, plan_board, rail_handles, route_handles, shot_ghost, shot_inset};
use crate::oracle::{parse_setup, parse_state, read_json};
use crate::page::session::Studio;
use cc_doc::json::Value;

fn records(stages: Vec<Stage>) -> Value {
	Value::Arr(stages.iter().flat_map(|s| s.finish().1).collect())
}

/// Every kind's records for a session.
pub fn kinds(s: &Studio) -> Value {
	Value::obj(vec![
		("shotGhost", records(vec![shot_ghost::ghost(&shot_ghost::props(s))])),
		("craneMarks", records(crane_marks::stages(s))),
		("routeHandles", records(vec![route_handles::stage(s)])),
		("railHandles", records(rail_handles::stages(s))),
		("planBoard", records(plan_board::stages(s))),
		("inset", shot_inset::record(s)),
	])
}

#[test]
#[ignore]
fn stage_oracle() {
	let (Ok(corpus), Ok(out)) = (std::env::var("CC_STAGE_CORPUS"), std::env::var("CC_STAGE_OUT")) else { return };
	let mut shows = 0;
	let started = std::time::Instant::now();
	let mut docs: Vec<_> = std::fs::read_dir(&corpus).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).collect();
	docs.sort_by_key(|e| e.file_name());
	for d in docs {
		let dir = d.path();
		let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().is_some_and(|n| n != "done.json")).collect();
		files.sort();
		let od = std::path::Path::new(&out).join(d.file_name());
		std::fs::create_dir_all(&od).unwrap();
		for f in files {
			let j = read_json(&f);
			let setup = parse_setup(j.get("setup").unwrap());
			let state = parse_state(j.get("state").unwrap(), None);
			let studio = Studio::seeded(&setup, &state);
			let t0 = std::time::Instant::now();
			let mut k = kinds(&studio);
			k.set("ms", Value::Num(t0.elapsed().as_secs_f64() * 1000.0));
			std::fs::write(od.join(f.file_name().unwrap()), k.to_json()).unwrap();
			shows += 1;
		}
	}
	println!("stage-oracle: {shows} shows in {:.2} s", started.elapsed().as_secs_f64());
}
