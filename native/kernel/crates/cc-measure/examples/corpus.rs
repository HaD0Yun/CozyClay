//! The kernel's side of the corpus comparison (a corpus written by tools/corpus.mjs from the JS original before both were deleted, commit 6926e99; tools/compare.mjs):
//!   cargo run --release -p cc-measure --example corpus -- <corpus dir>
//! For every doc-NNNN.cclayproject with its doc-NNNN.js.json (whose `queries` say which spots, frames and shots the
//! base measured), writes doc-NNNN.rs.json with the same fields measured from the document's data alone.

use cc_doc::json::{self, Value};
use cc_doc::model::{Document, Posture};
use cc_measure::{camera, path, person, shot, FactKind, Set};

fn person_rows(doc: &Document) -> Value {
	let facts = cc_measure::person_facts(doc).unwrap();
	let mut out: Vec<(String, Value)> = Vec::new();
	for f in facts {
		let (a, b) = f.frames;
		let prefix = if a == b { format!("frame {a}") } else { format!("frames {a}-{b}") };
		let sep = if matches!(f.kind, FactKind::Travel | FactKind::Clear) { ": " } else { " " };
		let mut row = vec![("characterId".to_string(), Value::str(f.subject.clone())), ("frames".to_string(), Value::Arr(vec![Value::num(a as f64), Value::num(b as f64)])), ("kind".to_string(), Value::str(f.kind.as_str())), ("text".to_string(), Value::str(format!("{prefix}{sep}{}", f.text)))];
		row.extend(f.data.as_obj().unwrap_or(&[]).iter().cloned());
		match out.iter_mut().find(|(id, _)| *id == f.subject) {
			Some((_, Value::Arr(rows))) => rows.push(Value::Obj(row)),
			_ => out.push((f.subject.clone(), Value::Arr(vec![Value::Obj(row)]))),
		}
	}
	Value::Obj(out)
}

fn main() {
	let dir = std::env::args().nth(1).expect("corpus dir");
	let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".cclayproject")).collect();
	names.sort();
	let started = std::time::Instant::now();
	for name in &names {
		let stem = name.trim_end_matches(".cclayproject");
		let doc = Document::parse(&std::fs::read_to_string(format!("{dir}/{name}")).unwrap()).unwrap();
		let js = json::parse(&std::fs::read_to_string(format!("{dir}/{stem}.js.json")).unwrap()).unwrap();
		let queries = js.get("queries").unwrap();
		let set = Set::of(&doc);
		let rest = Value::Arr(
			queries
				.get("rest")
				.and_then(Value::as_arr)
				.unwrap()
				.iter()
				.map(|q| {
					let posture = Posture::parse(q.get("posture").and_then(Value::as_str).unwrap()).unwrap();
					let f = |k: &str| q.get(k).and_then(Value::as_f64).unwrap();
					let r = person::rest_height(&set, posture, f("x"), f("z"), f("heading"), f("scale"));
					Value::obj(vec![("y", Value::num(r.y)), ("on", r.on.map(Value::str).unwrap_or(Value::Null))])
				})
				.collect(),
		);
		let characters = doc.characters();
		let placements = Value::Obj(
			queries
				.get("placements")
				.and_then(Value::as_obj)
				.unwrap()
				.iter()
				.map(|(id, frames)| {
					let c = characters.iter().find(|c| c.id == *id).unwrap();
					let rows = frames
						.as_arr()
						.unwrap()
						.iter()
						.map(|f| {
							let frame = f.as_f64().unwrap();
							let p = cc_measure::placement_at(c, frame).unwrap();
							Value::obj(vec![("frame", Value::num(frame)), ("x", Value::num(p.x)), ("y", Value::num(p.y)), ("z", Value::num(p.z)), ("rot", Value::num(p.heading)), ("posture", Value::str(p.posture.as_str()))])
						})
						.collect();
					(id.clone(), Value::Arr(rows))
				})
				.collect(),
		);
		let parts = cc_measure::object_facts(&doc).unwrap();
		let box_checks = Value::Obj(doc.objects().iter().map(|o| (o.id.clone(), Value::str(parts.iter().find(|f| f.subject == o.id).map(|f| f.text.clone()).unwrap_or_else(|| "no floating, hidden or below-floor parts".into())))).collect());
		let shots = doc.shots();
		let cameras = Value::Obj(
			queries
				.get("cameras")
				.and_then(Value::as_obj)
				.unwrap()
				.iter()
				.map(|(id, frames)| {
					let rows = frames
						.as_arr()
						.unwrap()
						.iter()
						.map(|f| {
							let frame = f.as_f64().unwrap();
							match camera::camera_at(&doc, id, frame) {
								Ok(c) => Value::obj(vec![("frame", Value::num(frame)), ("position", Value::obj(vec![("x", Value::num(c.position[0])), ("y", Value::num(c.position[1])), ("z", Value::num(c.position[2]))])), ("yaw", Value::num(c.yaw)), ("pitch", Value::num(c.pitch)), ("fovDeg", Value::num(c.fov_deg)), ("rollDeg", Value::num(c.roll_deg))]),
								Err(e) => Value::obj(vec![("frame", Value::num(frame)), ("error", Value::str(e.message))]),
							}
						})
						.collect();
					(id.clone(), Value::Arr(rows))
				})
				.collect(),
		);
		let framing_of = |keep_roll: bool| Value::Obj(
			shots
				.iter()
				.map(|s| {
					let rows = shot::sampled_frames(s, &[])
						.into_iter()
						.filter_map(|frame| {
							let mut cam = camera::camera_at(&doc, &s.id, frame as f64).ok()?;
							if !keep_roll {
								cam.roll_deg = 0.0;
							}
							let check = shot::frame_check(&doc, &set, s, frame, &cam);
							let subjects = check.subjects.iter().map(|x| Value::obj(vec![("id", Value::str(x.id.clone())), ("clipped", Value::Bool(x.clipped)), ("behind", Value::Bool(x.behind)), ("inFrame", Value::num(x.in_frame)), ("hidden", Value::num(x.hidden))])).collect();
							Some(Value::obj(vec![("frame", Value::num(frame as f64)), ("screenFraction", Value::num(check.screen_fraction)), ("subjects", Value::Arr(subjects))]))
						})
						.collect();
					(s.id.clone(), Value::Arr(rows))
				})
				.collect(),
		);
		let out = Value::obj(vec![("people", person_rows(&doc)), ("rest", rest), ("placements", placements), ("boxChecks", box_checks), ("cameras", cameras), ("framing", framing_of(true)), ("framingLevel", framing_of(false))]);
		std::fs::write(format!("{dir}/{stem}.rs.json"), out.to_json()).unwrap();
		let _ = path::scale_of;
	}
	eprintln!("{} documents measured in {} ms", names.len(), started.elapsed().as_millis());
}
