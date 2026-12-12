//! The finish: toon and plain looks over the frame.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish.js 268 (FINISH_LOOKS, createFinish: hidden lines, normal prepass, mark pass, the finish shader: lines from depth and normals, ink, saturation)`
//!
//! Measured by: traced captures: calls[0..3] read-backs in, the quad call's read-back out, by the picture measure;
//! and the finish quad's uniforms as the JS set them.
//!
//! FINISH_LOOKS are the owner's choice (rule 0: the toon look from the owner's references, the line width the owner
//! picked) and stay data here. The draw order of `render` (beauty, prepass, mark pass, quad) and which nodes each
//! pass leaves out are in `hidden_in_prepass` / `own_line` / `MARK_LAYER`; the passes themselves are drawn by the
//! renderer (picture-core) from these rules, and `finish_pass` is the last step on the GPU.
use crate::frame::ToneMapping;
use crate::measure::{picture, same_num, CaseResult};
use crate::Gpu;
use cc_doc::json::Value;

/// The line width, in pixels of a frame 1080 rows tall (the owner picked half of the first width, rule 0).
pub const LINE_WIDTH: f64 = 0.5;
/// A layer no camera of the Studio uses: for the mark pass, the set's own lines alone.
pub const MARK_LAYER: u32 = 31;
/// Size buckets of targets kept alive at once (the viewport pane, the preview card, the exports).
pub const CACHED_SIZES: usize = 4;

/// The surface layer a look asks for (stage-finish-surface.js reads it: picture-surface's `surface_look`).
#[derive(Debug, Clone, PartialEq)]
pub enum Surface {
	Bands { level: f64, fill: f64, pool: f64, pool_at: f64, pool_soft: f64, reach: f64 },
	Plain,
}

/// One finish look (FINISH_LOOKS.toon / .plain) as the frame pass reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishLook {
	pub tone: crate::frame::ToneMapping,
	pub exposure: f32,
	/// the line colour as the finish shader gets it: display (sRGB) values of `line_hex` (three's round trip)
	pub line_color: [f32; 3],
	pub line_amount: f32,
	pub line_width: f32,
	pub crease: f32,
	pub own: f32,
	pub occlusion: bool,
	pub saturation: f32,
	/// `look.line.color` as written ("#0a0a0c")
	pub line_hex: &'static str,
	pub surface: Surface,
}

/// FINISH_LOOKS as data (the JS numbers, f64).
struct LookData {
	name: &'static str,
	tone: ToneMapping,
	exposure: f64,
	surface: Surface,
	line_color: &'static str,
	line_amount: f64,
	line_width: f64,
	crease: f64,
	own: f64,
	occlusion: bool,
	saturation: f64,
}

fn finish_looks() -> [LookData; 2] {
	[
		// tone: three's curve for the draw; exposure: a multiplier on the stage's own; occlusion false: no soft contact
		// darkening (stage-occlusion.js)
		LookData {
			name: "toon",
			tone: ToneMapping::Neutral,
			exposure: 1.3,
			surface: Surface::Bands { level: 0.75, fill: 2.2, pool: 0.6, pool_at: 0.5, pool_soft: 0.35, reach: 8.0 },
			line_color: "#0a0a0c",
			line_amount: 1.0,
			line_width: LINE_WIDTH,
			crease: 1.0,
			own: 1.0,
			occlusion: false,
			saturation: 1.1,
		},
		// plain: the box previs look (a box project): stock light and shadows, one solid colour per surface, no lines
		LookData { name: "plain", tone: ToneMapping::AcesFilmic, exposure: 1.0, surface: Surface::Plain, line_color: "#000000", line_amount: 0.0, line_width: LINE_WIDTH, crease: 0.0, own: 1.0, occlusion: false, saturation: 1.0 },
	]
}

/// three's tone mapping constants (NoToneMapping 0 .. NeutralToneMapping 7).
pub fn tone_constant(t: ToneMapping) -> f64 {
	match t {
		ToneMapping::None => 0.0,
		ToneMapping::Linear => 1.0,
		ToneMapping::Reinhard => 2.0,
		ToneMapping::Cineon => 3.0,
		ToneMapping::AcesFilmic => 4.0,
		ToneMapping::AgX => 6.0,
		ToneMapping::Neutral => 7.0,
	}
}

