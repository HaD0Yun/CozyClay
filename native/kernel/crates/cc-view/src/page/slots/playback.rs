//! Entry slot `view.tick` (page/entry.rs). Owner: lane bind-playback (PORT-BIND.md).
//!
//! Playback as the page plays it, one drawn frame of the page's clock per request:
//! - the clock: motion/playback-clock.js `createPlaybackClock(fps, speed, startMs)`, made when play starts (or the
//!   rate changes), answering only newly elapsed frames (timeline.jsx's interval calls it every `1000 / (fps *
//!   speed)` ms; a late tick advances by several frames and the latest one is drawn);
//! - the playhead: domains/playback.js `advancePlayback` (a camera-shot preview stops at its end, otherwise the
//!   playhead wraps: playback-frame-store.js `advancePlaybackFrame`) and, for a scrub, `createPlaybackFrameSetter`
//!   (rounded, clamped to the take);
//! - the frame drawn: the cast posed at the playhead (the session's draw: scene/character_playback.rs) and the shot
//!   rigs following it (stage-canvas-rigs.jsx MoveRig and FollowCamRig: `Studio::settle`, camera/shot_camera.rs).
//!
//! Params (besides `view`): `now_ms` (the page clock, `performance.now()`), `playing` (the play button: a change
//! starts or stops the clock), `frame` (a scrub, or the playhead an edit or a panel set), `fps` (the timeline's,
//! default 24), `speed` (default 1), `preview_end` (a camera-shot preview's last frame, `cameraPreviewEndRef`).
//! With `clockOnly`, apply the same tick and omit the unread state snapshot.
//! Answers `{ state, frame, steps, playing }`: the session's state after the frame is drawn, the playhead, the frames
//! this tick advanced and whether playback still runs (a preview that reached its end stops it).
use crate::page::session::Studio;
use crate::types::Input;
use cc_doc::json::Value;
use cc_doc::math;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// timeline-defaults.js `TIMELINE_FPS`, `DEFAULT_PLAYBACK_SPEED`.
pub const TIMELINE_FPS: f64 = 24.0;
pub const DEFAULT_PLAYBACK_SPEED: f64 = 1.0;

/// `createPlaybackClock(fps, speed, startMs)`: the closure's state.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackClock {
	pub rate: f64,
	pub start_ms: f64,
	pub emitted: f64,
	fps: f64,
	speed: f64,
}

impl PlaybackClock {
	pub fn new(fps: f64, speed: f64, start_ms: f64) -> PlaybackClock {
		PlaybackClock { rate: 1f64.max(fps * speed), start_ms, emitted: 0.0, fps, speed }
	}

	/// The clock called at `now_ms`: the frames due since the last call.
	pub fn elapsed(&mut self, now_ms: f64) -> f64 {
		if !now_ms.is_finite() {
			return 0.0;
		}
		let due = self.emitted.max(math::floor((0f64.max(now_ms - self.start_ms) * self.rate) / 1000.0 + 1e-8));
		let steps = due - self.emitted;
		self.emitted = due;
		steps
	}
}

/// The page's playback beside the session: the running clock and a camera-shot preview's end.
#[derive(Debug, Clone, Default)]
struct Player {
	clock: Option<PlaybackClock>,
	preview_end: Option<f64>,
}

thread_local! {
	static PLAYERS: RefCell<BTreeMap<String, Player>> = RefCell::new(BTreeMap::new());
}

/// `createPlaybackFrameSetter`: a frame the page sets (a scrub), rounded and clamped to the take.
pub fn set_frame(frame: f64, frame_count: u32) -> u32 {
	let last = frame_count.max(1) as f64 - 1.0;
	0f64.max(last.min(math::round(frame))) as u32
}

/// domains/playback.js `advancePlayback(shared, steps)`: the playhead after `steps` frames and whether playback
/// goes on. A preview end reached stops at it; otherwise the playhead wraps (`(current + count) % frameCount`).
pub fn advance(frame: u32, steps: f64, frame_count: u32, preview_end: &mut Option<f64>) -> (u32, bool) {
	let count = 1f64.max(math::floor(steps));
	if let Some(end) = *preview_end {
		if frame as f64 + count >= end {
			*preview_end = None;
			return (set_frame(end, frame_count), false);
		}
	}
	let n = frame_count.max(1) as f64;
	(((frame as f64 + count) % n) as u32, true)
}

fn num(params: &Value, key: &str) -> Option<f64> {
	params.get(key).and_then(Value::as_f64)
}

