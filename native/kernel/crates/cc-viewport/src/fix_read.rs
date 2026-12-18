//! Send fixes on the kernel (lane cast-fix): the engine part of `src/fix-send.js` that posed the page's three.js rig.
//! The chip's words, the composer and the image encoder stay in the page (src/shell/FixTools.jsx,
//! src/kernel/fix-kernel.js); `motion.fixDeltas` (motion.rs, cc-pose m/fix_send.rs) already answers `deltasOf`.
//!
//! - `fix.read` { view, active, frame, track, shown }: `readAt` for "original" and "fixed" at the island's `frame` on
//!   the session's document (cc-pose `bind::session::fix_read`: Pose mode open on the active character at the
//!   playhead), then the rig back at the playhead in the page's fix view `shown` and the anchor read there. Answers
//!   `{ before, after, anchor }`: each view `{ bones: { POSE_BONES id: [x, y, z] }, rig: [[name, position,
//!   quaternion]...] }` or null, the anchor `[x, y, z]` or null.
//! - `fix.hold` { active, rig }: the bones a still draws character `active` with (a view's `rig` of `fix.read`; null
//!   lets go): the JS posed its live rig and drew the view at once (`captureView`), so the picture of a view is the
//!   page's document drawn with that character's bones held (cc-view's pose layer, pose.rs `layer`).
//! - `side_by_side` (web.rs `fix_side_by_side`): `sideBySide(before, after)`, the two stills in one picture with
//!   their labels.
use crate::tool_picture::canvas::{paint, Align, Canvas};
use cc_doc::json::Value;
use cc_pose::bind::session::{FixPose, RunOptions};
use std::cell::RefCell;

pub const METHODS: [&str; 2] = ["fix.read", "fix.hold"];

thread_local! {
	static HELD: RefCell<Option<(String, Vec<(String, [f64; 3], [f64; 4])>)>> = const { RefCell::new(None) };
}

/// The held bones over a posed rig of character `entry` (pose.rs `layer` asks first): true when it held them.
pub fn held(entry: &Value, rig: &mut cc_view::scene::rig_model::RigModel) -> bool {
	let Some(id) = entry.get("id").and_then(Value::as_str) else { return false };
	HELD.with(|h| {
		let h = h.borrow();
		let Some((_, bones)) = h.as_ref().filter(|(k, _)| k == id) else { return false };
		for (i, name) in rig.bone_names.iter().enumerate() {
			if let Some((_, p, q)) = bones.iter().find(|(n, ..)| n == name) {
				rig.position[i] = *p;
				rig.quaternion[i] = *q;
			}
		}
		true
	})
}

fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

fn pose_value(p: &FixPose) -> Value {
	Value::obj(vec![
		("bones", Value::Obj(p.pose.iter().map(|(id, e)| (id.clone(), nums(e))).collect())),
		("rig", Value::Arr(p.bones.iter().map(|(n, pos, q)| Value::Arr(vec![Value::str(n), nums(pos), nums(q)])).collect())),
	])
}

fn arr<const N: usize>(v: &Value) -> Option<[f64; N]> {
	let a = v.as_arr().filter(|a| a.len() == N)?;
	Some(std::array::from_fn(|i| a[i].as_f64().unwrap_or(f64::NAN)))
}

fn rig_of(v: &Value) -> Option<Vec<(String, [f64; 3], [f64; 4])>> {
	v.as_arr()?.iter().map(|b| Some((b.get_index(0)?.as_str()?.to_string(), arr::<3>(b.get_index(1)?)?, arr::<4>(b.get_index(2)?)?))).collect()
}

trait Index {
	fn get_index(&self, i: usize) -> Option<&Value>;
}
impl Index for Value {
	fn get_index(&self, i: usize) -> Option<&Value> {
		self.as_arr()?.get(i)
	}
}

