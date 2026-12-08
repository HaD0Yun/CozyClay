//! Shaders of the unlit kinds: Basic, Normal, Line, fat lines, Points, Sprite, and the depth pass.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderLib/meshbasic.glsl.js, meshnormal.glsl.js, linedashed.glsl.js
//!   (line), points.glsl.js, sprite.glsl.js` and the chunks they include (map, color, alphatest, opaque, the tail)
//! - `node_modules/three/examples/jsm/lines/LineMaterial.js 742` (Line2: the page's fat lines, screen-space width)
//! - `src/render-passes.js` (DEPTH_VERTEX, DEPTH_FRAGMENT)
//!
//! Measured by: pictures: depth and normal passes (pass-*.png), and frames of the plain look.
//!
//! Each body below follows `device::PRELUDE` and `output::WGSL` and defines `vs_main` and `fs_main`. Material params
//! (`material.p[i]`) by program:
//! - BASIC (MeshBasicMaterial, LineBasicMaterial): p0 colour, opacity; p1 has map, vertex colours, alpha test, OPAQUE;
//!   p2 tone mapped, fog, premultiplied alpha; p3..p5 the map's uv transform.
//! - NORMAL (MeshNormalMaterial): p0 opacity, flat shading, double sided, OPAQUE.
//! - DEPTH_PASS: p0 uNear, uRange, uCurve, uCover.
//! - SPRITE: p0 colour, opacity; p1 has map, alpha test, OPAQUE, size attenuation; p2 tone mapped, fog,
//!   premultiplied, rotation; p3..p5 uv transform; p6 centre.
//! - FAT_LINE (LineMaterial): p0 colour, opacity; p1 linewidth, resolution x, y, vertex colours; p2 tone mapped, fog,
//!   premultiplied. Its mesh is expanded by [`fat_line_mesh`]: position = instanceStart, normal = instanceEnd,
//!   uv = the quad corner (LineSegmentsGeometry), colour = the segment end's colour.
//! - POINTS (PointsMaterial): as BASIC; drawn one pixel a point (WebGPU has no point size; see port/picture-core.md).
use crate::device::{DrawOf, Program};
use crate::frame::*;

/// render-passes.js: DEPTH_VERTEX and DEPTH_FRAGMENT (with `passes::DEPTH_RAMP_WGSL` before it).
pub const DEPTH_PASS: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, false); }
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p = material.p[0];
	return vec4(vec3(depth_ramp(v.view_depth, p.x, p.y, p.z)), p.w);
}
"#;

/// meshnormal.glsl.js (normal_fragment_begin: flat from derivatives; DOUBLE_SIDED by the face).
pub const NORMAL: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, false); }
@fragment fn fs_main(v: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
	let p = material.p[0];
	var n: vec3<f32>;
	if (p.y > 0.5) {
		// the target's rows are in GL's order (device.rs), so dpdy runs up the screen as GLSL's dFdy
		n = normalize(cross(dpdx(v.view_position), dpdy(v.view_position)));
	} else {
		n = normalize(v.view_normal);
		if (p.z > 0.5 && !front) { n = -n; }
	}
	var a = p.x;
	if (p.w > 0.5) { a = 1.0; }
	return vec4(normalize(n) * 0.5 + 0.5, a);
}
"#;

/// meshbasic.glsl.js and line (LineBasicMaterial): diffuse x map x vertex colour, alpha test, OPAQUE, the tail.
pub const BASIC: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, false); }
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p0 = material.p[0];
	let f = material.p[1];
	let t = material.p[2];
	var c = vec4(p0.rgb, p0.a);
	if (f.x > 0.5) { c = c * textureSample(t0, s0, uv_transform(v.uv, 3)); }
	if (f.y > 0.5) { c = vec4(c.rgb * v.color.rgb, c.a); }
	if (c.a < f.z) { discard; }
	if (f.w > 0.5) { c.a = 1.0; }
	return finish_output(c, v.view_depth, t.x > 0.5, t.y > 0.5, t.z > 0.5);
}
"#;

/// points.glsl.js (one pixel a point).
pub const POINTS: &str = BASIC;

