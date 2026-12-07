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

/// 03-multi-shot without the shots at `drop` (indices in stored order): a timeline with frames no shot owns.
fn multi_shot_without(drop: &[usize]) -> Document {
	let mut root = cc_doc::json::parse(&read("fixtures", "03-multi-shot.cclayproject")).unwrap();
	let scene = &mut root.get_mut("scenes").unwrap().get_mut("scenes").unwrap().as_arr_mut().unwrap()[0];
	let shots = scene.get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap();
	for i in drop.iter().rev() {
		shots.remove(*i);
	}
	Document::from_value(root).unwrap()
}

#[test]
fn a_frame_no_shot_owns_is_drawn_through_the_shot_before_it_held() {
	let (w, h) = (96, 54);
	// shots 0-59, 60-131 (three camera keys), 132-199, 200-239 of a 360-frame timeline
	let all = doc("fixtures", "03-multi-shot.cclayproject");
	let ids: Vec<String> = all.shots().iter().map(|s| s.id.clone()).collect();
	let draw = |d: &Document, view: View, frame: u32| encode_png(&render(d, &RenderRequest { view, frame, width: w, height: h }).unwrap());
	// between two shots: the camera of the shot that ended before the frame, as it stood at that shot's last frame
	let between = multi_shot_without(&[2]);
	assert_eq!(timeline_frames(&between), 360);
	let held = cc_measure::camera::camera_at(&between, &ids[1], 131.0).unwrap();
	for f in [132u32, 165, 199] {
		assert!(draw(&between, View::Timeline, f) == draw(&between, View::Free(held), f), "f{f} between two shots");
		assert_eq!(render(&between, &RenderRequest { view: View::ShotAtFrame, frame: f, width: w, height: h }).unwrap_err().code, ErrorCode::NotFound, "f{f}: without the timeline view a frame no shot owns stays an error");
	}
	// the moving camera of the shot before is held where it ended, not where it began
	assert!(draw(&between, View::Timeline, 165) != draw(&between, View::Free(cc_measure::camera::camera_at(&between, &ids[1], 60.0).unwrap()), 165));
	assert!(draw(&between, View::Timeline, 200) == draw(&between, View::Shot(ids[3].clone()), 200));
	// before every shot: the first shot's camera as it opens
	let late = multi_shot_without(&[0, 1]);
	let opening = cc_measure::camera::camera_at(&late, &ids[2], 132.0).unwrap();
	for f in [0u32, 70, 131] {
		assert!(draw(&late, View::Timeline, f) == draw(&late, View::Free(opening), f), "f{f} before the first shot");
	}
	// the same frames on several threads
	let dir = scratch("gap");
	let one = render_frames(&between, &View::Timeline, 120, 210, w, h, &dir).unwrap();
	let want = bytes(&one);
	let dir0 = scratch("gap-0");
	assert!(bytes(&render_frames_threaded(&between, &View::Timeline, 120, 210, w, h, &dir0, 0).unwrap()) == want);
	assert!(want[45] == draw(&between, View::Timeline, 165));
	let _ = std::fs::remove_dir_all(&dir);
	let _ = std::fs::remove_dir_all(&dir0);
}

#[test]
fn the_timeline_s_length_follows_the_takes_and_the_shots() {
	// src/timeline-extent.js: the longest take when a row holds one, else the timeline's own length; never ending
	// before a shot's last frame. h03-sit: one take of 216 frames, frameCount 216, no shot.
	let with = |frame_count: f64, shot: Option<(f64, f64)>, take: bool| {
		let mut root = cc_doc::json::parse(&read("fixtures-human", "h03-sit.cclayproject")).unwrap();
		let scene = &mut root.get_mut("scenes").unwrap().get_mut("scenes").unwrap().as_arr_mut().unwrap()[0];
		if !take {
			for row in scene.get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap() {
				row.set("motionTake", Value::Null);
			}
		}
		let shots = scene.get_mut("shotDocument").unwrap();
		shots.set("frameCount", Value::num(frame_count));
		if let Some((start, end)) = shot {
			// a shot record as the multi-shot fixture holds one, moved to the wanted frames
			let mut record = cc_doc::json::parse(&read("fixtures", "03-multi-shot.cclayproject")).unwrap().path(&["scenes", "scenes"]).unwrap().as_arr().unwrap()[0].path(&["shotDocument", "shots"]).unwrap().as_arr().unwrap()[0].clone();
			record.set("startFrame", Value::num(start));
			record.set("endFrame", Value::num(end));
			for key in record.get_mut("cameraKeys").unwrap().as_arr_mut().unwrap() {
				key.set("frame", Value::num(start));
			}
			shots.set("shots", Value::Arr(vec![record]));
		}
		timeline_frames(&Document::from_value(root).unwrap())
	};
	assert_eq!(with(216.0, None, true), 216);
	// a timeline longer than its longest take is recorded to the take's end
	assert_eq!(with(480.0, None, true), 216);
	// unless a shot ends later: then to that shot's last frame
	assert_eq!(with(480.0, Some((0.0, 299.0)), true), 300);
	assert_eq!(with(480.0, Some((0.0, 99.0)), true), 216);
	// no take: the timeline's own length, and again never before a shot's end
	assert_eq!(with(480.0, None, false), 480);
	assert_eq!(with(240.0, Some((0.0, 99.0)), false), 240);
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