/// One drawn frame of the page's clock on the open session `s` (see the module's head).
pub fn tick(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	let now = num(params, "now_ms").unwrap_or(f64::NAN);
	let fps = num(params, "fps").unwrap_or(TIMELINE_FPS);
	let speed = num(params, "speed").unwrap_or(DEFAULT_PLAYBACK_SPEED);
	let frame_count = s.setup.frame_count;
	let mut player = PLAYERS.with(|p| p.borrow().get(&name).cloned()).unwrap_or_default();
	if let Some(end) = params.get("preview_end") {
		player.preview_end = end.as_f64();
	}
	// a scrub (or a frame the page set) comes first: the clock runs on from it
	if let Some(f) = num(params, "frame") {
		s.input(&Input::Frame(set_frame(f, frame_count)));
	}
	let mut steps = 0.0;
	if let Some(on) = params.get("playing").and_then(Value::as_bool) {
		if on != s.playing {
			s.playing = on;
			// timeline.jsx's effect: a new clock on play (and on a rate change); none while stopped
			player.clock = on.then(|| PlaybackClock::new(fps, speed, now));
		}
	}
	if s.playing {
		let clock = player.clock.get_or_insert_with(|| PlaybackClock::new(fps, speed, now));
		if clock.fps != fps || clock.speed != speed {
			*clock = PlaybackClock::new(fps, speed, now);
		}
		steps = clock.elapsed(now);
		if steps > 0.0 {
			let (next, go_on) = advance(s.frame, steps, frame_count, &mut player.preview_end);
			s.input(&Input::Frame(next));
			if !go_on {
				s.playing = false;
				player.clock = None;
			}
		}
	}
	// the drawn frame: the cast at the playhead, the shot rigs following it
	s.settle();
	PLAYERS.with(|p| p.borrow_mut().insert(name, player));
	let mut fields = Vec::with_capacity(4);
	if params.get("clockOnly").and_then(Value::as_bool) != Some(true) {
		fields.push(("state", crate::oracle::state_value(&s.state())));
	}
	fields.extend([
		("frame", Value::Num(s.frame as f64)),
		("steps", Value::Num(steps)),
		("playing", Value::Bool(s.playing)),
	]);
	Ok(Value::obj(fields))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn clock_answers_new_frames_only() {
		let mut c = PlaybackClock::new(24.0, 1.0, 1000.0);
		assert_eq!(c.elapsed(1000.0), 0.0);
		assert_eq!(c.elapsed(1041.0), 0.0);
		assert_eq!(c.elapsed(1041.7), 1.0);
		assert_eq!(c.elapsed(1200.0), 3.0);
		assert_eq!(c.elapsed(1100.0), 0.0);
		assert_eq!(c.elapsed(f64::NAN), 0.0);
	}

	#[test]
	fn playhead_wraps_or_stops_at_a_preview_end() {
		let mut none = None;
		assert_eq!(advance(239, 1.0, 240, &mut none), (0, true));
		assert_eq!(advance(10, 0.0, 240, &mut none), (11, true));
		let mut end = Some(50.0);
		assert_eq!(advance(48, 3.0, 240, &mut end), (50, false));
		assert_eq!(end, None);
		assert_eq!(set_frame(-3.0, 240), 0);
		assert_eq!(set_frame(500.0, 240), 239);
		assert_eq!(set_frame(12.5, 240), 13);
	}

	/// The lane's measure (tools/oracle/bind/playback-compare.mjs): every frame and look-through show of the bind
	/// corpus reached from its document's rest show (with the selection the show holds) through `view.tick` / `view.mode`, written as the oracle's
	/// `{ show, setup, state, draw }` for the compare. `CC_BIND_FURNITURE` the corpus, `CC_BIND_OUT` the answers.
	#[test]
	fn measure_shows() {
		let (Ok(corpus), Ok(out)) = (std::env::var("CC_BIND_FURNITURE"), std::env::var("CC_BIND_OUT")) else { return };
		use crate::page::surface::call;
		use std::path::Path;
		let (corpus, out) = (Path::new(&corpus), Path::new(&out));
		std::fs::create_dir_all(out).unwrap();
		let mut docs: Vec<String> = std::fs::read_dir(corpus).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| corpus.join(n).join("rest.json").exists()).collect();
		docs.sort();
		let t0 = std::time::Instant::now();
		let (mut shows, mut refused) = (0, 0);
		for doc in &docs {
			let dir = corpus.join(doc);
			let rest = crate::oracle::read_json(&dir.join("rest.json"));
			let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| (n.starts_with("frame_") || n == "look-through.json") && n.ends_with(".json")).collect();
			names.sort();
			std::fs::create_dir_all(out.join(doc)).unwrap();
			// the recording scrubbed to 25, 50 and 75 % in that order
			let mut frames: Vec<f64> = names.iter().filter(|n| n.starts_with("frame_")).filter_map(|n| n["frame_".len()..n.len() - 5].parse::<f64>().ok()).collect();
			frames.sort_by(f64::total_cmp);
			for name in names {
				let want = crate::oracle::read_json(&dir.join(&name));
				let view = Value::str(format!("measure-{doc}-{name}"));
				let v = |extra: Vec<(&str, Value)>| {
					let mut fields = vec![("view", view.clone())];
					fields.extend(extra);
					Value::obj(fields)
				};
				// the selection the page held when it reached this show (earlier shows of the recording left it: a
				// tree click, the measure tool's presses); playback does not change it
				let mut start = rest.get("state").cloned().unwrap_or(Value::Null);
				start.set("selection", want.path(&["state", "selection"]).cloned().unwrap_or(Value::Arr(vec![])));
				let answer = (|| -> Result<Value, String> {
					call("view.open", &v(vec![("setup", rest.get("setup").cloned().unwrap_or(Value::Null)), ("state", start)]))?;
					if name == "look-through.json" {
						call("view.mode", &v(vec![("mode", Value::str("look-through")), ("on", Value::Bool(true)), ("setup", want.get("setup").cloned().unwrap_or(Value::Null))]))?;
					} else {
						// the playhead as the recording moved it: the earlier frame shows of the document in turn, then this
						// one (a gap between shots keeps the shot camera the last frame left)
						let f = want.path(&["state", "frame"]).and_then(Value::as_f64).unwrap_or(0.0);
						for earlier in frames.iter().filter(|e| **e < f) {
							call("view.tick", &v(vec![("now_ms", Value::Num(0.0)), ("frame", Value::Num(*earlier))]))?;
						}
						call("view.tick", &v(vec![("now_ms", Value::Num(0.0)), ("frame", Value::Num(f))]))?;
					}
					let state = call("view.state", &v(vec![]))?.get("state").cloned().unwrap_or(Value::Null);
					let draw = call("view.draw", &v(vec![]))?;
					Ok(Value::obj(vec![("show", want.get("show").cloned().unwrap_or(Value::Null)), ("state", state), ("draw", draw)]))
				})();
				let _ = call("view.close", &v(vec![]));
				shows += 1;
				let row = match answer {
					Ok(a) => a,
					Err(e) => {
						refused += 1;
						Value::obj(vec![("show", want.get("show").cloned().unwrap_or(Value::Null)), ("refused", Value::str(e))])
					}
				};
				std::fs::write(out.join(doc).join(&name), row.to_json()).unwrap();
			}
		}
		println!("{{\"docs\":{},\"shows\":{shows},\"refused\":{refused},\"ms\":{}}}", docs.len(), t0.elapsed().as_millis());
	}

	/// The lane's measure of playing (tools/oracle/bind/playback-compare.mjs --playing): each recorded play run
	/// (playback-record.mjs) replayed through `view.tick` with the page clock's reads, writing per tick the playhead,
	/// the frames advanced and the shot camera. `CC_BIND_PLAYING` the runs, `CC_BIND_PLAYING_OUT` the answers.
	#[test]
	fn measure_playing() {
		let (Ok(runs), Ok(out)) = (std::env::var("CC_BIND_PLAYING"), std::env::var("CC_BIND_PLAYING_OUT")) else { return };
		use crate::page::surface::call;
		use std::path::Path;
		let (runs, out) = (Path::new(&runs), Path::new(&out));
		std::fs::create_dir_all(out).unwrap();
		let mut names: Vec<String> = std::fs::read_dir(runs).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json") && !n.starts_with("log-")).collect();
		names.sort();
		let t0 = std::time::Instant::now();
		let mut ticks = 0;
		for name in &names {
			let run = crate::oracle::read_json(&runs.join(name));
			let view = Value::str(format!("playing-{name}"));
			let v = |extra: Vec<(&str, Value)>| {
				let mut fields = vec![("view", view.clone())];
				fields.extend(extra);
				Value::obj(fields)
			};
			let fps = run.get("fps").cloned().unwrap_or(Value::Num(TIMELINE_FPS));
			let answer = (|| -> Result<Value, String> {
				call("view.open", &v(vec![("setup", run.get("setup").cloned().unwrap_or(Value::Null)), ("state", run.get("start").cloned().unwrap_or(Value::Null))]))?;
				call("view.tick", &v(vec![("now_ms", run.get("startMs").cloned().unwrap_or(Value::Null)), ("playing", Value::Bool(true)), ("fps", fps.clone())]))?;
				let mut rows = Vec::new();
				for t in run.get("ticks").and_then(Value::as_arr).unwrap_or(&[]) {
					let a = call("view.tick", &v(vec![("now_ms", t.get("now").cloned().unwrap_or(Value::Null)), ("fps", fps.clone())]))?;
					let shot = a.path(&["state", "cameras", "shot"]).cloned().unwrap_or(Value::Null);
					let pick = |k: &str| shot.get(k).cloned().unwrap_or(Value::Null);
					rows.push(Value::obj(vec![("frame", a.get("frame").cloned().unwrap_or(Value::Null)), ("steps", a.get("steps").cloned().unwrap_or(Value::Null)), ("shot", Value::obj(vec![("position", pick("position")), ("quaternion", pick("quaternion")), ("fov", pick("fov"))]))]));
					ticks += 1;
				}
				Ok(Value::obj(vec![("ticks", Value::Arr(rows))]))
			})();
			let _ = call("view.close", &v(vec![]));
			let row = answer.unwrap_or_else(|e| Value::obj(vec![("refused", Value::str(e))]));
			std::fs::write(out.join(name), row.to_json()).unwrap();
		}
		println!("{{\"runs\":{},\"ticks\":{ticks},\"ms\":{}}}", names.len(), t0.elapsed().as_millis());
	}
}