/// sprite.glsl.js: a quad facing the camera at the sprite's position, its size the world matrix's scale.
pub const SPRITE: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut {
	var o: VsOut;
	let f = material.p[1];
	let t = material.p[2];
	let center = material.p[6].xy;
	var mv = object.model_view[3];
	var scale = vec2(length(object.model[0].xyz), length(object.model[1].xyz));
	let perspective = frame.projection[2][3] == -1.0;
	if (f.w < 0.5 && perspective) { scale = scale * -mv.z; }
	let aligned = (v.position.xy - (center - vec2(0.5))) * scale;
	let r = t.w;
	let rotated = vec2(cos(r) * aligned.x - sin(r) * aligned.y, sin(r) * aligned.x + cos(r) * aligned.y);
	mv = vec4(mv.xy + rotated, mv.z, mv.w);
	o.clip = gl_to_wgpu_z(frame.projection * mv);
	o.view_position = -mv.xyz;
	o.view_depth = -mv.z;
	o.uv = v.uv;
	o.color = v.color;
	o.view_normal = vec3(0.0, 0.0, 1.0);
	o.world_position = object.model[3].xyz;
	return o;
}
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p0 = material.p[0];
	let f = material.p[1];
	let t = material.p[2];
	var c = vec4(p0.rgb, p0.a);
	if (f.x > 0.5) { c = c * textureSample(t0, s0, uv_transform(v.uv, 3)); }
	if (c.a < f.y) { discard; }
	if (f.z > 0.5) { c.a = 1.0; }
	return finish_output(c, v.view_depth, t.x > 0.5, t.y > 0.5, t.z > 0.5);
}
"#;

/// LineMaterial.js (screen-space width; WORLD_UNITS and dashes are listed in port/picture-core.md).
pub const FAT_LINE: &str = r#"
fn trim_segment_alpha(start: vec4<f32>, end: vec4<f32>) -> f32 {
	let a = frame.projection[2][2];
	let b = frame.projection[3][2];
	var near_estimate = -0.5 * b / a;
	if (a > 0.0) { near_estimate = -b / (a + 1.0); }
	return (near_estimate - start.z) / (end.z - start.z);
}
@vertex fn vs_main(v: VertexIn) -> VsOut {
	var o: VsOut;
	let p1 = material.p[1];
	let resolution = p1.yz;
	let linewidth = p1.x;
	let position = v.uv;
	let aspect = resolution.x / resolution.y;
	var start = object.model_view * vec4(v.position, 1.0);
	var end = object.model_view * vec4(v.normal, 1.0);
	let perspective = frame.projection[2][3] == -1.0;
	if (perspective) {
		if (start.z < 0.0 && end.z >= 0.0) {
			let alpha = trim_segment_alpha(start, end);
			end = vec4(mix(start.xyz, end.xyz, alpha), end.w);
		} else if (end.z < 0.0 && start.z >= 0.0) {
			let alpha = trim_segment_alpha(end, start);
			start = vec4(mix(end.xyz, start.xyz, alpha), start.w);
		}
	}
	let clip_start = frame.projection * start;
	let clip_end = frame.projection * end;
	let ndc_start = clip_start.xyz / clip_start.w;
	let ndc_end = clip_end.xyz / clip_end.w;
	var dir = ndc_end.xy - ndc_start.xy;
	dir.x = dir.x * aspect;
	dir = normalize(dir);
	var offset = vec2(dir.y, -dir.x);
	dir.x = dir.x / aspect;
	offset.x = offset.x / aspect;
	if (position.x < 0.0) { offset = -offset; }
	if (position.y < 0.0) { offset = offset - dir; } else if (position.y > 1.0) { offset = offset + dir; }
	offset = offset * linewidth;
	offset = offset / resolution.y;
	var clip = clip_end;
	if (position.y < 0.5) { clip = clip_start; }
	offset = offset * clip.w;
	clip = vec4(clip.xy + offset, clip.z, clip.w);
	o.clip = gl_to_wgpu_z(clip);
	var mv = end;
	if (position.y < 0.5) { mv = start; }
	o.view_position = -mv.xyz;
	o.view_depth = -mv.z;
	// LineSegmentsGeometry's uv: x the same as the position, y 2, 1, -1, -2 for the position's 2, 1, 0, -1
	o.uv = vec2(position.x, select(position.y - 1.0, position.y, position.y > 0.5));
	o.color = v.color;
	o.view_normal = vec3(0.0, 0.0, 1.0);
	o.world_position = mv.xyz;
	return o;
}
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p0 = material.p[0];
	let p1 = material.p[1];
	let t = material.p[2];
	let alpha = p0.a;
	var c = vec4(p0.rgb, alpha);
	if (abs(v.uv.y) > 1.0) {
		let a = v.uv.x;
		var b = v.uv.y + 1.0;
		if (v.uv.y > 0.0) { b = v.uv.y - 1.0; }
		if (a * a + b * b > 1.0) { discard; }
	}
	if (p1.w > 0.5) { c = vec4(c.rgb * v.color.rgb, c.a); }
	return finish_output(vec4(c.rgb, alpha), v.view_depth, t.x > 0.5, t.y > 0.5, t.z > 0.5);
}
"#;