/// three's `SRGBToLinear` (ColorManagement) and `LinearToSRGB`.
fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		cc_doc::math::pow(c * 0.9478672986 + 0.0521327014, 2.4)
	}
}
fn linear_to_srgb(c: f64) -> f64 {
	if c < 0.0031308 {
		c * 12.92
	} else {
		1.055 * cc_doc::math::pow(c, 0.41666) - 0.055
	}
}

/// `srgb(hex)` of createFinish: `display.set(hex)` (sRGB to the linear working space) then `convertLinearToSRGB()`.
pub fn display_color(hex: &str) -> [f64; 3] {
	let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
	[(v >> 16) & 255, (v >> 8) & 255, v & 255].map(|c| linear_to_srgb(srgb_to_linear(c as f64 / 255.0)))
}

pub fn finish_look(name: &str) -> Option<FinishLook> {
	let d = finish_looks().into_iter().find(|d| d.name == name)?;
	let c = display_color(d.line_color);
	Some(FinishLook {
		tone: d.tone,
		exposure: d.exposure as f32,
		line_color: c.map(|x| x as f32),
		line_amount: d.line_amount as f32,
		line_width: d.line_width as f32,
		crease: d.crease as f32,
		own: d.own as f32,
		occlusion: d.occlusion,
		saturation: d.saturation as f32,
		line_hex: d.line_color,
		surface: d.surface,
	})
}

/// The look as the page holds it (`scene.userData.finishLook`, a FINISH_LOOKS entry), as JSON with the JS numbers.
pub fn look_value(name: &str) -> Option<Value> {
	let d = finish_looks().into_iter().find(|d| d.name == name)?;
	let n = Value::Num;
	let surface = match d.surface {
		Surface::Bands { level, fill, pool, pool_at, pool_soft, reach } => Value::obj(vec![("bands", Value::obj(vec![("level", n(level)), ("fill", n(fill)), ("pool", n(pool)), ("poolAt", n(pool_at)), ("poolSoft", n(pool_soft)), ("reach", n(reach))]))]),
		Surface::Plain => Value::obj(vec![("plain", Value::Bool(true))]),
	};
	Some(Value::obj(vec![
		("tone", n(tone_constant(d.tone))),
		("exposure", n(d.exposure)),
		("surface", surface),
		("line", Value::obj(vec![("color", Value::str(d.line_color)), ("amount", n(d.line_amount)), ("width", n(d.line_width)), ("crease", n(d.crease)), ("own", n(d.own))])),
		("occlusion", Value::Bool(d.occlusion)),
		("saturation", n(d.saturation)),
	]))
}

/// Which nodes a node leaves out of the line prepass (`noLine`): picture cards, `noInk` and `beautyOnly` nodes, a
/// see-through pane (every material transmissive or `cozyGlass`), and the set's own lines (drawn in the mark pass).
pub fn hidden_in_prepass(is_mesh: bool, is_line: bool, cutout: bool, no_ink: bool, beauty_only: bool, materials_see_through: &[bool]) -> bool {
	let see_through = is_mesh && materials_see_through.iter().all(|s| *s);
	cutout || no_ink || beauty_only || see_through || own_line(is_line)
}

/// `ownLines`: line geometry is a line the object already has, drawn in the look's ink (out of the colour draw and
/// the prepass, into the mark pass). The colour draw hides only the visible ones on a layer the camera shows other
/// than the editor's: that layer test is the caller's.
pub fn own_line(is_line: bool) -> bool {
	is_line
}

/// The finish quad's uniforms for a frame of `width` x `height` (createFinish render), in the order of the shader's
/// uniform block below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uniforms {
	pub texel: [f64; 2],
	pub camera_near: f64,
	pub camera_far: f64,
	pub line_color: [f64; 3],
	pub line_amount: f64,
	pub line_width: f64,
	pub crease_amount: f64,
	pub saturation: f64,
	pub has_marks: f64,
	pub mark_reach: f64,
}

pub fn uniforms(name: &str, width: u32, height: u32, near: f64, far: f64, has_marks: bool) -> Option<Uniforms> {
	let d = finish_looks().into_iter().find(|d| d.name == name)?;
	Some(Uniforms {
		texel: [1.0 / width as f64, 1.0 / height as f64],
		camera_near: near,
		camera_far: far,
		line_color: display_color(d.line_color),
		line_amount: d.line_amount,
		// every frame scales the width by its own height
		line_width: d.line_width * (height as f64 / 1080.0),
		crease_amount: d.crease,
		saturation: d.saturation,
		has_marks: if has_marks { 1.0 } else { 0.0 },
		mark_reach: d.own,
	})
}

