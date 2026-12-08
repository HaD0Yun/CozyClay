//! The draw lane's proofs (CONTRACT-HUMAN.md 6.1, 9 draw): a rig figure is drawn as the part boxes the JavaScript's
//! own joints give (`facts.json` `bodies[].frames[].parts`) and shows on the picture where those boxes project. The
//! frames, the timeline view and the video moved to cc-gpu (cc-viewport picture.rs; the kernel's `frames` and
//! cozykernel's `video`, proved in crates/cc-cli/tests).

use cc_doc::model::Document;
use cc_doc::Value;
use cc_measure::Camera;
use cc_render::figure::{figure_boxes, part_color, LOOK_WHITE};
use cc_render::coverage;

const HUMAN: [&str; 5] = ["h01-stand", "h02-walk", "h03-sit", "h04-two", "h05-imported"];


fn read(dir: &str, file: &str) -> String {
	let path = format!("{}/../../{dir}/{file}", env!("CARGO_MANIFEST_DIR"));
	std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn doc(dir: &str, file: &str) -> Document {
	Document::parse(&read(dir, file)).unwrap()
}

/// A camera at `eye` looking at `look` (CONTRACT.md 6.3's exact framing), 16:9.
fn looking(eye: [f64; 3], look: [f64; 3], fov_deg: f64) -> Camera {
	let d = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
	Camera { position: eye, yaw: (-d[0]).atan2(-d[2]), pitch: d[1].atan2(d[0].hypot(d[2])), fov_deg, roll_deg: 0.0, aspect: 16.0 / 9.0 }
}


fn arr3(v: &Value) -> [f64; 3] {
	let a = v.as_arr().unwrap();
	[a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

#[test]
fn a_figure_is_drawn_as_its_part_boxes_where_they_project() {
	let (mut parts, mut seen) = (0, 0);
	for name in HUMAN {
		let d = doc("fixtures-human", &format!("{name}.cclayproject"));
		let js = cc_doc::json::parse(&read("fixtures-human", &format!("{name}.facts.json"))).unwrap();
		for body in js.get("bodies").and_then(Value::as_arr).unwrap() {
			let id = body.get("id").and_then(Value::as_str).unwrap();
			for at in body.get("frames").and_then(Value::as_arr).unwrap() {
				let frame = at.get("frame").and_then(Value::as_f64).unwrap() as u32;
				let mine: Vec<_> = figure_boxes(&d, frame).unwrap().into_iter().filter(|b| b.character_id == id).collect();
				let want = at.get("parts").and_then(Value::as_arr).unwrap();
				assert_eq!(mine.len(), want.len(), "{name} {id} f{frame}");
				for (b, w) in mine.iter().zip(want) {
					assert_eq!(b.part, w.get("name").and_then(Value::as_str).unwrap());
					let (c, h) = (arr3(w.get("centre").unwrap()), arr3(w.get("half").unwrap()));
					for k in 0..3 {
						assert!((b.centre[k] - c[k]).abs() < 1e-4 && (b.half[k] - h[k]).abs() < 1e-4, "{name} {id} f{frame} {}: {:?} {:?} against {c:?} {h:?}", b.part, b.centre, b.half);
					}
				}
				// the camera 4 m off the hips, looking at them: each part's middle is on the picture of that figure
				let hips = arr3(&at.get("joints").and_then(Value::as_arr).unwrap()[0]);
				let camera = looking([hips[0] + 2.4, hips[1] + 0.6, hips[2] + 3.2], hips, 50.0);
				let (w, h) = (320u32, 180u32);
				let (ids, owners) = coverage(&d, &camera, frame, w, h, Some(id)).unwrap();
				assert_eq!(ids, vec![id.to_string()], "{name} {id} f{frame}");
				let projector = cc_measure::camera::Projector::of(&camera);
				for b in &mine {
					parts += 1;
					let c = projector.to_camera(b.centre);
					assert!(c[2] < -0.05, "{name} {id} f{frame} {} is in front of the camera", b.part);
					let (nx, ny) = (c[0] / -c[2] / (camera.aspect * projector.tan_v), c[1] / -c[2] / projector.tan_v);
					let (px, py) = (((nx + 1.0) * 0.5 * w as f64) as u32, ((1.0 - ny) * 0.5 * h as f64) as u32);
					assert!(px < w && py < h, "{name} {id} f{frame} {} in the picture", b.part);
					if owners[(py * w + px) as usize] == Some(0) {
						seen += 1;
					}
				}
			}
		}
	}
	println!("{parts} part boxes against the JavaScript's, {seen} on the picture at their middle");
	assert!(parts > 1000);
	assert_eq!(seen, parts, "every part's middle shows its figure");
}

#[test]
fn colours_are_the_tint_or_the_look_s_with_the_right_side_darker() {
	let d = doc("fixtures-human", "h04-two.cclayproject");
	let boxes = figure_boxes(&d, 0).unwrap();
	let of = |id: &str, part: &str| boxes.iter().find(|b| b.character_id == id && b.part == part).unwrap().rgb;
	assert_eq!(of("char-h1", "LeftArm"), LOOK_WHITE);
	assert_eq!(of("char-h1", "RightArm"), part_color(LOOK_WHITE, "RightArm"));
	assert_eq!(part_color(LOOK_WHITE, "RightArm"), [0xb0, 0xb0, 0xae]);
	assert_eq!(of("lowvis-b", "Head"), [0x8f, 0xa8, 0xc2]);
	// an imported rig is carried, not drawn; a box project draws none of its rig rows
	assert!(figure_boxes(&doc("fixtures-human", "h05-imported.cclayproject"), 0).unwrap().iter().all(|b| b.character_id == "char-h1"));
	assert!(figure_boxes(&doc("fixtures", "06-human-carried.cclayproject"), 0).unwrap().is_empty());
	// a figure with no take is its one box
	let before = figure_boxes(&doc("fixtures-human", "h01-stand.before.cclayproject"), 0).unwrap();
	assert_eq!(before.iter().map(|b| b.part.as_str()).collect::<Vec<_>>(), vec!["body"]);
}


#[test]
fn an_object_a_take_moves_is_drawn_where_its_track_puts_it() {
	// h04-two: the take of char-h1 carries the block "sculpt-2" away from where its record stands
	let d = doc("fixtures-human", "h04-two.cclayproject");
	let bodies = cc_body::bodies(&d).unwrap();
	let record = d.objects().into_iter().find(|o| o.id == "sculpt-2").unwrap();
	let (w, h) = (320u32, 180u32);
	let mut checked = 0;
	for frame in [0u32, 96, 120, 144, 191] {
		let pose = cc_body::object_pose_at(&bodies, "sculpt-2", frame).unwrap().unwrap();
		let (pivot, quat) = (pose.pivot.unwrap(), pose.quat.unwrap());
		// the block is 0.2 m high: its middle is 0.1 m over its base pivot, along its own up
		let up = cc_body::q_rotate(quat, [0.0, 0.1, 0.0]);
		let on_track = [pivot[0] + up[0], pivot[1] + up[1], pivot[2] + up[2]];
		let on_record = [record.x, record.y + 0.1, record.z];
		let apart = ((on_track[0] - on_record[0]).powi(2) + (on_track[1] - on_record[1]).powi(2) + (on_track[2] - on_record[2]).powi(2)).sqrt();
		let middle = [(on_track[0] + on_record[0]) / 2.0, (on_track[1] + on_record[1]) / 2.0, (on_track[2] + on_record[2]) / 2.0];
		// a camera off to the side of the line between the two places, so they stand apart on the picture
		let side = [-(on_track[2] - on_record[2]), 0.0, on_track[0] - on_record[0]];
		let n = (side[0] * side[0] + side[2] * side[2]).sqrt();
		let eye = if n > 1e-6 { [middle[0] + side[0] / n * 4.0, middle[1] + 2.0, middle[2] + side[2] / n * 4.0] } else { [middle[0] + 4.0, middle[1] + 2.0, middle[2] + 0.5] };
		let camera = looking(eye, middle, 50.0);
		let (ids, owners) = coverage(&d, &camera, frame, w, h, Some("sculpt-2")).unwrap();
		assert_eq!(ids, vec!["sculpt-2".to_string()], "f{frame}");
		let projector = cc_measure::camera::Projector::of(&camera);
		let pixel = |p: [f64; 3]| {
			let c = projector.to_camera(p);
			let (nx, ny) = (c[0] / -c[2] / (camera.aspect * projector.tan_v), c[1] / -c[2] / projector.tan_v);
			(((nx + 1.0) * 0.5 * w as f64) as u32, ((1.0 - ny) * 0.5 * h as f64) as u32)
		};
		let (tx, ty) = pixel(on_track);
		assert_eq!(owners[(ty * w + tx) as usize], Some(0), "f{frame}: the block shows where its track puts it");
		if apart > 0.5 {
			let (rx, ry) = pixel(on_record);
			assert_eq!(owners[(ry * w + rx) as usize], None, "f{frame}: the block does not show where its record stands ({apart:.2} m away)");
			checked += 1;
		}
	}
	assert!(checked >= 2, "the track carries the block away from its record on {checked} of the frames looked at");
}