/// LineSegmentsGeometry's quad, one per segment: `[-1, 2], [1, 2], [-1, 1], [1, 1], [-1, -1], [1, -1], [-1, -2],
/// [1, -2]` (its uvs; the shader reads `position` with the same x and y as these in the cases it tests).
const QUAD_UV: [[f32; 2]; 8] = [[-1.0, 2.0], [1.0, 2.0], [-1.0, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, -2.0], [1.0, -2.0]];
const QUAD_POS: [[f32; 2]; 8] = [[-1.0, 2.0], [1.0, 2.0], [-1.0, 1.0], [1.0, 1.0], [-1.0, 0.0], [1.0, 0.0], [-1.0, -1.0], [1.0, -1.0]];
const QUAD_INDEX: [u32; 18] = [0, 2, 1, 2, 3, 1, 2, 4, 3, 4, 5, 3, 4, 6, 5, 6, 7, 5];

/// The fat line mesh (segment point pairs) as triangles the FAT_LINE program draws: per segment the eight quad
/// corners carrying the segment's ends. The shader's `position` is the quad's position, `vUv` its uv; both ride in
/// `uv` and `color.a` here (uv = position, the uv's y in the colour's alpha slot is not needed: the two differ only in
/// y, and the fragment's cap test reads the uv).
pub fn fat_line_mesh(m: &Mesh) -> Mesh {
	let n = m.positions.len() / 2;
	let mut out = Mesh { topology: Some(Topology::Triangles), ..Default::default() };
	for s in 0..n {
		let (a, b) = (m.positions[s * 2], m.positions[s * 2 + 1]);
		let (ca, cb) = (m.colors.get(s * 2).copied().unwrap_or([1.0; 3]), m.colors.get(s * 2 + 1).copied().unwrap_or([1.0; 3]));
		let base = out.positions.len() as u32;
		for k in 0..8 {
			out.positions.push(a);
			out.normals.push(b);
			// the vertex stage branches on position (y in 0..1 picks start or end, beyond adds the cap); the fragment
			// tests the uv: the uv's y keeps the sign and the beyond-1 test of position for every corner
			out.uvs.push([QUAD_POS[k][0], QUAD_POS[k][1]]);
			out.colors.push(if QUAD_POS[k][1] < 0.5 { ca } else { cb });
		}
		let _ = QUAD_UV;
		out.indices.extend(QUAD_INDEX.iter().map(|i| base + i));
	}
	out
}

/// WGSL of each unlit kind, by three's material type.
pub fn wgsl(kind: &str) -> Option<&'static str> {
	Some(match kind {
		"MeshBasicMaterial" | "LineBasicMaterial" => BASIC,
		"MeshNormalMaterial" => NORMAL,
		"LineMaterial" => FAT_LINE,
		"PointsMaterial" => POINTS,
		"SpriteMaterial" => SPRITE,
		"MeshDepthMaterial" | "render-passes.js depth" => DEPTH_PASS,
		_ => return None,
	})
}

