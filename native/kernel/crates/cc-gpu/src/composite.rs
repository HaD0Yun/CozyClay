//! The finished picture in the viewport, and which look a project gets.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish-view.jsx 87 (FinishSetting: plain for a box project; createViewFinish: the composite with depth)`
//!
//! Measured by: the finishLook of every dump. The setting is remembered per browser (`cozyclay.toon-look.v1`, on by
//! default): the page's state, which the caller hands over as `toon_on`.
use cc_doc::json::Value;

/// The finish look a document is drawn in: `plain` for a box project, else the view setting (`toon` on, none off).
pub fn look_for(form: Option<&str>, toon_on: bool) -> Option<&'static str> {
	if form == Some("box") {
		Some("plain")
	} else if toon_on {
		Some("toon")
	} else {
		None
	}
}

/// createViewFinish's composite (stage-finish-view.jsx COMPOSITE): the finished picture onto the canvas with the
/// depth of its draw (`depthFunc` Always), so the editor furniture drawn after it is hidden where the set is in
/// front. The output target is sRGB RGBA8 read with the hardware's decode, and the canvas encodes again
/// (colorspace_fragment): the colour comes through as it is. WGSL; the viewport pass (view group) binds it.
pub const WGSL: &str = r#"
@group(0) @binding(0) var tColor: texture_2d<f32>;
@group(0) @binding(1) var tDepth: texture_depth_2d;
@group(0) @binding(2) var linearClamp: sampler;
struct CompositeOut { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };
// FullScreenQuad's triangle and its uv (three: positions (-1, 3), (-1, -1), (3, -1), uv (0, 2), (0, 0), (2, 0)),
// with y mirrored so the first row of the target is GL's bottom row: vUv is the interpolated uv over the viewport, as
// the JS's is.
struct QuadOut { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> QuadOut {
	var p = array<vec2<f32>, 3>(vec2(-1.0, -3.0), vec2(-1.0, 1.0), vec2(3.0, 1.0));
	var t = array<vec2<f32>, 3>(vec2(0.0, 2.0), vec2(0.0, 0.0), vec2(2.0, 0.0));
	var out: QuadOut;
	out.position = vec4<f32>(p[i], 0.0, 1.0);
	out.uv = t[i];
	return out;
}
@fragment fn fs(q: QuadOut) -> CompositeOut {
	let size = vec2<f32>(textureDimensions(tColor));
	let uv = q.uv;
	var out: CompositeOut;
	out.color = textureSampleLevel(tColor, linearClamp, uv, 0.0);
	out.depth = textureLoad(tDepth, clamp(vec2<i32>(floor(uv * size)), vec2<i32>(0), vec2<i32>(size) - 1), 0);
	return out;
}
"#;

/// The module against the JS original's records (tests/traces.rs runs it): the finish look of every dump
/// (`scene.finishLook`) against `look_for(document form, setting)` as data, exactly. The setting of a capture is what
/// the oracle switched to before it (`window.__cozyFinish`): off for an `off-*` capture, on for the rest.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = Vec::new();
	let mut forms: Vec<(String, Option<String>)> = Vec::new();
	for (doc, name) in inputs.captures() {
		let case = format!("{doc}/{name}");
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let Some(dump) = &cap.dump else {
			out.push(CaseResult::differs(case, "no dump"));
			continue;
		};
		if !forms.iter().any(|(d, _)| *d == doc) {
			let form = cap.document(inputs.corpus()).ok().and_then(|d| d.get("form").and_then(Value::as_str).map(String::from));
			forms.push((doc.clone(), form));
		}
		let form = forms.iter().find(|(d, _)| *d == doc).and_then(|(_, f)| f.clone());
		let on = cap.finish.as_deref() != Some("off");
		let ours = look_for(form.as_deref(), on).and_then(crate::finish::look_value).unwrap_or(Value::Null);
		let theirs = dump.scene.get("finishLook").cloned().unwrap_or(Value::Null);
		if ours == theirs {
			out.push(CaseResult::same(case));
		} else {
			out.push(CaseResult::differs(case, format!("{} vs {}", ours.to_json(), theirs.to_json())));
		}
	}
	out
}
