//! The measure lane on the shared fixtures (CONTRACT.md 16): placements, person facts, box checks, cameras and
//! framing checks against what the base's own JavaScript measured (`<name>.facts.json`). Every difference is listed
//! by the test; the ones that are the page's rounded edges (CONTRACT.md 4.2) are named in ROUNDNESS and nowhere else.

use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_measure::{camera, path, person, shot, MeasureOptions, Set};

const FIXTURES: [&str; 7] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"];

/// Person facts where what the page drew and the document's boxes part, as (fixture, base text, why). The page reads
/// its drawn meshes: part edges rounded by `roundness` (CONTRACT.md 4.2) and vertex heights in 32-bit floats; the
/// kernel reads the flat boxes the records declare, in 64-bit floats.
const ROUNDNESS: [(&str, &str, &str); 4] = [
	// a sample 0.05 m inside the end of block "a" (a 0.4 m block, rounding radius 0.04 m with roundness 0.1 x 0.8 / 2)
	("01-sit-walk", "frames 112-114 sitting at y 0.54: base 0.1 m over sculpt-3 \"a\" 44%, 0.54 m over the floor 44%, sunk into sculpt-3 \"a\" 11%", "rounded edge: the page's top is lower near the block's edge, the gap 0.1 m instead of 0.09 m"),
	// the walker's y is 0.15 on a step whose top is 0.18: 0.03 m, exactly the touch distance. The page's drawn top
	// is 0.18 as a 32-bit float (0.18000000715), so the base reads 0.0300000071 > 0.03: sunk
	("04-stacked-nested", "frames 32-46 walking: overlaps sculpt-6 \"steps\", up to 0.12 m of the box's height", "32-bit vertex: overlap run 32-46 (page) vs 32-43 (records), the frames 44-46 at exactly the touch distance"),
	("04-stacked-nested", "frames 44-46 walking at y 0.15: feet sunk into sculpt-6 \"steps\"", "32-bit vertex: on (records, gap exactly 0.03) vs sunk (page, 0.0300000071)"),
	// three samples lie exactly on the step's end face (z -2.45): which side they count to is a tie; the page's
	// rounded edge leaves them out, the records take them in
	("04-stacked-nested", "frames 36-39 walking at y 0.09: feet sunk into sculpt-6 \"steps\", 0.09 m over the floor", "sample exactly on a box face: the same two rests, listed in the other order"),
];

