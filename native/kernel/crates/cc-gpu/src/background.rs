//! Clearing to the background: colour, texture, an equirectangular sky.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLBackground.js 303` (setClear of a colour background with alpha 1 in
//!   the unlit uniform colour space; planeMesh of a 2D texture with its uv transform; boxMesh of a cube texture at the
//!   camera's position, back side, no depth test, unshifted into the opaque list after the sort; `toneMapped` only
//!   for a background whose colour space is not sRGB)
//! - `node_modules/three/src/renderers/webgl/WebGLEnvironments.js` and `WebGLCubeRenderTarget.js`
//!   (`fromEquirectangularTexture`: an equirectangular texture drawn into a cube target of the image's height, its
//!   type, colour space and filters, through `equirectUv`)
//! - `node_modules/three/src/renderers/shaders/ShaderLib/background.glsl.js, backgroundCube.glsl.js`
//!
//! Measured by: pictures (the normal passes' skies), and `check`: the cube a sky becomes against three's equirectUv
//! at the face centres.
use crate::device::{DrawOf, Program};
use crate::frame::*;

/// How the frame is cleared before the items: a colour (and alpha) or a drawn background.
#[derive(Debug, Clone)]
pub enum Clear {
	Color([f32; 4]),
	Drawn,
}

/// WebGLBackground.render: no background clears to the renderer's clear colour and alpha, a colour to itself with
/// alpha 1; a texture is drawn (the clear before it keeps the renderer's last clear colour).
pub fn clear_of(background: &Background, clear_color: [f32; 3], clear_alpha: f32) -> Clear {
	match background {
		Background::None => Clear::Color([clear_color[0], clear_color[1], clear_color[2], clear_alpha]),
		Background::Color(c) => Clear::Color([c[0], c[1], c[2], 1.0]),
		Background::Texture { .. } => Clear::Drawn,
	}
}

/// background.glsl.js: a full-frame quad at the far plane, the texture through its uv transform.
pub const PLANE: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut {
	var o: VsOut;
	// GL's row order (device.rs: the clip y mirrored)
	o.clip = vec4(v.position.x, -v.position.y, 1.0, 1.0);
	o.uv = uv_transform(v.uv, 1);
	o.view_position = vec3(0.0);
	o.view_normal = vec3(0.0, 0.0, 1.0);
	o.color = v.color;
	o.world_position = vec3(0.0);
	o.view_depth = 0.0;
	return o;
}
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p = material.p[0];
	var c = textureSample(t0, s0, v.uv);
	c = vec4(c.rgb * p.x, c.a);
	return finish_output(c, 0.0, p.y > 0.5, false, false);
}
"#;

/// backgroundCube.glsl.js: a unit box at the camera, its world direction into the cube, z at the far plane.
pub const CUBE: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut {
	var o = vertex_standard(v, false);
	o.world_position = normalize((object.model * vec4(v.position, 0.0)).xyz);
	o.clip = vec4(o.clip.xy, o.clip.w, o.clip.w);
	return o;
}
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let p = material.p[0];
	let rotation = mat3x3<f32>(material.p[1].xyz, material.p[2].xyz, material.p[3].xyz);
	var c = textureSample(tcube, scube, rotation * v.world_position);
	c = vec4(c.rgb * p.x, c.a);
	return finish_output(c, 0.0, p.y > 0.5, false, false);
}
"#;

fn background_base(side: Side) -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: false, side, blend: Blend::Normal, depth_test: false, depth_write: false, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false }
}

/// The boxMesh draw of cube `cube` (backgroundIntensity 1, rotation identity: frame.rs has neither; a render target
/// texture gets no x flip).
pub fn cube_draw(cube: usize, tone_mapped: bool) -> DrawOf {
	let mut p = [[0f32; 4]; 16];
	p[0] = [1.0, tone_mapped as u8 as f32, 0.0, 0.0];
	p[1] = [1.0, 0.0, 0.0, 0.0];
	p[2] = [0.0, 1.0, 0.0, 0.0];
	p[3] = [0.0, 0.0, 1.0, 0.0];
	// three draws the box's back side; from inside a box around the camera every face is seen once either way, so no
	// face is culled (the same pixels, whatever the box's winding)
	DrawOf::new(Program::BackgroundCube, background_base(Side::Double), p, [None; 6]).with_cube(cube)
}