/// three's `Matrix3.setUvTransform(offset, repeat, rotation, centre 0)` as three mat3 columns.
pub fn uv_transform(t: Option<&Texture>) -> [[f32; 4]; 3] {
	let Some(t) = t else { return [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]] };
	let (tx, ty, sx, sy, r) = (t.offset[0] as f64, t.offset[1] as f64, t.repeat[0] as f64, t.repeat[1] as f64, t.rotation as f64);
	let (cx, cy) = (0.0, 0.0);
	let (c, s) = (r.cos(), r.sin());
	// set( sx * c, sx * s, - sx * ( c * cx + s * cy ) + cx + tx, - sy * s, sy * c, - sy * ( - s * cx + c * cy ) + cy + ty, 0, 0, 1 )
	let m = [sx * c, sx * s, -sx * (c * cx + s * cy) + cx + tx, -sy * s, sy * c, -sy * (-s * cx + c * cy) + cy + ty];
	// row-major set() to columns
	[[m[0] as f32, m[3] as f32, 0.0, 0.0], [m[1] as f32, m[4] as f32, 0.0, 0.0], [m[2] as f32, m[5] as f32, 1.0, 0.0]]
}

fn opaque(base: &MaterialBase) -> f32 {
	(!base.transparent && base.blend == Blend::Normal) as u8 as f32
}

/// What a material draws with in the colour picture: its unlit program, or the lit program for Standard and
/// Physical (lit::WGSL). A program the device does not have is named in the error (the device counts it as skipped).
pub fn draw_of(m: &Material, list: &DrawList, lit_ready: bool) -> Result<DrawOf, String> {
	let mut p = [[0f32; 4]; 16];
	let tex = |id: &Option<TextureId>| id.and_then(|i| list.textures.get(i.0 as usize));
	match m {
		Material::Basic { base, color, map } | Material::Sprite { base, color, map, .. } => {
			let sprite = matches!(m, Material::Sprite { .. });
			p[0] = [color[0], color[1], color[2], base.opacity];
			if sprite {
				let att = matches!(m, Material::Sprite { size_attenuation: true, .. });
				p[1] = [map.is_some() as u8 as f32, base.alpha_test, opaque(base), att as u8 as f32];
				p[6] = [0.5, 0.5, 0.0, 0.0];
			} else {
				p[1] = [map.is_some() as u8 as f32, base.vertex_colors as u8 as f32, base.alpha_test, opaque(base)];
			}
			p[2] = [base.tone_mapped as u8 as f32, base.fog as u8 as f32, 0.0, 0.0];
			let uv = uv_transform(tex(map));
			p[3] = uv[0];
			p[4] = uv[1];
			p[5] = uv[2];
			Ok(DrawOf::new(if sprite { Program::Sprite } else { Program::Basic }, base.clone(), p, [*map, None, None, None, None, None]))
		}
		Material::Line { base, color, .. } => {
			p[0] = [color[0], color[1], color[2], base.opacity];
			p[1] = [0.0, base.vertex_colors as u8 as f32, base.alpha_test, opaque(base)];
			p[2] = [base.tone_mapped as u8 as f32, base.fog as u8 as f32, 0.0, 0.0];
			let uv = uv_transform(None);
			p[3] = uv[0];
			p[4] = uv[1];
			p[5] = uv[2];
			Ok(DrawOf::new(Program::Line, base.clone(), p, [None; 6]))
		}
		Material::Normal { base, flat_shading } => {
			p[0] = [base.opacity, *flat_shading as u8 as f32, (base.side == Side::Double) as u8 as f32, opaque(base)];
			Ok(DrawOf::new(Program::Normal, base.clone(), p, [None; 6]))
		}
		Material::Program { base, program, uniforms } => {
			let u = |k: &str| uniforms.iter().find(|(n, _)| n == k).map(|(_, v)| v);
			let f = |k: &str, d: f32| match u(k) {
				Some(Param::Float(x)) => *x,
				_ => d,
			};
			match program.as_str() {
				"LineMaterial" => {
					if matches!(u("worldUnits"), Some(Param::Bool(true))) {
						return Err("LineMaterial worldUnits".into());
					}
					if matches!(u("dashed"), Some(Param::Bool(true))) {
						return Err("LineMaterial dashed".into());
					}
					let c = match u("diffuse").or(u("color")) {
						Some(Param::Vec3(c)) => *c,
						_ => [1.0; 3],
					};
					let res = match u("resolution") {
						Some(Param::Vec2(r)) => *r,
						_ => [1.0, 1.0],
					};
					p[0] = [c[0], c[1], c[2], f("opacity", base.opacity)];
					p[1] = [f("linewidth", 1.0), res[0], res[1], base.vertex_colors as u8 as f32];
					p[2] = [base.tone_mapped as u8 as f32, base.fog as u8 as f32, 0.0, 0.0];
					Ok(DrawOf::new(Program::FatLine, base.clone(), p, [None; 6]))
				}
				"PointsMaterial" => {
					let c = match u("color") {
						Some(Param::Vec3(c)) => *c,
						_ => [1.0; 3],
					};
					p[0] = [c[0], c[1], c[2], base.opacity];
					p[1] = [0.0, base.vertex_colors as u8 as f32, base.alpha_test, opaque(base)];
					p[2] = [base.tone_mapped as u8 as f32, base.fog as u8 as f32, 0.0, 0.0];
					let uv = uv_transform(None);
					p[3] = uv[0];
					p[4] = uv[1];
					p[5] = uv[2];
					Ok(DrawOf::new(Program::Points, base.clone(), p, [None; 6]))
				}
				"render-passes.js depth" => {
					p[0] = [f("uNear", 0.1), f("uRange", 40.0), f("uCurve", 0.0), f("uCover", 1.0)];
					Ok(DrawOf::new(Program::DepthRamp, base.clone(), p, [None; 6]))
				}
				// a page program a lane registered in a slot of graph/programs.rs (PORT-BIND.md), else drawn around by name
				other => crate::graph::programs::draw_of(other, base, uniforms, list).unwrap_or_else(|| Err(other.to_string())),
			}
		}
		Material::Standard { .. } | Material::Physical { .. } => {
			if !lit_ready {
				return Err("lit (picture-surface's lit::WGSL, not landed)".into());
			}
			Ok(crate::device::lit_draw(m, list))
		}
		Material::Matcap { .. } => Err("MeshMatcapMaterial".into()),
	}
}

