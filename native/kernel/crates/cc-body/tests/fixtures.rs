//! The human fixtures (native/kernel/fixtures-human) through the document the kernel owns: every record of a
//! human project, its saved takes included, comes back byte for byte (CONTRACT-HUMAN.md 2.4). The body lane adds
//! the comparisons with `<name>.facts.json` here.

use cc_doc::model::Document;
use cc_doc::Value;

const NAMES: [&str; 5] = ["h01-stand", "h02-walk", "h03-sit", "h04-two", "h05-imported"];

fn read(name: &str, suffix: &str) -> String {
	let path = format!("{}/../../fixtures-human/{name}{suffix}", env!("CARGO_MANIFEST_DIR"));
	std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn a_human_project_with_takes_is_carried_byte_for_byte() {
	let mut bytes = 0;
	for name in NAMES {
		for suffix in [".cclayproject", ".before.cclayproject"] {
			let text = read(name, suffix);
			let doc = Document::parse(&text).unwrap_or_else(|e| panic!("{name}{suffix}: {e}"));
			assert_eq!(format!("{}\n", doc.to_json_pretty()), text, "{name}{suffix}");
			bytes += text.len();
		}
	}
	println!("{} documents, {bytes} bytes, 0 different", NAMES.len() * 2);
}

#[test]
fn every_fixture_holds_a_rig_figure_with_a_raw_take() {
	let mut takes = 0;
	for name in NAMES {
		let doc = Document::parse(&read(name, ".cclayproject")).unwrap();
		assert_eq!(doc.form().as_str(), "human", "{name}");
		for row in doc.characters().iter().filter(|c| c.is_rig_model() && c.has_take) {
			let raw = doc.character_value(&row.id).and_then(|v| v.path(&["motionTake", "spec", "raw"])).unwrap_or_else(|| panic!("{name}: {} has no raw track", row.id));
			assert_eq!(raw.get("schema").and_then(Value::as_str), Some(cc_body::RAW_TRACK_SCHEMA));
			assert_eq!(raw.get("bones").and_then(Value::as_arr).map(|b| b.len()), Some(cc_body::BONE_COUNT));
			takes += 1;
		}
		let facts = cc_doc::json::parse(&read(name, ".facts.json")).unwrap();
		assert!(facts.get("bodies").and_then(Value::as_arr).is_some_and(|b| !b.is_empty()), "{name}: facts");
	}
	assert_eq!(takes, 6);
	println!("{takes} takes in {} documents", NAMES.len());
}

fn nums(v: &Value) -> Vec<f64> {
	v.as_arr().unwrap_or(&[]).iter().filter_map(Value::as_f64).collect()
}

fn far(a: &[f64], b: &[f64]) -> f64 {
	assert_eq!(a.len(), b.len());
	a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
}

/// CONTRACT-HUMAN.md 9 (body): joints and part boxes equal `bodies[].frames[]` within 0.0001 m at every sampled
/// frame, and the lowest points equal. The fixture's numbers are rounded to 5 decimals (0.000005).
#[test]
fn joints_parts_and_lowest_points_equal_the_fixtures() {
	let tolerance = 1e-4;
	let (mut compared, mut worst_joint, mut worst_part, mut worst_low, mut worst_quat) = (0, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
	for name in NAMES {
		let doc = Document::parse(&read(name, ".cclayproject")).unwrap();
		let facts = cc_doc::json::parse(&read(name, ".facts.json")).unwrap();
		let look = cc_body::look_of(&doc).unwrap();
		assert_eq!(Some(look.name.as_str()), facts.get("look").and_then(Value::as_str), "{name}: the look");
		let bodies = cc_body::bodies(&doc).unwrap();
		for expected in facts.get("bodies").and_then(Value::as_arr).unwrap() {
			let id = expected.get("id").and_then(Value::as_str).unwrap();
			let body = bodies.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("{name}: no body {id}"));
			assert!(matches!(body.state, cc_body::BodyState::Posed(_)), "{name}: {id} is {:?}", body.state);
			assert!((body.size - expected.get("scale").and_then(Value::as_f64).unwrap()).abs() < 1e-9, "{name}: {id} size");
			for frame in expected.get("frames").and_then(Value::as_arr).unwrap() {
				let f = frame.get("frame").and_then(Value::as_f64).unwrap() as u32;
				let pose = cc_body::pose_at(&doc, body, f).unwrap();
				for (j, want) in frame.get("joints").and_then(Value::as_arr).unwrap().iter().enumerate() {
					worst_joint = worst_joint.max(far(&pose.joints[j], &nums(want)));
				}
				for (j, want) in frame.get("quats").and_then(Value::as_arr).unwrap().iter().enumerate() {
					let (q, w) = (pose.quats[j], nums(want));
					// q and -q are one turn
					let d = far(&q, &w).min(far(&[-q[0], -q[1], -q[2], -q[3]], &w));
					worst_quat = worst_quat.max(d);
				}
				let parts = cc_body::parts_at(look, body, &pose).unwrap();
				let want_parts = frame.get("parts").and_then(Value::as_arr).unwrap();
				assert_eq!(parts.len(), want_parts.len());
				for (p, w) in parts.iter().zip(want_parts) {
					assert_eq!(Some(p.name.as_str()), w.get("name").and_then(Value::as_str));
					worst_part = worst_part.max(far(&p.centre, &nums(w.get("centre").unwrap()))).max(far(&p.half, &nums(w.get("half").unwrap())));
				}
				let (foot, joint) = cc_body::lowest_at(body, &pose).unwrap();
				worst_low = worst_low.max((foot - frame.get("lowestFootY").and_then(Value::as_f64).unwrap()).abs()).max((joint - frame.get("lowestJointY").and_then(Value::as_f64).unwrap()).abs());
				compared += 1;
			}
		}
	}
	println!("{compared} body frames: joints within {worst_joint:.7} m, quaternions within {worst_quat:.7}, parts within {worst_part:.7} m, lowest points within {worst_low:.7} m");
	assert!(compared > 60);
	for (what, worst) in [("joints", worst_joint), ("parts", worst_part), ("lowest", worst_low), ("quats", worst_quat)] {
		assert!(worst <= tolerance, "{what}: {worst}");
	}
}

#[test]
fn the_imported_row_is_not_read_and_says_why() {
	let doc = Document::parse(&read("h05-imported", ".cclayproject")).unwrap();
	let imported = doc.characters().into_iter().find(|c| c.id == "char-imp").unwrap();
	let why = cc_body::rig_figure(&doc, &imported).unwrap_err();
	let facts = cc_doc::json::parse(&read("h05-imported", ".facts.json")).unwrap();
	assert_eq!(Some(why.as_str()), facts.path(&["carried"]).and_then(Value::as_arr).and_then(|c| c[0].get("why")).and_then(Value::as_str));
	// a row of the rig figure before its motion: no take, the box it is told as
	let before = Document::parse(&read("h01-stand", ".before.cclayproject")).unwrap();
	let bodies = cc_body::bodies(&before).unwrap();
	assert_eq!(bodies.len(), 1);
	assert_eq!(bodies[0].state, cc_body::BodyState::NoTake);
	let b = cc_body::bounds_at(&before, &bodies[0], 0).unwrap();
	assert!((b.max[1] - b.min[1] - 1.652).abs() < 1e-9, "{b:?}");
}

#[test]
fn a_tracked_object_is_where_its_take_puts_it() {
	let doc = Document::parse(&read("h04-two", ".cclayproject")).unwrap();
	let bodies = cc_body::bodies(&doc).unwrap();
	let first = cc_body::object_pose_at(&bodies, "sculpt-2", 0).unwrap().unwrap();
	let pivot = first.pivot.unwrap();
	// the block the install added stands where its record says at frame 0 (x 1, y 0.4, z 0.9)
	assert!((pivot[0] - 1.0).abs() < 1e-4 && (pivot[1] - 0.4).abs() < 1e-4 && (pivot[2] - 0.9).abs() < 1e-4, "{pivot:?}");
	let last = cc_body::object_pose_at(&bodies, "sculpt-2", 191).unwrap().unwrap().pivot.unwrap();
	assert!(((last[0] - pivot[0]).powi(2) + (last[2] - pivot[2]).powi(2)).sqrt() > 0.3, "the carried block moved: {last:?}");
	assert_eq!(cc_body::object_pose_at(&bodies, "sculpt", 10).unwrap(), None);
}

#[test]
fn a_new_human_project_has_the_stage_the_studio_writes() {
	let made = Document::new_project(cc_doc::model::Form::Human);
	let fixture = Document::parse(&read("h01-stand", ".before.cclayproject")).unwrap();
	let keys = |doc: &Document| -> Vec<String> { doc.scene().and_then(|s| s.get("stage")).and_then(Value::as_obj).map(|f| f.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default() };
	assert_eq!(keys(&made), keys(&fixture));
	assert_eq!(made.scene().and_then(|s| s.path(&["stage", "figureBody"])).and_then(Value::as_f64), fixture.scene().and_then(|s| s.path(&["stage", "figureBody"])).and_then(Value::as_f64));
	let boxed = Document::new_project(cc_doc::model::Form::Box);
	assert!(boxed.scene().and_then(|s| s.path(&["stage", "figureBody"])).is_none(), "a box project is made as in round 1");
}

/// CONTRACT-HUMAN.md 2.3 step 2: a row moved and turned after its take went in carries the body (the Studio's rig
/// root holds the row's place); an object the take moves stays where the track holds it in the world (the Studio
/// draws an object track there). The expected places are worked out here from the unmoved document: a turn of 90
/// degrees about +y sends (x, y, z) to (z, y, -x).
#[test]
fn a_row_moved_after_its_take_carries_the_body_and_leaves_the_tracked_object() {
	let text = read("h04-two", ".cclayproject");
	let before = Document::parse(&text).unwrap();
	let mut moved = Document::parse(&text).unwrap();
	let (shift, turn) = ([1.5, 0.2, -0.7], 90.0);
	{
		let row = moved.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap().get_mut(0).unwrap();
		let was = [row.get("x").and_then(Value::as_f64).unwrap(), row.get("y").and_then(Value::as_f64).unwrap_or(0.0), row.get("z").and_then(Value::as_f64).unwrap(), row.get("rot").and_then(Value::as_f64).unwrap()];
		row.set("x", Value::num(was[0] + shift[0]));
		row.set("y", Value::num(was[1] + shift[1]));
		row.set("z", Value::num(was[2] + shift[2]));
		row.set("rot", Value::num(was[3] + turn));
	}
	let moved = Document::parse(&moved.to_json()).unwrap();
	let (a, b) = (cc_body::bodies(&before).unwrap(), cc_body::bodies(&moved).unwrap());
	assert_eq!(a[0].id, "char-h1");
	assert!(matches!(b[0].state, cc_body::BodyState::Posed(_)), "{:?}", b[0].state);
	let from = a[0].at;
	let to = [from[0] + shift[0], from[1] + shift[1], from[2] + shift[2]];
	let mut worst = 0.0f64;
	for f in [0u32, 37, 96, 191] {
		let (p, q) = (cc_body::pose_at(&before, &a[0], f).unwrap(), cc_body::pose_at(&moved, &b[0], f).unwrap());
		for j in 0..cc_body::JOINT_COUNT {
			let d = [p.joints[j][0] - from[0], p.joints[j][1] - from[1], p.joints[j][2] - from[2]];
			let want = [to[0] + d[2], to[1] + d[1], to[2] - d[0]];
			worst = worst.max(far(&q.joints[j], &want));
			// the joint's own forward direction turns with it
			let (ahead, was) = (cc_body::q_rotate(q.quats[j], [0.0, 0.0, 1.0]), cc_body::q_rotate(p.quats[j], [0.0, 0.0, 1.0]));
			worst = worst.max(far(&ahead, &[was[2], was[1], -was[0]]));
		}
		// the other body's row did not move: neither did it
		assert_eq!(cc_body::pose_at(&before, &a[1], f).unwrap(), cc_body::pose_at(&moved, &b[1], f).unwrap());
		// the block char-h1's take moves is where the track holds it, in both documents
		assert_eq!(cc_body::object_pose_at(&a, "sculpt-2", f).unwrap(), cc_body::object_pose_at(&b, "sculpt-2", f).unwrap(), "f{f}");
	}
	assert!(worst < 1e-9, "{worst}");
	println!("a row moved by {shift:?} and turned {turn} degrees: 68 joints and their forward directions within {worst:.12} m of the turn worked out by hand; the tracked object unmoved");
}