/// The boxMesh draw of cube `cube` as WebGLBackground sets its uniforms from the list's extras (lane bind-stage):
/// `backgroundIntensity` (`Extras::background_intensity`, 1 when absent) and `backgroundRotation` (the Euler of
/// `Extras::background_rotation` negated; a cube made from an equirectangular map is a render target's texture, so no
/// further flip), `makeRotationFromEuler` (XYZ) as a 3 x 3. The device calls `cube_draw` today (device.rs is
/// bind-surface's): the join swaps that call for this one (port/bind-stage.md "Needs").
pub fn cube_draw_for(list: &DrawList, cube: usize, tone_mapped: bool) -> DrawOf {
	let mut p = [[0f32; 4]; 16];
	p[0] = [list.ext.background_intensity.unwrap_or(1.0), tone_mapped as u8 as f32, 0.0, 0.0];
	let e = list.ext.background_rotation.unwrap_or([0.0; 3]).map(|x| -(x as f64));
	let (a, b) = (e[0].cos(), e[0].sin());
	let (c, d) = (e[1].cos(), e[1].sin());
	let (ee, f) = (e[2].cos(), e[2].sin());
	// Matrix4.makeRotationFromEuler, order XYZ: columns
	let (ae, af, be, bf) = (a * ee, a * f, b * ee, b * f);
	let cols = [[c * ee, af + be * d, bf - ae * d], [-c * f, ae - bf * d, be + af * d], [d, -b * c, a * c]];
	for (i, col) in cols.iter().enumerate() {
		p[1 + i] = [col[0] as f32, col[1] as f32, col[2] as f32, 0.0];
	}
	DrawOf::new(Program::BackgroundCube, background_base(Side::Double), p, [None; 6]).with_cube(cube)
}

/// The planeMesh draw of a 2D texture background.
pub fn plane_draw(id: TextureId, tex: &Texture, tone_mapped: bool) -> DrawOf {
	let mut p = [[0f32; 4]; 16];
	p[0] = [1.0, tone_mapped as u8 as f32, 0.0, 0.0];
	let uv = crate::unlit::uv_transform(Some(tex));
	p[1] = uv[0];
	p[2] = uv[1];
	p[3] = uv[2];
	DrawOf::new(Program::BackgroundPlane, background_base(Side::Front), p, [Some(id), None, None, None, None, None])
}

/// BoxGeometry(1, 1, 1) without normals and uvs: 24 corners, faces wound outward (counter-clockwise from outside).
pub fn box_mesh() -> Mesh {
	let mut m = Mesh { topology: Some(Topology::Triangles), ..Default::default() };
	// (u axis, v axis, w axis, w sign) per face, as BoxGeometry's buildPlane: px, nx, py, ny, pz, nz
	let faces: [([usize; 3], f32, f32, f32); 6] = [([2, 1, 0], -1.0, -1.0, 1.0), ([2, 1, 0], 1.0, -1.0, -1.0), ([0, 2, 1], 1.0, 1.0, 1.0), ([0, 2, 1], 1.0, -1.0, -1.0), ([0, 1, 2], 1.0, -1.0, 1.0), ([0, 1, 2], -1.0, -1.0, -1.0)];
	for (axes, udir, vdir, w) in faces {
		let base = m.positions.len() as u32;
		for iy in 0..2 {
			for ix in 0..2 {
				let x = ix as f32 - 0.5;
				let y = iy as f32 - 0.5;
				let mut p = [0f32; 3];
				p[axes[0]] = x * udir;
				p[axes[1]] = y * vdir;
				p[axes[2]] = 0.5 * w;
				m.positions.push(p);
			}
		}
		// buildPlane: a = ix + 1 * iy, b = ix + 1 * (iy + 1), c = (ix + 1) + 1 * (iy + 1), d = (ix + 1) + 1 * iy; faces a b d, b c d
		let (a, b, c, d) = (base, base + 2, base + 3, base + 1);
		m.indices.extend([a, b, d, b, c, d]);
	}
	m
}

/// PlaneGeometry(2, 2) with its uvs.
pub fn plane_mesh() -> Mesh {
	Mesh { positions: vec![[-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, -1.0, 0.0], [1.0, -1.0, 0.0]], uvs: vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]], indices: vec![0, 2, 1, 2, 3, 1], topology: Some(Topology::Triangles), ..Default::default() }
}

/// three's `equirectUv`.
pub fn equirect_uv(d: [f64; 3]) -> [f64; 2] {
	let u = d[2].atan2(d[0]) * (0.5 / std::f64::consts::PI) + 0.5;
	let v = d[1].clamp(-1.0, 1.0).asin() * (1.0 / std::f64::consts::PI) + 0.5;
	[u, v]
}

fn decode(c: u8, srgb: bool) -> f64 {
	let x = c as f64 / 255.0;
	if srgb { crate::output::srgb_decode(x as f32) as f64 } else { x }
}

