//! Contact occlusion of the stock draw.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-occlusion.js 210 (installOcclusion: the soft contact darkening, off under toon and plain)`
//!
//! Measured by: the off captures' pass calls (whether the pass runs after the beauty draw, its target sizes and every
//! uniform it sets), and that no toon or plain capture runs it. The pictures of the off look need the draw loop
//! (picture-core) for the depth prepass: they are measured through the join.
//!
//! GAIN ("tuned by eye on the clay figure") is a number chosen on one figure (rules 1, 2), ported as it is.
use cc_doc::json::Value;

pub const AO_RADIUS: f64 = 0.4;
pub const SAMPLES: u32 = 16;
/// A sample whose direction rises less than this cosine above the normal is the same surface, not an occluder.
pub const BIAS: f64 = 0.15;
/// Occlusion to darkening, tuned by eye on the clay figure.
pub const GAIN: f64 = 3.0;
/// Size buckets of targets kept alive at once.
pub const CACHED_SIZES: usize = 4;

/// The three passes (occlusion, depth-aware blur, multiply over the frame), WGSL. One vertex stage (`vs`, a full
/// screen triangle) and three fragment entries: `occlusionPass` into the raw target (RGBA8, nearest),
/// `blurPass` into the smooth target (RGBA8, linear), `compositePass` over the frame with blending
/// src Zero, dst SrcColor (colour) and src Zero, dst One (alpha). Rows bottom up as GL: `position.xy` is
/// `gl_FragCoord.xy` (the targets' first row is GL's bottom row); vUv is interpolated over the viewport, as the JS's. The depth texture is the prepass's (UnsignedInt depth, nearest, clamp to edge).
pub const WGSL: &str = r#"
struct Occlusion { projection: mat4x4<f32>, inverseProjection: mat4x4<f32>, size: vec2<f32>, fog: vec2<f32>, clip: vec2<f32>, strength: f32, pad: f32 };
@group(0) @binding(0) var tDepth: texture_depth_2d;
@group(0) @binding(1) var tOcclusion: texture_2d<f32>;
@group(0) @binding(2) var linearClamp: sampler;
@group(0) @binding(3) var<uniform> u: Occlusion;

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
fn depthAt(uv: vec2<f32>) -> f32 {
	let size = vec2<f32>(textureDimensions(tDepth));
	return textureLoad(tDepth, clamp(vec2<i32>(floor(uv * size)), vec2<i32>(0), vec2<i32>(size) - 1), 0);
}
fn viewAtDepth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
	let p = u.inverseProjection * vec4<f32>(vec3<f32>(uv, depth) * 2.0 - 1.0, 1.0);
	return p.xyz / p.w;
}
fn viewAt(uv: vec2<f32>) -> vec3<f32> { return viewAtDepth(uv, depthAt(uv)); }

@fragment fn occlusionPass(q: QuadOut) -> @location(0) vec4<f32> {
	let vUv = q.uv; let frag = q.position;
	let depth = depthAt(vUv);
	if (depth >= 1.0) { return vec4<f32>(1.0); }
	let p = viewAtDepth(vUv, depth);
	// the normal of the surface the depth buffer holds, each axis from the nearer neighbour
	let texel = 1.0 / u.size;
	let right = viewAt(vUv + vec2<f32>(texel.x, 0.0)) - p; let left = p - viewAt(vUv - vec2<f32>(texel.x, 0.0));
	let up = viewAt(vUv + vec2<f32>(0.0, texel.y)) - p; let down = p - viewAt(vUv - vec2<f32>(0.0, texel.y));
	let n = normalize(cross(select(left, right, abs(right.z) < abs(left.z)), select(down, up, abs(up.z) < abs(down.z))));
	let reach = min(0.40 * u.projection[1][1] * 0.5 * u.size.y / -p.z, u.size.y * 0.2);
	let fade = 1.0 - smoothstep(u.fog.x, u.fog.y, -p.z);
	if (reach < 1.0 || fade <= 0.0) { return vec4<f32>(1.0); }
	let spin = 6.2831853 * fract(52.9829189 * fract(dot(frag.xy, vec2<f32>(0.06711056, 0.00583715))));
	var occlusion = 0.0; var weights = 0.25;
	for (var i = 0; i < 16; i++) {
		let angle = f32(i) * 2.39996323 + spin;
		// snapped to a texel centre, so the depth read and the position rebuilt from it agree
		let uv = (floor((vUv + vec2<f32>(cos(angle), sin(angle)) * ((f32(i) + 0.5) / 16.0) * reach / u.size) * u.size) + 0.5) / u.size;
		let v = viewAt(uv) - p;
		let distance = length(v); let weight = pow(max(0.0, 1.0 - distance / 0.40), 2.0);
		occlusion += max(dot(v, n) / max(distance, 1e-4) - 0.15, 0.0) * weight;
		weights += weight;
	}
	let ao = clamp(1.0 - 3.00 * occlusion / (weights * 0.85), 0.0, 1.0);
	return vec4<f32>(vec3<f32>(mix(1.0, ao, fade)), 1.0);
}