/// The finish shader (stage-finish.js FINISH, whose line kernel is the viewport's dualview.jsx EDGE_FRAGMENT), WGSL.
/// Rows are in the order of the read-backs (bottom up, GL's): `position.y` of a pixel is GL's `gl_FragCoord.y` and
/// texture row 0 is GL's row 0, so uv and offsets are the JS ones unchanged.
pub const WGSL: &str = r#"
struct Finish {
	texel: vec2<f32>, cameraNear: f32, cameraFar: f32,
	lineColor: vec3<f32>, lineAmount: f32,
	lineWidth: f32, creaseAmount: f32, saturation: f32, hasMarks: f32,
	markReach: f32, width: f32, height: f32, pad: f32,
};
@group(0) @binding(0) var tColor: texture_2d<f32>;
@group(0) @binding(1) var tNormal: texture_2d<f32>;
@group(0) @binding(2) var tDepth: texture_2d<f32>;
@group(0) @binding(3) var tMarks: texture_2d<f32>;
@group(0) @binding(4) var linearClamp: sampler;
@group(0) @binding(5) var<uniform> u: Finish;

// FullScreenQuad's triangle and its uv (three: positions (-1, 3), (-1, -1), (3, -1), uv (0, 2), (0, 0), (2, 0)),
// with y mirrored so the first row of the target is GL's bottom row: vUv is the interpolated uv, as the JS's is.
struct QuadOut { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> QuadOut {
	var p = array<vec2<f32>, 3>(vec2(-1.0, -3.0), vec2(-1.0, 1.0), vec2(3.0, 1.0));
	var t = array<vec2<f32>, 3>(vec2(0.0, 2.0), vec2(0.0, 0.0), vec2(2.0, 0.0));
	var out: QuadOut;
	out.position = vec4<f32>(p[i], 0.0, 1.0);
	out.uv = t[i];
	return out;
}

// a nearest lookup with clamp to edge (the prepass targets are NearestFilter, ClampToEdgeWrapping)
fn nearest(uv: vec2<f32>) -> vec2<i32> {
	let size = vec2<f32>(u.width, u.height);
	return clamp(vec2<i32>(floor(uv * size)), vec2<i32>(0), vec2<i32>(size) - 1);
}
fn linearDepth(value: f32) -> f32 {
	let z = value * 2.0 - 1.0;
	return (2.0 * u.cameraNear * u.cameraFar) / (u.cameraFar + u.cameraNear - z * (u.cameraFar - u.cameraNear));
}
fn depthTexel(uv: vec2<f32>) -> f32 { return linearDepth(textureLoad(tDepth, nearest(uv), 0).x); }
// an empty pixel of the prepass (alpha 0) faces the camera
fn normalTexel(uv: vec2<f32>) -> vec3<f32> {
	let n = textureLoad(tNormal, nearest(uv), 0);
	return mix(vec3<f32>(0.0, 0.0, 1.0), n.xyz * 2.0 - 1.0, step(0.5, n.a));
}
// The kernel's taps sit a fraction of a pixel out as often as not: they blend the four texels around them, by hand.
fn depthAt(uv: vec2<f32>) -> f32 {
	let p = uv / u.texel - 0.5; let f = fract(p); let o = (floor(p) + 0.5) * u.texel;
	return mix(mix(depthTexel(o), depthTexel(o + vec2<f32>(u.texel.x, 0.0)), f.x), mix(depthTexel(o + vec2<f32>(0.0, u.texel.y)), depthTexel(o + u.texel), f.x), f.y);
}
fn normalAt(uv: vec2<f32>) -> vec3<f32> {
	let p = uv / u.texel - 0.5; let f = fract(p); let o = (floor(p) + 0.5) * u.texel;
	return mix(mix(normalTexel(o), normalTexel(o + vec2<f32>(u.texel.x, 0.0)), f.x), mix(normalTexel(o + vec2<f32>(0.0, u.texel.y)), normalTexel(o + u.texel), f.x), f.y);
}
fn toLinear(c: vec3<f32>) -> vec3<f32> { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3<f32>(2.4)), step(vec3<f32>(0.04045), c)); }
fn marksAt(uv: vec2<f32>) -> f32 { return textureSampleLevel(tMarks, linearClamp, uv, 0.0).r; }
// An object's own lines (drawn one pixel wide into tMarks where they are seen) in the look's ink, spread over the
// kernel's own reach.
fn ink(vUv: vec2<f32>, x: vec2<f32>, y: vec2<f32>) -> f32 {
	if (u.hasMarks < 0.5) { return 0.0; }
	let a = x * u.markReach; let b = y * u.markReach;
	var m = max(marksAt(vUv), max(max(marksAt(vUv + a), marksAt(vUv - a)), max(marksAt(vUv + b), marksAt(vUv - b))));
	m = max(m, max(max(marksAt(vUv + a + b), marksAt(vUv - a - b)), max(marksAt(vUv + a - b), marksAt(vUv - a + b))));
	// a one-pixel line that falls between two pixels covers each by half: that is still the whole line
	return smoothstep(0.1, 0.5, m);
}

