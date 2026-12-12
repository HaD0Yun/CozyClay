// Test oracle: the original sampler walks onto adjacent faces at draw time.
// Also used by the last-level constant table in the trace comparison.
// the direction of face texel (u, v), also past the face's edge (pmrem.rs face_direction, not normalized)
fn env_face_dir(face: i32, u: f32, v: f32) -> vec3<f32> {
	let sc = 2.0 * u - 1.0;
	let tc = 2.0 * v - 1.0;
	switch face {
		case 0: { return vec3(1.0, -tc, -sc); }
		case 1: { return vec3(-1.0, -tc, sc); }
		case 2: { return vec3(sc, 1.0, tc); }
		case 3: { return vec3(sc, -1.0, -tc); }
		case 4: { return vec3(sc, -tc, 1.0); }
		default: { return vec3(-sc, -tc, -1.0); }
	}
}
// seamless cube filtering (WebGL 2 always filters a cube across its faces): tap (x, y) of a face n texels wide is
// itself, or past an edge the texel of the face next to it (face, x, y, 1); past a corner there is none (w 0)
fn env_tap(face: i32, x: i32, y: i32, n: i32) -> vec4<i32> {
	let xin = x >= 0 && x < n;
	let yin = y >= 0 && y < n;
	if (xin && yin) { return vec4(face, x, y, 1); }
	if (!xin && !yin) { return vec4(face, 0, 0, 0); }
	let s = f32(n);
	let f = env_face_uv(env_face_dir(face, (f32(x) + 0.5) / s, (f32(y) + 0.5) / s));
	return vec4(i32(f.z), clamp(i32(floor(f.x * s)), 0, n - 1), clamp(i32(floor(f.y * s)), 0, n - 1), 1);
}
// the atlas texel of a tap at a level: level l below the levels before it (each 2 faces tall), faces in a 3 x 2 grid;
// rows as pmrem.rs CubeUv stores them
fn env_texel(level: f32, t: vec4<i32>) -> vec3<f32> {
	let size = env_size();
	let n = i32(size / exp2(level));
	// rows of the levels before this one: the sum of 2 * (size >> k) for k < level = 4 * size * (1 - 2^-level)
	let y0 = i32(4.0 * size * (1.0 - exp2(-level)));
	return textureLoad(env_map, vec2(t.x % 3 * n + t.y, y0 + t.x / 3 * n + t.z), 0).rgb;
}
fn ref_level(d: vec3<f32>, level: f32) -> vec3<f32> {
	let s = env_size() / exp2(level);
	let n = i32(s);
	let f = env_face_uv(d);
	let face = i32(f.z);
	let p = f.xy * s - 0.5;
	let i = vec2<i32>(floor(p));
	let t00 = env_tap(face, i.x, i.y, n);
	let t10 = env_tap(face, i.x + 1, i.y, n);
	let t01 = env_tap(face, i.x, i.y + 1, n);
	let t11 = env_tap(face, i.x + 1, i.y + 1, n);
	let on = vec4(f32(t00.w), f32(t10.w), f32(t01.w), f32(t11.w));
	return env_mix(env_texel(level, t00), env_texel(level, t10), env_texel(level, t01), env_texel(level, t11), on, p - floor(p));
}
fn ref_sample(d: vec3<f32>, lod: f32) -> vec3<f32> {
	let l = clamp(lod, 0.0, env_max_lod());
	let l0 = floor(l);
	let l1 = min(l0 + 1.0, env_max_lod());
	return mix(ref_level(d, l0), ref_level(d, l1), l - l0);
}