// three's perspectiveDepthToViewZ (packing chunk)
fn viewZ(uv: vec2<f32>) -> f32 { let d = depthAt(uv); return (u.clip.x * u.clip.y) / ((u.clip.y - u.clip.x) * d - u.clip.y); }
@fragment fn blurPass(q: QuadOut) -> @location(0) vec4<f32> {
	let vUv = q.uv;
	let z = viewZ(vUv); var total = 0.0; var weights = 0.0;
	for (var x = -2; x <= 2; x++) { for (var y = -2; y <= 2; y++) {
		let uv = vUv + vec2<f32>(f32(x), f32(y)) / u.size;
		let weight = 1.0 - smoothstep(0.02, 0.06, abs(viewZ(uv) - z) / -z);
		total += textureLoad(tOcclusion, clamp(vec2<i32>(floor(uv * u.size)), vec2<i32>(0), vec2<i32>(u.size) - 1), 0).r * weight;
		weights += weight;
	} }
	return vec4<f32>(vec3<f32>(total / max(weights, 1e-4)), 1.0);
}

@fragment fn compositePass(q: QuadOut) -> @location(0) vec4<f32> {
	// drawn over the frame in the pane's own viewport, reading the half-size smooth target filtered
	let vUv = q.uv;
	return vec4<f32>(vec3<f32>(mix(1.0, textureSampleLevel(tOcclusion, linearClamp, vUv, 0.0).r, u.strength)), 1.0);
}
"#;

/// The pass's strength from the stage look's `ao` (`settings.strength`, used as `Math.min(1, strength)`); the pass is
/// installed while ao > 0.
pub fn occlusion_amount(ao: f64) -> f64 {
	crate::effects::js_min(1.0, ao)
}

/// What the prepass leaves out (`leftOut`): `beautyOnly`, picture cards, sprites, points, lines, and a mesh with any
/// material transparent or not writing depth.
pub fn left_out(beauty_only: bool, cutout: bool, is_sprite: bool, is_points: bool, is_line: bool, is_mesh: bool, materials_see_through: &[bool]) -> bool {
	beauty_only || cutout || is_sprite || is_points || is_line || (is_mesh && materials_see_through.iter().any(|s| *s))
}

/// One run of the pass after a draw: the half-size targets and every uniform it sets.
#[derive(Debug, Clone, PartialEq)]
pub struct OcclusionRun {
	pub width: u32,
	pub height: u32,
	pub projection: [f64; 16],
	pub inverse_projection: [f64; 16],
	pub fog: [f64; 2],
	pub clip: [f64; 2],
	pub strength: f64,
}

/// `scene.onAfterRender`: None when the pass does not run (a pass is running, an override material, no perspective
/// camera, or strength 0); else the run for a draw of `viewport` pixels (`getCurrentViewport`: half resolution past
/// 960 px wide).
#[allow(clippy::too_many_arguments)]
pub fn after_render(strength: f64, override_material: bool, perspective: bool, viewport: [f64; 2], projection: &[f64; 16], near: f64, far: f64, fog: Option<[f64; 2]>) -> Option<OcclusionRun> {
	if override_material || !perspective || !(strength > 0.0) {
		return None;
	}
	let half = if viewport[0] > 960.0 { 0.5 } else { 1.0 };
	let width = crate::effects::js_max(1.0, cc_doc::math::round(viewport[0] * half)) as u32;
	let height = crate::effects::js_max(1.0, cc_doc::math::round(viewport[1] * half)) as u32;
	Some(OcclusionRun { width, height, projection: *projection, inverse_projection: crate::effects::invert(projection), fog: fog.unwrap_or([1e5, 2e5]), clip: [near, far], strength: occlusion_amount(strength) })
}

/// The stage look's ao for a document's `stage.lighting`, from the recorded normalizeLighting of the same value
/// (module cases stage-lighting: picture-light ports normalizeLighting).
fn ao_of(cases: &[crate::cases::ModuleCase], lighting: Option<&Value>) -> Option<f64> {
	let want = lighting.cloned().unwrap_or_else(|| Value::obj(vec![("undefined", Value::Bool(true))]));
	cases.iter().filter(|c| c.fn_name == "normalizeLighting").find(|c| c.args.as_arr().and_then(|a| a.first()) == Some(&want)).and_then(|c| c.out.as_ref()?.get("ao")?.as_f64())
}

