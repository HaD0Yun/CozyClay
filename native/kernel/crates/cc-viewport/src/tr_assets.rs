//! Lane tr-assets: the page's small readers that were JS beside the panels, answered by the viewport module.
//!
//! - `studio.sculptPartTree` {recipe} -> rows: Sculpt mode's part list (src/sculpt-pick.js, cc-view
//!   handles/sculpt_pick.rs).
//! - `studio.draftGhost` {draft, now} -> { shown, opacity, frame, color }: the agent's draft ghost (src/draft-ghost.js,
//!   cc-view page/draft_ghost.rs; a null draft is hidden); {} alone answers the constants.
//! - `studio.cubeCorners` {objects} -> [[x, y, z] x 8] | null and `studio.screenRect` {world, projection, pane,
//!   points} -> { left, top, width, height } | null: the tour's marks (src/tour-object-cue.jsx, src/tour-screen.js;
//!   cc-view page/tour_screen.rs).
//! - `trace_rgba(request)`: verify_result's trace plot (src/studio-motion-visual.js traceRgba; page/trace_plot.rs).
//! - `mux_mp4(meta, data, description)`: the export's MP4 file (src/mp4-muxer.js; cc-gpu mp4.rs).
use cc_doc::json::{self, Value};
use cc_view::page::draft_ghost::{draft_ghost_state, DRAFT_GHOST_COLOR, DRAFT_GHOST_FADE_MS, DRAFT_GHOST_OPACITY, DRAFT_GHOST_STALE_MS};
use cc_view::page::tour_screen::{cube_corners, screen_rect, Pane};
use cc_view::page::trace_plot::{trace_rgba, Series, TRACE_HEIGHT, TRACE_WIDTH};

pub const METHODS: [&str; 4] = ["studio.sculptPartTree", "studio.draftGhost", "studio.cubeCorners", "studio.screenRect"];

fn num(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64)
}

fn m4(v: Option<&Value>) -> Result<[f64; 16], String> {
	let a = v.and_then(Value::as_arr).filter(|a| a.len() == 16).ok_or("a camera matrix is 16 numbers")?;
	let mut m = [0.0; 16];
	for (i, x) in a.iter().enumerate() {
		m[i] = x.as_f64().unwrap_or(f64::NAN);
	}
	Ok(m)
}

fn point(v: &Value) -> [f64; 3] {
	match v {
		Value::Arr(a) => [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN)),
		_ => ["x", "y", "z"].map(|k| num(v.get(k)).unwrap_or(f64::NAN)),
	}
}

fn v3(p: [f64; 3]) -> Value {
	Value::Arr(p.iter().map(|x| Value::Num(*x)).collect())
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"studio.sculptPartTree" => {
			let recipe = params.get("recipe").cloned().unwrap_or(Value::Null);
			Ok(Value::Arr(cc_view::handles::sculpt_pick::sculpt_part_tree(&recipe)))
		}
		"studio.draftGhost" => {
			let mut fields = vec![
				("color", Value::str(DRAFT_GHOST_COLOR)),
				("opacityShown", Value::Num(DRAFT_GHOST_OPACITY)),
				("fadeMs", Value::Num(DRAFT_GHOST_FADE_MS)),
				("staleMs", Value::Num(DRAFT_GHOST_STALE_MS)),
			];
			if let Some(draft) = params.get("draft") {
				let now = num(params.get("now")).ok_or("studio.draftGhost needs now (ms)")?;
				let state = draft_ghost_state(draft, now);
				fields.push(("shown", Value::Bool(state.shown)));
				fields.push(("opacity", Value::Num(state.opacity)));
				fields.push(("frame", Value::Num(state.frame)));
			}
			Ok(Value::obj(fields))
		}
		"studio.cubeCorners" => {
			let objects = params.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
			Ok(cube_corners(objects).map_or(Value::Null, |c| Value::Arr(c.into_iter().map(v3).collect())))
		}
		"studio.screenRect" => {
			let world = m4(params.get("world"))?;
			let projection = m4(params.get("projection"))?;
			let p = params.get("pane").ok_or("studio.screenRect needs the pane's rectangle")?;
			let pane = Pane { left: num(p.get("left")).unwrap_or(0.0), top: num(p.get("top")).unwrap_or(0.0), width: num(p.get("width")).unwrap_or(0.0), height: num(p.get("height")).unwrap_or(0.0) };
			let points: Vec<[f64; 3]> = params.get("points").and_then(Value::as_arr).unwrap_or(&[]).iter().map(point).collect();
			Ok(screen_rect(&world, &projection, pane, &points).map_or(Value::Null, |r| {
				Value::obj(vec![("left", Value::Num(r[0])), ("top", Value::Num(r[1])), ("width", Value::Num(r[2])), ("height", Value::Num(r[3]))])
			}))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

/// The trace plot of a request `{ series: [{ color, min, max, values }], range: [lo, hi], width?, height?, marks? }`
/// (JSON text): its RGBA rows, bottom first.
pub fn trace(request: &str) -> Result<Vec<u8>, String> {
	let r = json::parse(request).map_err(|e| format!("the trace request is not JSON: {e:?}"))?;
	let series: Vec<Series> = r
		.get("series")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|s| Series {
			color: s.get("color").and_then(Value::as_str).unwrap_or("").to_string(),
			min: num(s.get("min")).unwrap_or(f64::NAN),
			max: num(s.get("max")).unwrap_or(f64::NAN),
			values: s.get("values").and_then(Value::as_arr).unwrap_or(&[]).iter().map(Value::as_f64).collect(),
		})
		.collect();
	let range = r.get("range").and_then(Value::as_arr).unwrap_or(&[]);
	let lo = range.first().and_then(Value::as_f64).unwrap_or(f64::NAN);
	let hi = range.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let width = num(r.get("width")).map_or(TRACE_WIDTH, |w| w as usize);
	let height = num(r.get("height")).map_or(TRACE_HEIGHT, |h| h as usize);
	let marks: Vec<f64> = r.get("marks").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|m| m.as_f64().unwrap_or(f64::NAN)).collect();
	Ok(trace_rgba(&series, lo, hi, width, height, &marks))
}