fn read(name: &str, ext: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/{name}.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn num(v: &Value, key: &str) -> f64 {
	v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn close(a: f64, b: f64, tol: f64) -> bool {
	(a - b).abs() <= tol
}

#[test]
fn placements_equal_the_base() {
	let mut checked = 0;
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let facts = json::parse(&read(name, "facts.json")).unwrap();
		for row in facts.get("placements").and_then(Value::as_arr).unwrap() {
			let id = row.get("id").and_then(Value::as_str).unwrap();
			let c = doc.characters().into_iter().find(|c| c.id == id).unwrap();
			for at in row.get("frames").and_then(Value::as_arr).unwrap() {
				let frame = num(at, "frame");
				let p = cc_measure::placement_at(&c, frame).unwrap();
				let want = (num(at, "x"), num(at, "y"), num(at, "z"), num(at, "rot"), at.get("posture").and_then(Value::as_str).unwrap());
				assert!(close(p.x, want.0, 1e-9) && close(p.y, want.1, 1e-9) && close(p.z, want.2, 1e-9) && close(p.heading, want.3, 1e-9) && p.posture.as_str() == want.4, "{name} {id} f{frame}: {p:?} vs {want:?}");
				checked += 1;
			}
		}
	}
	assert!(checked > 100, "{checked}");
}

#[test]
fn person_facts_equal_the_base() {
	let mut checked = 0;
	let mut differ = Vec::new();
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let base = json::parse(&read(name, "facts.json")).unwrap();
		let ours = cc_measure::person_facts(&doc).unwrap();
		for (id, rows) in base.get("people").and_then(Value::as_obj).unwrap() {
			let mine: Vec<_> = ours.iter().filter(|f| f.subject == *id).collect();
			let rows = rows.as_arr().unwrap();
			assert_eq!(mine.len(), rows.len(), "{name} {id}: {} facts vs {}: {:#?}", mine.len(), rows.len(), mine);
			for (f, row) in mine.iter().zip(rows) {
				let frames = row.get("frames").and_then(Value::as_arr).unwrap();
				let (a, b) = (frames[0].as_f64().unwrap() as u32, frames[1].as_f64().unwrap() as u32);
				let text = row.get("text").and_then(Value::as_str).unwrap();
				let prefix = if a == b { format!("frame {a}") } else { format!("frames {a}-{b}") };
				let sep = if f.kind == cc_measure::FactKind::Travel || f.kind == cc_measure::FactKind::Clear { ": " } else { " " };
				let full = format!("{prefix}{sep}{}", f.text);
				let same = f.kind.as_str() == row.get("kind").and_then(Value::as_str).unwrap() && f.frames == (a, b) && full == text;
				// every field of the base row is in ours with the same value
				let fields_same = row.as_obj().unwrap().iter().filter(|(k, _)| !["characterId", "frames", "kind", "text"].contains(&k.as_str())).all(|(k, v)| f.data.get(k) == Some(v));
				if !(same && fields_same) && !ROUNDNESS.iter().any(|(n, t, _)| *n == name && *t == text) {
					differ.push(format!("{name} {id}: ours {:?} {} | base {}", f.frames, full, text));
				}
				checked += 1;
			}
		}
	}
	assert!(differ.is_empty(), "{} of {checked} differ:\n{}", differ.len(), differ.join("\n"));
	assert!(checked >= 20, "{checked}");
}

#[test]
fn box_checks_equal_the_base() {
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let base = json::parse(&read(name, "facts.json")).unwrap();
		let ours = cc_measure::object_facts(&doc).unwrap();
		let ids = base.get("names").unwrap();
		for row in base.get("boxChecks").and_then(Value::as_arr).unwrap() {
			let id = ids.get(row.get("name").and_then(Value::as_str).unwrap()).and_then(Value::as_str).unwrap();
			let check = row.get("boxCheck").and_then(Value::as_str).unwrap();
			let mine = ours.iter().find(|f| f.subject == id).map(|f| f.text.as_str()).unwrap_or("no floating, hidden or below-floor parts");
			assert_eq!(mine, check, "{name} {id}");
		}
	}
}