/// The module against the JS original's records (tests/traces.rs runs it). Per capture: an off capture whose dump
/// is its beauty draw runs the pass exactly when the port says (`after_render` of the document's ao, the dump's
/// camera and fog) with the same target sizes and uniforms (1e-5); a toon or plain capture never runs it (the look's
/// `occlusion: false` silences the hook). Off captures whose dump is a viewport pass drawn first are not cases.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::{first_num_diff, CaseResult};
	let mut out = Vec::new();
	let lighting = match inputs.module_cases("stage-lighting") {
		Ok(c) => c,
		Err(e) => return vec![CaseResult::differs("occlusion", e)],
	};
	let is_pass = |c: &crate::trace::Call| !c.is_scene && c.material.as_ref().is_some_and(|m| m.uniform("strength").is_some() || m.uniform("inverseProjection").is_some());
	for (doc, name) in inputs.captures() {
		if name.starts_with("pass-") {
			continue;
		}
		let case = format!("{doc}/{name}");
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		if !name.starts_with("off-") {
			if cap.calls.iter().any(is_pass) {
				out.push(CaseResult::differs(case, "the occlusion pass ran under a finish look"));
			} else {
				out.push(CaseResult::same(case));
			}
			continue;
		}
		let first = cap.calls.first();
		if first.is_none_or(|c| c.override_kind.is_some() || c.target.is_none()) {
			continue;
		}
		let Some(dump) = &cap.dump else { continue };
		let document = match cap.document(inputs.corpus()) {
			Ok(d) => d,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let Some(ao) = ao_of(&lighting, crate::trace::active_scene(&document).and_then(|s| s.path(&["stage", "lighting"]))) else {
			out.push(CaseResult::differs(case, "no recorded normalizeLighting for the document's lighting"));
			continue;
		};
		let target = first.unwrap().target.as_ref().unwrap();
		let viewport = [target.num("width").unwrap_or(0.0), target.num("height").unwrap_or(0.0)];
		let cam = &dump.camera;
		let projection = crate::trace::m4(cam.get("projectionMatrix"));
		// `fog?.near ?? 1e5`, `fog?.far ?? 2e5`
		let fog = dump.scene.get("fog").filter(|f| !f.is_null()).map(|f| [f.get("near").and_then(Value::as_f64).unwrap_or(1e5), f.get("far").and_then(Value::as_f64).unwrap_or(2e5)]);
		let perspective = cam.str("type") == Some("PerspectiveCamera");
		let ours = after_render(ao, false, perspective, viewport, &projection, cam.num("near").unwrap_or(f64::NAN), cam.num("far").unwrap_or(f64::NAN), fog);
		// the calls of the pass right after the beauty draw: prepass (scene, MeshBasicMaterial), occlusion, blur, composite
		let calls = &cap.calls[1..];
		let ran = calls.len() >= 4 && calls[0].is_scene && calls[0].override_kind.as_deref() == Some("MeshBasicMaterial") && is_pass(&calls[1]);
		let differs = match (&ours, ran) {
			(None, false) => None,
			(None, true) => Some("the JS ran the pass, the port does not".to_string()),
			(Some(_), false) => Some("the port runs the pass, the JS did not".to_string()),
			(Some(run), true) => {
				let size = |c: &crate::trace::Call| c.target.as_ref().map(|t| [t.num("width").unwrap_or(0.0), t.num("height").unwrap_or(0.0)]).unwrap_or_default();
				let u = |c: &crate::trace::Call, k: &str| -> Vec<f64> {
					let v = c.material.as_ref().and_then(|m| m.uniform(k));
					match v {
						Some(Value::Num(n)) => vec![*n],
						Some(v) => crate::trace::nums(v.get("mat").or_else(|| v.get("vec"))),
						None => vec![],
					}
				};
				let wh = [run.width as f64, run.height as f64];
				let checks: Vec<(&str, Vec<f64>, Vec<f64>)> = vec![
					("prepass size", wh.to_vec(), size(&calls[0]).to_vec()),
					("raw size", wh.to_vec(), size(&calls[1]).to_vec()),
					("smooth size", wh.to_vec(), size(&calls[2]).to_vec()),
					("output size", viewport.to_vec(), size(&calls[3]).to_vec()),
					("projection", run.projection.to_vec(), u(&calls[1], "projection")),
					("inverseProjection", run.inverse_projection.to_vec(), u(&calls[1], "inverseProjection")),
					("size", wh.to_vec(), u(&calls[1], "size")),
					("fog", run.fog.to_vec(), u(&calls[1], "fog")),
					("blur size", wh.to_vec(), u(&calls[2], "size")),
					("clip", run.clip.to_vec(), u(&calls[2], "clip")),
					("strength", vec![run.strength], u(&calls[3], "strength")),
				];
				checks.into_iter().find_map(|(k, a, b)| first_num_diff(&a, &b).map(|d| format!("{k} {d}")))
			}
		};
		out.push(match differs {
			None => CaseResult::same(case),
			Some(d) => CaseResult::differs(case, d),
		});
	}
	out
}
