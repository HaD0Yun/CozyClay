//! The draw lane's proofs (CONTRACT-HUMAN.md 6.1, 9 draw): frames drawn on several threads are the bytes drawn one
//! by one; a rig figure is drawn as the part boxes the JavaScript's own joints give (`facts.json`
//! `bodies[].frames[].parts`) and shows on the picture where those boxes project; the timeline view and its frame
//! count.

use cc_doc::model::Document;
use cc_doc::{ErrorCode, Value};
use cc_measure::Camera;
use cc_render::figure::{figure_boxes, part_color, LOOK_WHITE};
use cc_render::{coverage, encode_png, render, render_frames, render_frames_threaded, timeline_frames, RenderRequest, View};

const HUMAN: [&str; 5] = ["h01-stand", "h02-walk", "h03-sit", "h04-two", "h05-imported"];
const BOX: [&str; 5] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap"];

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

fn scratch(name: &str) -> String {
	let dir = std::env::temp_dir().join(format!("cc-render-draw-{}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	dir.to_string_lossy().into_owned()
}

fn bytes(files: &[String]) -> Vec<Vec<u8>> {
	files.iter().map(|f| std::fs::read(f).unwrap()).collect()
}

/// Every frame of a view through `render_frames` (one by one) and `render_frames_threaded` with 2, 3 and 0 (one
/// per core) threads: the same file names in frame order and the same bytes, and the bytes `render` gives.
fn same_on_threads(doc: &Document, view: &View, from: u32, to: u32, label: &str) -> usize {
	let (w, h) = (128, 72);
	let one_dir = scratch(&format!("{label}-1"));
	let one = render_frames(doc, view, from, to, w, h, &one_dir).unwrap();
	assert_eq!(one.len() as u32, to - from + 1, "{label}");
	let want = bytes(&one);
	for threads in [2u32, 3, 0] {
		let dir = scratch(&format!("{label}-{threads}"));
		let got = render_frames_threaded(doc, view, from, to, w, h, &dir, threads).unwrap();
		assert_eq!(got.iter().map(|f| f.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>(), one.iter().map(|f| f.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>(), "{label}: names on {threads} threads");
		assert!(bytes(&got) == want, "{label}: bytes on {threads} threads");
		let _ = std::fs::remove_dir_all(&dir);
	}
	for (i, frame) in (from..=to).enumerate().step_by(17) {
		let image = render(doc, &RenderRequest { view: view.clone(), frame, width: w, height: h }).unwrap();
		assert!(encode_png(&image) == want[i], "{label}: frame {frame} against render");
	}
	let _ = std::fs::remove_dir_all(&one_dir);
	want.len()
}

#[test]
fn frames_on_several_threads_are_the_frames_drawn_one_by_one() {
	let mut frames = 0;
	for name in BOX {
		let d = doc("fixtures", &format!("{name}.cclayproject"));
		frames += same_on_threads(&d, &View::Timeline, 0, timeline_frames(&d) - 1, name);
		frames += same_on_threads(&d, &View::Plan, 0, 47, &format!("{name}-plan"));
	}
	for name in HUMAN {
		let d = doc("fixtures-human", &format!("{name}.cclayproject"));
		let camera = looking([4.5, 2.0, -2.5], [0.4, 0.8, 0.8], 46.0);
		frames += same_on_threads(&d, &View::Free(camera), 0, timeline_frames(&d) - 1, name);
		frames += same_on_threads(&d, &View::Plan, 0, timeline_frames(&d) - 1, &format!("{name}-plan"));
	}
	println!("{frames} frames compared on 1, 2, 3 and all threads");
	assert!(frames > 3000);
}

#[test]
fn a_failing_frame_fails_the_range_on_every_thread_count() {
	// 03-multi-shot's shots end at frame 239: frame 240 has no shot that owns it
	let d = doc("fixtures", "03-multi-shot.cclayproject");
	for threads in [1u32, 2, 0] {
		let dir = scratch(&format!("fail-{threads}"));
		let error = render_frames_threaded(&d, &View::ShotAtFrame, 230, 250, 64, 36, &dir, threads).unwrap_err();
		assert_eq!(error.code, ErrorCode::NotFound, "{threads} threads");
		assert!(error.message.contains("240"), "{threads} threads: the first failing frame is named: {}", error.message);
		let _ = std::fs::remove_dir_all(&dir);
	}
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
fn the_timeline_is_what_the_studio_records() {
	// a box project records the timeline's length; a human project with takes the longest take (never before a
	// shot's end)
	for name in BOX {
		assert_eq!(timeline_frames(&doc("fixtures", &format!("{name}.cclayproject"))), 360, "{name}");
	}
	for (name, frames) in [("h01-stand", 96), ("h02-walk", 168), ("h03-sit", 216), ("h04-two", 192), ("h05-imported", 120)] {
		assert_eq!(timeline_frames(&doc("fixtures-human", &format!("{name}.cclayproject"))), frames, "{name}");
	}
	let d = doc("fixtures", "03-multi-shot.cclayproject");
	let shots = d.shots();
	let (w, h) = (96, 54);
	let draw = |view: View, frame: u32| encode_png(&render(&d, &RenderRequest { view, frame, width: w, height: h }).unwrap());
	// inside a shot: that shot's camera
	for s in &shots {
		let f = ((s.start_frame + s.end_frame) / 2.0) as u32;
		assert!(draw(View::Timeline, f) == draw(View::Shot(s.id.clone()), f), "{} f{f}", s.id);
	}
	// after the last shot: its camera at its last frame, held; the people still move
	let last = shots.iter().max_by(|a, b| a.end_frame.partial_cmp(&b.end_frame).unwrap()).unwrap();
	let held = cc_measure::camera::camera_at(&d, &last.id, last.end_frame).unwrap();
	for f in [240u32, 300, 359] {
		assert!(draw(View::Timeline, f) == draw(View::Free(held), f), "f{f}");
	}
	// no shot: no camera
	let empty = doc("fixtures", "07-empty.cclayproject");
	assert_eq!(render(&empty, &RenderRequest { view: View::Timeline, frame: 0, width: w, height: h }).unwrap_err().code, ErrorCode::NotFound);
}