/// A texel lookup as WebGL's linear sampler does it (sRGB decoded before the filter), at three's uv (v = 0 at the
/// bottom row, which is frame's last row).
pub fn sample_linear(t: &Texture, uv: [f64; 2]) -> [f64; 4] {
	let (w, h) = (t.width as i64, t.height as i64);
	let wrap = |i: i64, n: i64, mode: Wrap| -> i64 {
		match mode {
			Wrap::Clamp => i.clamp(0, n - 1),
			Wrap::Repeat => i.rem_euclid(n),
			Wrap::Mirror => {
				let p = i.rem_euclid(2 * n);
				if p < n { p } else { 2 * n - 1 - p }
			}
		}
	};
	let texel = |x: i64, y: i64| -> [f64; 4] {
		let (x, y) = (wrap(x, w, t.wrap[0]), wrap(y, h, t.wrap[1]));
		// y counts from the bottom; frame rows from the top
		let row = (h - 1 - y) as usize;
		let i = (row * w as usize + x as usize) * 4;
		[decode(t.rgba[i], t.srgb), decode(t.rgba[i + 1], t.srgb), decode(t.rgba[i + 2], t.srgb), t.rgba[i + 3] as f64 / 255.0]
	};
	if t.filter == Filter::Nearest {
		return texel((uv[0] * w as f64).floor() as i64, (uv[1] * h as f64).floor() as i64);
	}
	let (fx, fy) = (uv[0] * w as f64 - 0.5, uv[1] * h as f64 - 0.5);
	let (x0, y0) = (fx.floor(), fy.floor());
	let (tx, ty) = (fx - x0, fy - y0);
	let (x0, y0) = (x0 as i64, y0 as i64);
	let (a, b, c, d) = (texel(x0, y0), texel(x0 + 1, y0), texel(x0, y0 + 1), texel(x0 + 1, y0 + 1));
	let mut o = [0.0; 4];
	for k in 0..4 {
		o[k] = (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty;
	}
	o
}

/// The direction through texel (`i`, `j`) of cube face `face` of `n` texels a side (the cube map addressing of
/// WebGL and WebGPU: row 0 is t = 0).
pub fn cube_direction(face: usize, i: u32, j: u32, n: u32) -> [f64; 3] {
	let sc = 2.0 * (i as f64 + 0.5) / n as f64 - 1.0;
	let tc = 2.0 * (j as f64 + 0.5) / n as f64 - 1.0;
	let d = match face {
		0 => [1.0, -tc, -sc],
		1 => [-1.0, -tc, sc],
		2 => [sc, 1.0, tc],
		3 => [sc, -1.0, -tc],
		4 => [sc, -tc, 1.0],
		_ => [-sc, -tc, -1.0],
	};
	let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
	[d[0] / l, d[1] / l, d[2] / l]
}

/// `WebGLCubeRenderTarget.fromEquirectangularTexture`: the six faces (sRGB bytes when the texture is sRGB, as the
/// target keeps its colour space), `image.height` texels a side, each texel the equirectangular texture at its
/// direction.
pub fn equirect_to_cube(t: &Texture) -> (u32, Vec<u8>) {
	let n = t.height.max(1);
	let mut out = Vec::with_capacity((n * n * 6 * 4) as usize);
	for face in 0..6 {
		for j in 0..n {
			for i in 0..n {
				let c = sample_linear(t, equirect_uv(cube_direction(face, i, j, n)));
				for k in 0..4 {
					let v = if k < 3 && t.srgb { crate::passes::linear_to_srgb_js(c[k]) } else { c[k] };
					out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
				}
			}
		}
	}
	(n, out)
}

/// The module check: the backgrounds of the dumps as the list carries them (a colour background clears to itself,
/// an equirectangular sky becomes a cube of its height), and the cube's face centres against equirectUv.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = vec![];
	for (face, want) in [(0usize, [0.5, 0.5]), (2, [0.5, 1.0]), (4, [0.75, 0.5])] {
		let n = 2;
		let mut d = [0.0; 3];
		for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
			let x = cube_direction(face, i, j, n);
			d = [d[0] + x[0], d[1] + x[1], d[2] + x[2]];
		}
		let uv = equirect_uv(d);
		let case = format!("cube face {face} centre");
		out.push(if (uv[0] - want[0]).abs() < 1e-9 && (uv[1] - want[1]).abs() < 1e-9 { CaseResult::same(case) } else { CaseResult::differs(case, format!("{uv:?} vs {want:?}")) });
	}
	for (doc, name) in inputs.captures().into_iter().step_by(5) {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Ok((list, extra)) = crate::from_trace::draw_list(&cap) else { continue };
		let bg = cap.dump.as_ref().and_then(|d| d.scene.get("background").cloned());
		let ok = match (&list.look.background, bg) {
			(Background::Color(c), Some(v)) => {
				let n = crate::trace::nums(v.get("color"));
				n.len() == 3 && (0..3).all(|k| (n[k] - c[k] as f64).abs() < 1e-6) && matches!(clear_of(&list.look.background, [0.0; 3], 1.0), Clear::Color(_))
			}
			(Background::Texture { texture, .. }, Some(v)) => v.get("texture").is_some() && list.textures.get(texture.0 as usize).is_some(),
			(Background::None, v) => v.is_none_or(|v| v.is_null()) || extra.notes.iter().any(|n| n.starts_with("cube texture background")),
			_ => false,
		};
		out.push(if ok { CaseResult::same(case) } else { CaseResult::differs(case, "background not carried") });
	}
	out
}