@fragment fn fs(q: QuadOut) -> @location(0) vec4<f32> {
	let vUv = q.uv;
	var color = textureSampleLevel(tColor, linearClamp, vUv, 0.0).rgb;
	let x = vec2<f32>(u.texel.x * u.lineWidth, 0.0); let y = vec2<f32>(0.0, u.texel.y * u.lineWidth);
	let centerZ = depthAt(vUv);
	let zL = depthAt(vUv - x); let zR = depthAt(vUv + x); let zB = depthAt(vUv - y); let zT = depthAt(vUv + y);
	let nL = normalAt(vUv - x); let nR = normalAt(vUv + x); let nB = normalAt(vUv - y); let nT = normalAt(vUv + y);
	let fade = mix(0.42, 1.0, clamp(3.0 / max(centerZ, 0.001), 0.0, 1.0));
	let owner = 1.0 - step(min(min(zL, zR), min(zB, zT)) + max(0.002, centerZ * 0.0015), centerZ);
	let dTL = log2(1.0 + depthAt(vUv - x + y)); let dTR = log2(1.0 + depthAt(vUv + x + y)); let dBL = log2(1.0 + depthAt(vUv - x - y)); let dBR = log2(1.0 + depthAt(vUv + x - y));
	let dL = log2(1.0 + zL); let dR = log2(1.0 + zR); let dB = log2(1.0 + zB); let dT = log2(1.0 + zT);
	let depthEdge = length(vec2<f32>(dTL + 2.0 * dL + dBL - dTR - 2.0 * dR - dBR, dTL + 2.0 * dT + dTR - dBL - 2.0 * dB - dBR));
	let nTL = normalAt(vUv - x + y); let nTR = normalAt(vUv + x + y); let nBL = normalAt(vUv - x - y); let nBR = normalAt(vUv + x - y);
	let normalX = nTL + 2.0 * nL + nBL - nTR - 2.0 * nR - nBR; let normalY = nTL + 2.0 * nT + nTR - nBL - 2.0 * nB - nBR;
	let normalEdge = sqrt(dot(normalX, normalX) + dot(normalY, normalY));
	let edge = max(max(smoothstep(0.055, 0.16, depthEdge) * owner, smoothstep(0.7, 1.7, normalEdge) * u.creaseAmount), ink(vUv, x, y));
	color = mix(color, u.lineColor, edge * u.lineAmount * fade);
	color = mix(vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722))), color, u.saturation);
	// the output target stores sRGB and encodes on write: hand it linear
	return vec4<f32>(toLinear(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
"#;

/// f32 to IEEE half bits, round to nearest even (the beauty target is half float).
fn f32_to_half(x: f32) -> u16 {
	let b = x.to_bits();
	let sign = ((b >> 16) & 0x8000) as u16;
	let exp = ((b >> 23) & 0xff) as i32;
	let man = b & 0x7f_ffff;
	if exp == 0xff {
		return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
	}
	let e = exp - 127 + 15;
	if e >= 0x1f {
		return sign | 0x7c00;
	}
	if e <= 0 {
		if e < -10 {
			return sign;
		}
		let m = man | 0x80_0000;
		let shift = (14 - e) as u32;
		let half = m >> shift;
		let rem = m & ((1 << shift) - 1);
		let mid = 1 << (shift - 1);
		let r = if rem > mid || (rem == mid && half & 1 == 1) { half + 1 } else { half };
		return sign | r as u16;
	}
	let half = ((e as u32) << 10) | (man >> 13);
	let rem = man & 0x1fff;
	let r = if rem > 0x1000 || (rem == 0x1000 && half & 1 == 1) { half + 1 } else { half };
	sign | r as u16
}

fn texture(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, width: u32, height: u32, bytes: &[u8], bpp: u32) -> wgpu::Texture {
	let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
	let tex = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
	gpu.queue.write_texture(tex.as_image_copy(), bytes, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bpp), rows_per_image: Some(height) }, size);
	tex
}