/// The MP4 file of encoded chunks: `meta` `{ codec, width, height, chunks: [{ size, type, timestamp, duration }] }`
/// (JSON text), `data` every chunk's bytes one after another, `description` the AVC decoder configuration.
pub fn mux(meta: &str, data: &[u8], description: &[u8]) -> Result<Vec<u8>, String> {
	let m = json::parse(meta).map_err(|e| format!("the muxer's request is not JSON: {e:?}"))?;
	let codec = m.get("codec").and_then(Value::as_str).unwrap_or("").to_string();
	let width = num(m.get("width")).unwrap_or(0.0) as u32;
	let height = num(m.get("height")).unwrap_or(0.0) as u32;
	let mut at = 0usize;
	let mut chunks = Vec::new();
	for c in m.get("chunks").and_then(Value::as_arr).unwrap_or(&[]) {
		let size = num(c.get("size")).unwrap_or(0.0) as usize;
		let bytes = data.get(at..at + size).ok_or("the chunks' sizes run past their bytes")?;
		at += size;
		chunks.push(cc_gpu::mp4::Chunk {
			data: bytes.to_vec(),
			key: c.get("type").and_then(Value::as_str) == Some("key"),
			timestamp_us: num(c.get("timestamp")).unwrap_or(0.0),
			duration_us: num(c.get("duration")).unwrap_or(0.0),
		});
	}
	cc_gpu::mp4::mux_mp4(&chunks, &codec, (!description.is_empty()).then_some(description), width, height)
}

#[cfg(target_arch = "wasm32")]
mod web {
	use wasm_bindgen::prelude::*;

	/// `trace` for the page (src/kernel/studio-kernel.js).
	#[wasm_bindgen]
	pub fn trace_rgba(request: &str) -> Result<Vec<u8>, JsValue> {
		super::trace(request).map_err(|e| JsValue::from_str(&e))
	}

	/// `mux` for the page's export (src/offscreen-export.js).
	#[wasm_bindgen]
	pub fn mux_mp4(meta: &str, data: &[u8], description: &[u8]) -> Result<Vec<u8>, JsValue> {
		super::mux(meta, data, description).map_err(|e| JsValue::from_str(&e))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn part_tree_and_draft_through_the_door() {
		let tree = call("studio.sculptPartTree", &json::parse(r#"{"recipe":{"parts":[{"id":"a","shape":"box"},{"id":"b","shape":"ball","parent":"a","mirror":true,"op":"cut"}]}}"#).unwrap()).unwrap();
		assert_eq!(tree.to_json(), r#"[{"id":"a","shape":"box","depth":0,"parent":null,"mirror":false,"cutter":false},{"id":"b","shape":"ball","depth":1,"parent":"a","mirror":true,"cutter":true}]"#);
		let ghost = call("studio.draftGhost", &json::parse(r#"{"draft":{"at":0,"take":{"schema":"cozyclay.take.v3","frameCount":10,"fps":10}},"now":500}"#).unwrap()).unwrap();
		assert_eq!(ghost.get("shown"), Some(&Value::Bool(true)));
		assert_eq!(ghost.get("frame").and_then(Value::as_f64), Some(5.0));
		assert_eq!(ghost.get("color").and_then(Value::as_str), Some("#2fc79a"));
		let none = call("studio.draftGhost", &Value::obj(Vec::<(&str, Value)>::new())).unwrap();
		assert!(none.get("shown").is_none());
	}

	#[test]
	fn mux_splits_the_bytes() {
		let meta = r#"{"codec":"avc1.640032","width":4,"height":4,"chunks":[{"size":2,"type":"key","timestamp":0,"duration":41667},{"size":3,"type":"delta","timestamp":41667,"duration":41667}]}"#;
		let out = mux(meta, &[1, 2, 3, 4, 5], &[1, 2]).unwrap();
		assert_eq!(&out[out.len() - 5..], &[1, 2, 3, 4, 5]);
		assert!(mux(meta, &[1, 2], &[1, 2]).is_err());
	}

	#[test]
	fn trace_request() {
		let bytes = trace(r#"{"series":[],"range":[0,48]}"#).unwrap();
		assert_eq!(bytes.len(), 960 * 360 * 4);
	}
}