#[test]
fn cameras_and_framing_checks_equal_the_base() {
	let mut cameras = 0;
	let mut frames = 0;
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let base = json::parse(&read(name, "facts.json")).unwrap();
		let set = Set::of(&doc);
		let shots = doc.shots();
		for row in base.get("shots").and_then(Value::as_arr).unwrap() {
			let id = row.get("shotId").and_then(Value::as_str).unwrap();
			let s = shots.iter().find(|s| s.id == id).unwrap();
			for cam in row.get("cameras").and_then(Value::as_arr).unwrap() {
				let frame = num(cam, "frame");
				let c = camera::camera_at(&doc, id, frame).unwrap();
				let pos = cam.get("position").unwrap();
				let want = [num(pos, "x"), num(pos, "y"), num(pos, "z"), num(cam, "yaw"), num(cam, "pitch"), num(cam, "fovDeg")];
				let got = [c.position[0], c.position[1], c.position[2], c.yaw, c.pitch, c.fov_deg];
				assert!(want.iter().zip(got).all(|(w, g)| close(*w, g, 1e-9)), "{name} {id} f{frame}: {got:?} vs {want:?}");
				cameras += 1;
			}
			let Some(framing) = row.get("framing").filter(|f| f.get("sampledChecks").is_some()) else { continue };
			let sampled: Vec<u32> = framing.get("sampledFrames").and_then(Value::as_arr).unwrap().iter().map(|v| v.as_f64().unwrap() as u32).collect();
			assert_eq!(shot::sampled_frames(s, &[]), sampled, "{name} {id}");
			let issues = framing.get("issueFrames").and_then(Value::as_arr).unwrap();
			for check in framing.get("sampledChecks").and_then(Value::as_arr).unwrap() {
				let frame = num(check, "frame") as u32;
				let cam = camera::camera_at(&doc, id, frame as f64).unwrap();
				let ours = shot::frame_check(&doc, &set, s, frame, &cam);
				assert!(close(ours.screen_fraction, num(check, "screenFraction"), 1e-9), "{name} {id} f{frame}: {} vs {}", ours.screen_fraction, num(check, "screenFraction"));
				let clipped = ours.subjects.iter().any(|x| x.clipped);
				let behind = ours.subjects.iter().any(|x| x.behind);
				let occluded = ours.subjects.iter().any(|x| x.hidden >= 0.5);
				assert_eq!((clipped, behind, occluded), (check.get("clipped") == Some(&Value::Bool(true)), check.get("behindCamera") == Some(&Value::Bool(true)), check.get("occluded") == Some(&Value::Bool(true))), "{name} {id} f{frame}");
				let issue = issues.iter().find(|i| num(i, "frame") as u32 == frame);
				for sub in issue.and_then(|i| i.get("subjects")).and_then(Value::as_arr).unwrap_or(&[]) {
					let sid = sub.get("id").and_then(Value::as_str).unwrap();
					let mine = ours.subjects.iter().find(|x| x.id == sid).unwrap();
					let codes: Vec<&str> = sub.get("codes").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_str).collect();
					let my_codes: Vec<&str> = [(mine.clipped, "CLIPPED"), (mine.behind, "BEHIND_CAMERA"), (mine.hidden >= 0.5, "OCCLUDED")].iter().filter(|(on, _)| *on).map(|(_, c)| *c).collect();
					assert_eq!(my_codes, codes, "{name} {id} f{frame} {sid}");
					assert!(close(math_round3(mine.in_frame), num(sub, "inFrame"), 1e-9), "{name} {id} f{frame} {sid} inFrame {} vs {}", mine.in_frame, num(sub, "inFrame"));
					assert!(close(math_round3(mine.hidden), num(sub, "hidden"), 1e-9), "{name} {id} f{frame} {sid} hidden {} vs {}", mine.hidden, num(sub, "hidden"));
				}
				frames += 1;
			}
		}
	}
	assert!(cameras >= 20 && frames >= 30, "{cameras} {frames}");
}

fn math_round3(v: f64) -> f64 {
	cc_doc::math::round(v * 1000.0) / 1000.0
}

#[test]
fn the_rest_heights_of_the_fixtures_pins_equal_their_stored_heights() {
	// Every sitting or lying pin the base rested (no y in the script) stores the base's rest height; the kernel's
	// rest over the same document must give the same number. Pins with a script height are skipped.
	let mut checked = 0;
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let decls = json::parse(&read(name, "decls.json")).unwrap();
		let base = json::parse(&read(name, "facts.json")).unwrap();
		let set = Set::of(&doc);
		for d in decls.get("names").and_then(Value::as_arr).unwrap() {
			let value = d.get("value").unwrap();
			if value.get("kind").and_then(Value::as_str) != Some("person") {
				continue;
			}
			let id = base.path(&["names", d.get("name").and_then(Value::as_str).unwrap()]).and_then(Value::as_str).unwrap();
			let c = doc.characters().into_iter().find(|c| c.id == id).unwrap();
			if c.posture != cc_doc::model::Posture::Stand {
				let r = person::rest_height(&set, c.posture, c.x, c.z, c.rot, path::scale_of(&c));
				assert_eq!(r.y, c.y, "{name} {id} start");
				checked += 1;
			}
		}
	}
	assert!(checked >= 3, "{checked}");
}

#[test]
fn every_fixture_measures_without_error() {
	for name in FIXTURES {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let facts = cc_measure::facts(&doc, &MeasureOptions::default()).unwrap();
		assert_eq!(facts.iter().filter(|f| f.kind == cc_measure::FactKind::NotMeasured).count(), doc.uninterpreted().len(), "{name}");
	}
}