/// The frame pass on the GPU from CPU buffers (the module check feeds the JS's recorded read-backs): `color` (the
/// beauty, half float RGBA, widened), `normal` (the prepass, RGBA8), `depth` (the prepass depth, 0..1), `marks`
/// (RGBA8, or none: no own lines in the frame) of `width` x `height`, rows bottom up as read back; answers RGBA8
/// (sRGB-encoded, as the output target stores it), rows in the same order. The same quad as [`finish_textures`].
#[allow(clippy::too_many_arguments)]
pub fn finish_pass(gpu: &crate::Gpu, look: &FinishLook, width: u32, height: u32, near: f32, far: f32, color: &[f32], normal: &[u8], depth: &[f32], marks: Option<&[u8]>) -> Vec<u8> {
	let n = (width * height) as usize;
	assert!(color.len() == n * 4 && normal.len() == n * 4 && depth.len() >= n, "finish_pass: inputs of {width} x {height}");
	let halves: Vec<u8> = color.iter().flat_map(|c| f32_to_half(*c).to_le_bytes()).collect();
	let depth_bytes: Vec<u8> = depth[..n].iter().flat_map(|d| d.to_le_bytes()).collect();
	let t_color = texture(gpu, "finish color", wgpu::TextureFormat::Rgba16Float, width, height, &halves, 8);
	let t_normal = texture(gpu, "finish normal", wgpu::TextureFormat::Rgba8Unorm, width, height, normal, 4);
	let t_depth = texture(gpu, "finish depth", wgpu::TextureFormat::R32Float, width, height, &depth_bytes, 4);
	let t_marks = marks.map(|m| texture(gpu, "finish marks", wgpu::TextureFormat::Rgba8Unorm, width, height, m, 4));
	let out = output_texture(gpu, width, height);
	let view = |t: &wgpu::Texture| t.create_view(&Default::default());
	let marks_view = t_marks.as_ref().map(view);
	let inputs = FinishInputs { color: &view(&t_color), normal: &view(&t_normal), depth: &view(&t_depth), marks: marks_view.as_ref() };
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	finish_textures(gpu, &mut enc, look, width, height, near, far, &inputs, &output_view(&out));
	gpu.queue.submit([enc.finish()]);
	gpu.read_rgba(&out, width, height)
}

/// The GPU textures the finish quad reads (rows in GL's order, as every target of the device): the beauty (display
/// values, filterable: half float or RGBA8), the prepass normals (RGBA8, alpha 0 where nothing was drawn), the
/// prepass depth (R32Float, 0..1 as GL's window depth) and the marks (RGBA8, filterable; none: no own lines).
pub struct FinishInputs<'a> {
	pub color: &'a wgpu::TextureView,
	pub normal: &'a wgpu::TextureView,
	pub depth: &'a wgpu::TextureView,
	pub marks: Option<&'a wgpu::TextureView>,
}

/// The finish's output target: RGBA8 holding sRGB-encoded bytes (stage-finish.js's output is an sRGB target that
/// encodes on write), rows in GL's order. The quad draws through an sRGB view ([`output_view`]); the texture itself is
/// plain RGBA8, as the pass graph's `Frame::out` is, so a later pass and the read-back see the stored bytes.
pub fn output_texture(gpu: &Gpu, width: u32, height: u32) -> wgpu::Texture {
	crate::kept::target(&gpu.device, &wgpu::TextureDescriptor {
		label: Some("finish output"),
		size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: wgpu::TextureFormat::Rgba8Unorm,
		usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
		view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
	})
}

/// The sRGB view of an [`output_texture`] the quad draws into (the hardware encodes on write).
pub fn output_view(out: &wgpu::Texture) -> wgpu::TextureView {
	out.create_view(&wgpu::TextureViewDescriptor { format: Some(wgpu::TextureFormat::Rgba8UnormSrgb), ..Default::default() })
}