/// One `fix.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"fix.read" => {
			let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
			let (root, playhead) = cc_view::page::surface::with_view(&name, |s| (crate::pose::root_of(&s.doc), s.frame as f64))?;
			let active = params.get("active").and_then(Value::as_str).map(str::to_string);
			let frame = params.get("frame").and_then(Value::as_f64).ok_or("frame must be a number")?;
			let track = params.get("track").and_then(Value::as_str).unwrap_or("");
			let shown = params.get("shown").and_then(Value::as_str).unwrap_or("fixed");
			let opts = RunOptions { active, frame: params.get("playhead").and_then(Value::as_f64).unwrap_or(playhead) };
			let read = cc_pose::bind::session::fix_read(&root, &opts, frame, track, shown).map_err(|receipt| receipt.get("message").and_then(Value::as_str).unwrap_or("the fix could not be read").to_string())?;
			Ok(Value::obj(vec![
				("before", read.before.as_ref().map(pose_value).unwrap_or(Value::Null)),
				("after", read.after.as_ref().map(pose_value).unwrap_or(Value::Null)),
				("anchor", read.anchor.map(|a| nums(&a)).unwrap_or(Value::Null)),
			]))
		}
		"fix.hold" => {
			let active = params.get("active").and_then(Value::as_str).map(str::to_string);
			let rig = params.get("rig").filter(|r| !r.is_null()).map(|r| rig_of(r).ok_or("rig must be [[name, position, quaternion]...]")).transpose()?;
			HELD.with(|h| *h.borrow_mut() = active.zip(rig));
			Ok(Value::Bool(true))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

/// fix-send.js's labels over each half (the bundled typeface draws Latin letters: the page's words in English).
pub const BEFORE_LABEL: &str = "Before (take)";
pub const AFTER_LABEL: &str = "After (fixed)";

/// fix-send.js `sideBySide(before, after)`: `before` and `after` (RGBA, rows bottom first, as a capture answers) side
/// by side in one picture, a dark band 28 px high along the top with each half's label in white 16 px at 12 px in,
/// and a white line 2 px wide between them. Answers RGBA rows top first, width and height. Where a picture is shorter
/// than the other the canvas stays black (the JS's transparent canvas encoded as a JPEG).
pub fn side_by_side(before: &[u8], bw: u32, bh: u32, after: &[u8], aw: u32, ah: u32) -> (Vec<u8>, u32, u32) {
	let (w, h) = (bw + aw, bh.max(ah));
	let mut c = Canvas::new(w, h, "#000");
	let mut draw = |src: &[u8], sw: u32, sh: u32, x0: u32| {
		for row in 0..sh {
			let from = ((sh - 1 - row) * sw * 4) as usize;
			let to = ((row * w + x0) * 4) as usize;
			let n = (sw * 4) as usize;
			if let (Some(s), Some(d)) = (src.get(from..from + n), c.rgba.get_mut(to..to + n)) {
				for (dp, sp) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
					dp[..3].copy_from_slice(&sp[..3]);
					dp[3] = 255;
				}
			}
		}
	};
	draw(before, bw, bh, 0);
	draw(after, aw, ah, bw);
	c.fill_rect(0.0, 0.0, w as f64, 28.0, paint("rgba(0,0,0,0.55)"));
	c.font_px = 16.0;
	c.fill_text(BEFORE_LABEL, 12.0, 14.0, Align::Left, paint("#fff"));
	c.fill_text(AFTER_LABEL, bw as f64 + 12.0, 14.0, Align::Left, paint("#fff"));
	c.fill_rect(bw as f64 - 1.0, 0.0, 2.0, h as f64, paint("#fff"));
	(c.rgba, w, h)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The halves keep their pixels (flipped to rows top first), the band darkens the top, the line is white.
	#[test]
	fn side_by_side_as_the_js_lays_it_out() {
		// before: 40 x 40 red, after: 30 x 50 green (rows bottom first: the bottom row first)
		let before: Vec<u8> = (0..40 * 40).flat_map(|_| [200u8, 0, 0, 255]).collect();
		let mut after: Vec<u8> = (0..30 * 50).flat_map(|_| [0u8, 200, 0, 255]).collect();
		// the after's bottom row blue, to see the flip
		for px in after[..30 * 4].chunks_exact_mut(4) {
			px.copy_from_slice(&[0, 0, 200, 255]);
		}
		let (rgba, w, h) = side_by_side(&before, 40, 40, &after, 30, 50);
		assert_eq!((w, h), (70, 50));
		let at = |x: u32, y: u32| &rgba[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize];
		assert_eq!(at(5, 35), [200, 0, 0, 255]);
		assert_eq!(at(60, 49), [0, 0, 200, 255]);
		assert_eq!(at(60, 40), [0, 200, 0, 255]);
		// below the before's 40 rows: black
		assert_eq!(at(5, 45), [0, 0, 0, 255]);
		// the band: 0.55 black over red
		let band = at(3, 27);
		assert!(band[0] < 100 && band[0] > 80, "{band:?}");
		// the line between the halves
		assert_eq!(at(39, 45), [255, 255, 255, 255]);
		assert_eq!(at(40, 45), [255, 255, 255, 255]);
	}

	/// A held rig answers only for its character, and lets go.
	#[test]
	fn hold_and_let_go() {
		call("fix.hold", &cc_doc::json::parse(r#"{"active":"a","rig":[["mixamorigHips",[0,90,0],[0,0,0,1]]]}"#).unwrap()).unwrap();
		assert!(HELD.with(|h| h.borrow().as_ref().map(|(k, b)| (k.clone(), b.len())) == Some(("a".into(), 1))));
		assert!(call("fix.hold", &cc_doc::json::parse(r#"{"active":"a","rig":[["x",[0],[0]]]}"#).unwrap()).is_err());
		call("fix.hold", &cc_doc::json::parse(r#"{"active":"a","rig":null}"#).unwrap()).unwrap();
		assert!(HELD.with(|h| h.borrow().is_none()));
	}
}