/// The module check: every unlit program compiles on this device (WGSL through naga to the backend), and the fat
/// line expansion keeps three's quad (18 indices, 8 corners a segment).
pub fn check(_inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = vec![];
	let m = Mesh { positions: vec![[0.0; 3], [1.0, 0.0, 0.0]], topology: Some(Topology::Lines), ..Default::default() };
	let f = fat_line_mesh(&m);
	out.push(if f.positions.len() == 8 && f.indices.len() == 18 { CaseResult::same("fat_line_mesh one segment") } else { CaseResult::differs("fat_line_mesh one segment", format!("{} corners, {} indices", f.positions.len(), f.indices.len())) });
	let Ok(gpu) = crate::Gpu::headless() else {
		out.push(CaseResult::differs("device", "no GPU"));
		return out;
	};
	for (name, body) in [("DEPTH_PASS", format!("{}{}", crate::passes::DEPTH_RAMP_WGSL, DEPTH_PASS)), ("NORMAL", NORMAL.into()), ("BASIC", BASIC.into()), ("SPRITE", SPRITE.into()), ("FAT_LINE", FAT_LINE.into()), ("PLANE", crate::background::PLANE.into()), ("CUBE", crate::background::CUBE.into())] {
		let src = format!("{}{}{}", crate::device::PRELUDE, crate::output::WGSL, body);
		let module = naga_check(&gpu, &src);
		out.push(match module {
			Ok(()) => CaseResult::same(format!("{name} compiles")),
			Err(e) => CaseResult::differs(format!("{name} compiles"), e),
		});
	}
	out
}

fn naga_check(gpu: &crate::Gpu, src: &str) -> Result<(), String> {
	let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
	let _m = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.into()) });
	match crate::block_on(scope.pop()) {
		Some(e) => Err(e.to_string().chars().take(400).collect()),
		None => Ok(()),
	}
}