/// The frame pass on GPU textures, recorded into `enc` (createFinish render's last step: the quad with the finish
/// shader into the output target), no read-back: the pass graph's `toon` slot and [`finish_pass`] both call it. The
/// uniforms are the ones `render` sets (`uniforms` gives them in f64 for the check).
#[allow(clippy::too_many_arguments)]
pub fn finish_textures(gpu: &Gpu, enc: &mut wgpu::CommandEncoder, look: &FinishLook, width: u32, height: u32, near: f32, far: f32, inputs: &FinishInputs, out: &wgpu::TextureView) {
	let empty_marks;
	let marks = match inputs.marks {
		Some(m) => m,
		None => {
			empty_marks = texture(gpu, "finish no marks", wgpu::TextureFormat::Rgba8Unorm, 1, 1, &[0u8; 4], 4).create_view(&Default::default());
			&empty_marks
		}
	};
	let line_width = look.line_width * (height as f32 / 1080.0);
	let u: [f32; 16] = [
		1.0 / width as f32,
		1.0 / height as f32,
		near,
		far,
		look.line_color[0],
		look.line_color[1],
		look.line_color[2],
		look.line_amount,
		line_width,
		look.crease,
		look.saturation,
		if inputs.marks.is_some() { 1.0 } else { 0.0 },
		look.own,
		width as f32,
		height as f32,
		0.0,
	];
	let ubuf = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("finish uniforms"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
	gpu.queue.write_buffer(&ubuf, 0, &u.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
	let sampler = crate::kept::made(&gpu.device, "finish linear", 0, || gpu.device.create_sampler(&wgpu::SamplerDescriptor { label: Some("finish linear"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }));
	let pipe = pipeline(gpu);
	let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("finish"),
		layout: &pipe.get_bind_group_layout(0),
		entries: &[
			wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(inputs.color) },
			wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(inputs.normal) },
			wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(inputs.depth) },
			wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(marks) },
			wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&*sampler) },
			wgpu::BindGroupEntry { binding: 5, resource: ubuf.as_entire_binding() },
		],
	});
	let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
		label: Some("finish"),
		color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
		depth_stencil_attachment: None,
		timestamp_writes: None,
		occlusion_query_set: None,
		multiview_mask: None,
	});
	pass.set_pipeline(&pipe);
	pass.set_bind_group(0, &bind, &[]);
	pass.draw(0..3, 0..1);
}

/// The finish pipeline, made once per device (createFinish makes its material once per renderer).
fn pipeline(gpu: &Gpu) -> wgpu::RenderPipeline {
	thread_local! {
		static CACHE: std::cell::RefCell<Vec<(wgpu::Device, wgpu::RenderPipeline)>> = const { std::cell::RefCell::new(Vec::new()) };
	}
	if let Some(p) = CACHE.with(|c| c.borrow().iter().find(|(d, _)| *d == gpu.device).map(|(_, p)| p.clone())) {
		return p;
	}
	let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("finish"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
	let pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
		label: Some("finish"),
		layout: None,
		vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
		fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8UnormSrgb.into())] }),
		primitive: Default::default(),
		depth_stencil: None,
		multisample: Default::default(),
		multiview_mask: None,
		cache: None,
	});
	CACHE.with(|c| c.borrow_mut().push((gpu.device.clone(), pipe.clone())));
	pipe
}

/// The finish a draw list's look asks for: its `stage-finish.js` screen pass (`Look::passes`) read back to a
/// FINISH_LOOKS entry. Params: `look` (the entry's index: 0 toon, 1 plain) or, without it, `tone` (three's constant:
/// the entry with that tone; the picture group's trace lists carry only `tone` and `exposure`), `beauty` (false: the
/// scene pass drew the stage's own tone and exposure with the own lines in it, so the finish draws its beauty itself,
/// as `render` does; absent or true: the scene pass is the finish's beauty already, as a traced beauty draw is) and
/// `outlines` (false: the list's items carry no `Item::outline`, every surface is lined; absent or true: an item with
/// `outline` false is `noInk` and left out of the line prepass).
#[derive(Debug, Clone)]
pub struct PassLook {
	pub name: &'static str,
	pub look: FinishLook,
	pub beauty_drawn: bool,
	pub outlines: bool,
}

pub const PASS_PROGRAM: &str = "stage-finish.js";

pub fn pass_look(passes: &[crate::frame::Pass]) -> Option<PassLook> {
	use crate::frame::Param;
	let pass = passes.iter().find(|p| p.program == PASS_PROGRAM)?;
	let param = |k: &str| pass.params.iter().find(|(n, _)| n == k).map(|(_, v)| v);
	let looks = finish_looks();
	let entry = match (param("look"), param("tone")) {
		(Some(Param::Int(i)), _) => looks.get(*i as usize)?,
		(_, Some(Param::Int(t))) => looks.iter().find(|d| tone_constant(d.tone) == *t as f64)?,
		_ => return None,
	};
	let flag = |k: &str| !matches!(param(k), Some(Param::Bool(false)));
	Some(PassLook { name: entry.name, look: finish_look(entry.name)?, beauty_drawn: flag("beauty"), outlines: flag("outlines") })
}

/// The screen pass a viewport or picture list carries for the look `name` (stage-finish-view.jsx's choice, cc-view
/// scene/finish_look.rs): the entry, its tone and exposure, and that the graph draws the beauty and lines every
/// surface itself (see [`PassLook`]).
pub fn stage_pass(name: &str) -> Option<crate::frame::Pass> {
	use crate::frame::Param;
	let i = finish_looks().iter().position(|d| d.name == name)?;
	let d = &finish_looks()[i];
	Some(crate::frame::Pass {
		program: PASS_PROGRAM.into(),
		params: vec![
			("look".into(), Param::Int(i as i32)),
			("tone".into(), Param::Int(tone_constant(d.tone) as i32)),
			("exposure".into(), Param::Float(d.exposure as f32)),
			("beauty".into(), Param::Bool(false)),
			("outlines".into(), Param::Bool(true)),
		],
	})
}

// ---------- the check ----------

fn uniform_diffs(u: &Uniforms, m: &crate::trace::MaterialRec) -> Option<String> {
	let num = |k: &str| m.uniform(k).and_then(Value::as_f64);
	let vec = |k: &str| crate::trace::nums(m.uniform(k).and_then(|v| v.get("vec")));
	let pairs: Vec<(&str, Vec<f64>, Vec<f64>)> = vec![
		("texel", u.texel.to_vec(), vec("texel")),
		("cameraNear", vec![u.camera_near], num("cameraNear").into_iter().collect()),
		("cameraFar", vec![u.camera_far], num("cameraFar").into_iter().collect()),
		("lineColor", u.line_color.to_vec(), vec("lineColor")),
		("lineAmount", vec![u.line_amount], num("lineAmount").into_iter().collect()),
		("lineWidth", vec![u.line_width], num("lineWidth").into_iter().collect()),
		("creaseAmount", vec![u.crease_amount], num("creaseAmount").into_iter().collect()),
		("saturation", vec![u.saturation], num("saturation").into_iter().collect()),
		("hasMarks", vec![u.has_marks], num("hasMarks").into_iter().collect()),
		("markReach", vec![u.mark_reach], num("markReach").into_iter().collect()),
	];
	pairs.into_iter().find_map(|(k, a, b)| crate::measure::first_num_diff(&a, &b).map(|d| format!("uniform {k} {d}")))
}

/// One traced capture through the port: (our output, the JS output, the measure line), or why it could not run.
fn run_capture(gpu: &Gpu, cap: &crate::trace::Capture) -> Result<(Vec<u8>, Vec<u8>, u32, u32, Option<String>), String> {
	let finish = cap.finish.as_deref().ok_or("no finish")?;
	let look = finish_look(finish).ok_or("no such look")?;
	let quad = cap.calls.iter().find(|c| !c.is_scene).ok_or("no finish quad call")?;
	let theirs = quad.read.as_ref().ok_or("quad not read back")?;
	let beauty = cap.calls.first().and_then(|c| c.read.as_ref()).ok_or("no beauty read-back")?;
	let pre = cap.calls.get(1).ok_or("no prepass call")?;
	let normal = pre.read.as_ref().ok_or("no prepass read-back")?;
	let depth = pre.read_depth.as_ref().ok_or("no prepass depth")?;
	// the mark pass draws when the frame has own lines: its last call (the lines, LineBasicMaterial) holds the marks
	let marks = cap.calls.iter().filter(|c| c.is_scene && c.override_kind.as_deref() == Some("LineBasicMaterial")).last().and_then(|c| c.read.as_ref());
	let (w, h) = (theirs.width, theirs.height);
	let camera = &cap.dump.as_ref().ok_or("no dump")?.camera;
	let (near, far) = (camera.num("near").ok_or("no near")?, camera.num("far").ok_or("no far")?);
	let run = &cap.run;
	let color: Vec<f32> = beauty.pixels.bytes(run).map_err(|e| e.to_string())?.chunks_exact(2).map(|b| crate::trace::half_to_f64(u16::from_le_bytes([b[0], b[1]])) as f32).collect();
	let normal_px = normal.pixels.bytes(run).map_err(|e| e.to_string())?;
	let depth_px: Vec<f32> = depth.pixels.bytes(run).map_err(|e| e.to_string())?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
	// the depth read-back is RGBA (the depth in .x): one value per pixel
	let depth_px: Vec<f32> = if depth_px.len() == (w * h * 4) as usize { depth_px.chunks_exact(4).map(|p| p[0]).collect() } else { depth_px };
	let marks_px = match marks {
		Some(m) => Some(m.pixels.bytes(run).map_err(|e| e.to_string())?),
		None => None,
	};
	let ours = finish_pass(gpu, &look, w, h, near as f32, far as f32, &color, &normal_px, &depth_px, marks_px.as_deref());
	let theirs_px = theirs.pixels.bytes(run).map_err(|e| e.to_string())?;
	let u = uniforms(finish, w, h, near, far, marks.is_some()).ok_or("no uniforms")?;
	let udiff = quad.material.as_ref().and_then(|m| uniform_diffs(&u, m));
	Ok((ours, theirs_px, w, h, udiff))
}

/// Side by side (reference left, port right), rows top down, for the owner's sheet.
fn sheet(theirs: &[u8], ours: &[u8], w: u32, h: u32) -> Vec<u8> {
	let mut out = vec![0u8; (w * 2 * h * 4) as usize];
	let row = (w * 4) as usize;
	for y in 0..h as usize {
		let src = (h as usize - 1 - y) * row;
		let dst = y * row * 2;
		out[dst..dst + row].copy_from_slice(&theirs[src..src + row]);
		out[dst + row..dst + 2 * row].copy_from_slice(&ours[src..src + row]);
	}
	out
}

/// The module against the JS original's records (tests/traces.rs runs it): every traced toon or plain capture's
/// read-backs through `finish_pass` on this machine's GPU, against the finish quad's read-back by the picture pass
/// line; and the quad's uniforms as the port sets them. `CC_FINISH_SHEETS=<dir>` writes each frame beside its
/// reference there.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = Vec::new();
	let gpu = match Gpu::headless() {
		Ok(g) => g,
		Err(e) => return vec![CaseResult::differs("finish", e)],
	};
	let sheets = std::env::var_os("CC_FINISH_SHEETS").map(std::path::PathBuf::from);
	for (doc, name) in inputs.captures() {
		if !(name.starts_with("toon-") || name.starts_with("plain-")) {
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
		// traced: the beauty call was read back
		if cap.calls.first().and_then(|c| c.read.as_ref()).is_none() {
			continue;
		}
		let t = std::time::Instant::now();
		match run_capture(&gpu, &cap) {
			Err(e) => out.push(CaseResult::differs(case, e)),
			Ok((ours, theirs, w, h, udiff)) => {
				let ms = t.elapsed().as_millis();
				let m = picture(&ours, &theirs);
				if let Some(dir) = &sheets {
					let _ = std::fs::create_dir_all(dir);
					let png = crate::png::encode_rgba(w * 2, h, &sheet(&theirs, &ours, w, h));
					let _ = std::fs::write(dir.join(format!("{doc}-{name}.png")), png);
				}
				let line = m.map(|m| format!("le8 {:.5} mean {:.4} max {} ({ms} ms)", m.le8, m.mean, m.max)).unwrap_or_else(|| "size differs".into());
				eprintln!("finish {case}: {line}");
				match (m, udiff) {
					(Some(m), None) if m.pass() => out.push(CaseResult::same(case)),
					(_, Some(u)) => out.push(CaseResult::differs(case, format!("{u}; {line}"))),
					_ => out.push(CaseResult::differs(case, line)),
				}
			}
		}
	}
	let _ = same_num;
	out
}
