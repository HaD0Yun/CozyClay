//! The lit materials: MeshStandardMaterial and MeshPhysicalMaterial.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderLib/meshphysical.glsl.js`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_physical_pars_fragment.glsl.js 757`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/bsdfs.glsl.js 33`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_pars_begin.glsl.js 236`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_fragment_begin.glsl.js 281 (and _maps, _end)`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/normal_fragment_begin.glsl.js (flat shading), emissive, alphatest, map, color`
//! - `node_modules/three/src/renderers/webgl/WebGLLights.js 654 (light uniforms: the light lane owns the light values, this module their shading)`
//! - `node_modules/three/src/renderers/shaders/DFGLUTData.js` (the DFG table, 16 x 16 half floats, filtered by hand)
//! - `src/stage-finish-surface.js` (the patched pieces, in surface_look.rs, called where the chunks have them)
//!
//! Measured by: pictures: the beauty read-back of traced captures (calls[0].read) and the frames.
//!
//! What the program reads (device.rs head, `lit_draw`): p0 colour + opacity, p1 emissive + intensity, p2 roughness,
//! metalness, env map intensity, alpha test, p3 map / normal map / roughness map flags and tone mapped, p4 clearcoat,
//! clearcoat roughness, transmission, thickness, p5 ior, sheen, flat shading, side, p6 sheen colour (w: sheen
//! roughness, see port/picture-surface.md), p7..p9 the map's uv transform, p10 fog, vertex colours, p11..p13 the
//! surface look (surface_look.rs `SurfaceSet::params`). Group 3: the lights in view space (`LIGHTS_PRELUDE`), the
//! environment (env_light.rs). Shadows: `cozy_light_shadow` of picture-light's shadow::WGSL; until it defines it, a
//! stand-in that shadows nothing is put in front of the program ([`WGSL`] holds it then).

/// The lit fragment program, after the device's prelude, the light group, shadow::WGSL, env_light::WGSL,
/// transmission::WGSL and surface_look::WGSL (WGSL needs no declaration order).
macro_rules! lit_body {
	() => {
		r#"
const DFG_LUT = array<vec2<f32>, 256>(
	vec2<f32>(0.1470947265625, 0.85205078125), vec2<f32>(0.16552734375, 0.78759765625), vec2<f32>(0.244384765625, 0.638671875), vec2<f32>(0.370849609375, 0.51953125), vec2<f32>(0.496826171875, 0.41552734375), vec2<f32>(0.60205078125, 0.326416015625), vec2<f32>(0.68408203125, 0.25390625), vec2<f32>(0.74609375, 0.197509765625), vec2<f32>(0.79052734375, 0.154296875), vec2<f32>(0.822265625, 0.12164306640625), vec2<f32>(0.84326171875, 0.09698486328125), vec2<f32>(0.8564453125, 0.07843017578125), vec2<f32>(0.86328125, 0.06439208984375), vec2<f32>(0.86572265625, 0.0537109375), vec2<f32>(0.8642578125, 0.045440673828125), vec2<f32>(0.85986328125, 0.039031982421875),
	vec2<f32>(0.388671875, 0.611328125), vec2<f32>(0.39306640625, 0.6005859375), vec2<f32>(0.412353515625, 0.5458984375), vec2<f32>(0.45654296875, 0.4482421875), vec2<f32>(0.52783203125, 0.3525390625), vec2<f32>(0.607421875, 0.27392578125), vec2<f32>(0.6787109375, 0.21142578125), vec2<f32>(0.7333984375, 0.16259765625), vec2<f32>(0.77099609375, 0.1253662109375), vec2<f32>(0.79345703125, 0.0972900390625), vec2<f32>(0.80322265625, 0.07623291015625), vec2<f32>(0.8037109375, 0.06036376953125), vec2<f32>(0.79638671875, 0.048431396484375), vec2<f32>(0.78564453125, 0.03936767578125), vec2<f32>(0.77197265625, 0.03240966796875), vec2<f32>(0.7548828125, 0.0269775390625),
	vec2<f32>(0.572265625, 0.427490234375), vec2<f32>(0.57373046875, 0.424072265625), vec2<f32>(0.57958984375, 0.403564453125), vec2<f32>(0.591796875, 0.3544921875), vec2<f32>(0.6162109375, 0.2880859375), vec2<f32>(0.6552734375, 0.224853515625), vec2<f32>(0.69873046875, 0.172607421875), vec2<f32>(0.7353515625, 0.1318359375), vec2<f32>(0.75927734375, 0.10089111328125), vec2<f32>(0.77001953125, 0.07745361328125), vec2<f32>(0.77197265625, 0.0599365234375), vec2<f32>(0.76611328125, 0.046844482421875), vec2<f32>(0.751953125, 0.0369873046875), vec2<f32>(0.732421875, 0.029541015625), vec2<f32>(0.70947265625, 0.023834228515625), vec2<f32>(0.68359375, 0.019439697265625),
	vec2<f32>(0.708984375, 0.291015625), vec2<f32>(0.708984375, 0.289794921875), vec2<f32>(0.7099609375, 0.28125), vec2<f32>(0.7099609375, 0.258544921875), vec2<f32>(0.71142578125, 0.220458984375), vec2<f32>(0.7197265625, 0.1768798828125), vec2<f32>(0.734375, 0.1370849609375), vec2<f32>(0.748046875, 0.10479736328125), vec2<f32>(0.755859375, 0.07989501953125), vec2<f32>(0.759765625, 0.061004638671875), vec2<f32>(0.75341796875, 0.046844482421875), vec2<f32>(0.73876953125, 0.036224365234375), vec2<f32>(0.7177734375, 0.02825927734375), vec2<f32>(0.69189453125, 0.0222625732421875), vec2<f32>(0.6611328125, 0.0177001953125), vec2<f32>(0.62841796875, 0.01419830322265625),
	vec2<f32>(0.80810546875, 0.1917724609375), vec2<f32>(0.8076171875, 0.1912841796875), vec2<f32>(0.80615234375, 0.18798828125), vec2<f32>(0.8017578125, 0.1781005859375), vec2<f32>(0.79296875, 0.15869140625), vec2<f32>(0.78369140625, 0.1322021484375), vec2<f32>(0.775390625, 0.1048583984375), vec2<f32>(0.7685546875, 0.08111572265625), vec2<f32>(0.7646484375, 0.061981201171875), vec2<f32>(0.75537109375, 0.047271728515625), vec2<f32>(0.740234375, 0.036163330078125), vec2<f32>(0.71875, 0.0277557373046875), vec2<f32>(0.69091796875, 0.021484375), vec2<f32>(0.658203125, 0.0167388916015625), vec2<f32>(0.6220703125, 0.01316070556640625), vec2<f32>(0.583984375, 0.01041412353515625),
	vec2<f32>(0.87841796875, 0.1217041015625), vec2<f32>(0.8779296875, 0.1217041015625), vec2<f32>(0.875, 0.12060546875), vec2<f32>(0.869140625, 0.116943359375), vec2<f32>(0.85693359375, 0.1080322265625), vec2<f32>(0.837890625, 0.09375), vec2<f32>(0.81494140625, 0.076904296875), vec2<f32>(0.7958984375, 0.060699462890625), vec2<f32>(0.7763671875, 0.046875), vec2<f32>(0.75634765625, 0.035919189453125), vec2<f32>(0.732421875, 0.0274505615234375), vec2<f32>(0.703125, 0.021026611328125), vec2<f32>(0.6689453125, 0.01617431640625), vec2<f32>(0.63037109375, 0.01251220703125), vec2<f32>(0.58935546875, 0.00974273681640625), vec2<f32>(0.54638671875, 0.007633209228515625),
	vec2<f32>(0.92626953125, 0.07379150390625), vec2<f32>(0.92578125, 0.07391357421875), vec2<f32>(0.9228515625, 0.07391357421875), vec2<f32>(0.9169921875, 0.0731201171875), vec2<f32>(0.90380859375, 0.06982421875), vec2<f32>(0.88134765625, 0.0631103515625), vec2<f32>(0.85107421875, 0.053802490234375), vec2<f32>(0.8212890625, 0.043701171875), vec2<f32>(0.791015625, 0.034393310546875), vec2<f32>(0.76123046875, 0.026611328125), vec2<f32>(0.72802734375, 0.02044677734375), vec2<f32>(0.69189453125, 0.015655517578125), vec2<f32>(0.65087890625, 0.0120086669921875), vec2<f32>(0.607421875, 0.00925445556640625), vec2<f32>(0.56103515625, 0.0071563720703125), vec2<f32>(0.51416015625, 0.005565643310546875),
	vec2<f32>(0.95751953125, 0.042327880859375), vec2<f32>(0.95703125, 0.042449951171875), vec2<f32>(0.95458984375, 0.042816162109375), vec2<f32>(0.94921875, 0.043182373046875), vec2<f32>(0.93701171875, 0.04266357421875), vec2<f32>(0.9130859375, 0.040252685546875), vec2<f32>(0.8818359375, 0.035797119140625), vec2<f32>(0.8447265625, 0.0301361083984375), vec2<f32>(0.80615234375, 0.0243377685546875), vec2<f32>(0.76708984375, 0.0191497802734375), vec2<f32>(0.7265625, 0.01485443115234375), vec2<f32>(0.6826171875, 0.01142120361328125), vec2<f32>(0.63623046875, 0.0087738037109375), vec2<f32>(0.5869140625, 0.006740570068359375), vec2<f32>(0.53662109375, 0.005199432373046875), vec2<f32>(0.486083984375, 0.00402069091796875),
	vec2<f32>(0.9775390625, 0.0226287841796875), vec2<f32>(0.97705078125, 0.0227508544921875), vec2<f32>(0.97509765625, 0.023193359375), vec2<f32>(0.9697265625, 0.0239105224609375), vec2<f32>(0.95947265625, 0.0244903564453125), vec2<f32>(0.93603515625, 0.0241241455078125), vec2<f32>(0.9052734375, 0.02252197265625), vec2<f32>(0.865234375, 0.0197601318359375), vec2<f32>(0.82177734375, 0.016510009765625), vec2<f32>(0.7744140625, 0.0132904052734375), vec2<f32>(0.7265625, 0.01045989990234375), vec2<f32>(0.67626953125, 0.0081329345703125), vec2<f32>(0.6240234375, 0.00627899169921875), vec2<f32>(0.56982421875, 0.004825592041015625), vec2<f32>(0.51513671875, 0.0037136077880859375), vec2<f32>(0.46142578125, 0.0028629302978515625),
	vec2<f32>(0.98876953125, 0.01107025146484375), vec2<f32>(0.98876953125, 0.01116180419921875), vec2<f32>(0.98681640625, 0.01151275634765625), vec2<f32>(0.98291015625, 0.01221466064453125), vec2<f32>(0.97314453125, 0.01299285888671875), vec2<f32>(0.953125, 0.013519287109375), vec2<f32>(0.9228515625, 0.01328277587890625), vec2<f32>(0.88232421875, 0.01226043701171875), vec2<f32>(0.8349609375, 0.01065826416015625), vec2<f32>(0.783203125, 0.00885009765625), vec2<f32>(0.728515625, 0.007114410400390625), vec2<f32>(0.671875, 0.00560760498046875), vec2<f32>(0.61376953125, 0.004360198974609375), vec2<f32>(0.5546875, 0.0033721923828125), vec2<f32>(0.496337890625, 0.0025997161865234375), vec2<f32>(0.439453125, 0.0020046234130859375),
	vec2<f32>(0.9951171875, 0.00479888916015625), vec2<f32>(0.9951171875, 0.004863739013671875), vec2<f32>(0.99365234375, 0.005096435546875), vec2<f32>(0.990234375, 0.005603790283203125), vec2<f32>(0.9814453125, 0.0063323974609375), vec2<f32>(0.96435546875, 0.006977081298828125), vec2<f32>(0.93603515625, 0.007297515869140625), vec2<f32>(0.896484375, 0.0071258544921875), vec2<f32>(0.8466796875, 0.00649261474609375), vec2<f32>(0.79150390625, 0.005596160888671875), vec2<f32>(0.7314453125, 0.004627227783203125), vec2<f32>(0.6689453125, 0.0037174224853515625), vec2<f32>(0.60546875, 0.0029296875), vec2<f32>(0.54150390625, 0.00228118896484375), vec2<f32>(0.479248046875, 0.001766204833984375), vec2<f32>(0.419677734375, 0.00136566162109375),
	vec2<f32>(0.998046875, 0.0017604827880859375), vec2<f32>(0.998046875, 0.0017938613891601562), vec2<f32>(0.99658203125, 0.0019292831420898438), vec2<f32>(0.994140625, 0.002239227294921875), vec2<f32>(0.986328125, 0.0027294158935546875), vec2<f32>(0.9716796875, 0.0032501220703125), vec2<f32>(0.94580078125, 0.00366973876953125), vec2<f32>(0.90771484375, 0.003818511962890625), vec2<f32>(0.8583984375, 0.003681182861328125), vec2<f32>(0.79931640625, 0.0033206939697265625), vec2<f32>(0.7353515625, 0.0028438568115234375), vec2<f32>(0.66748046875, 0.0023441314697265625), vec2<f32>(0.5986328125, 0.0018796920776367188), vec2<f32>(0.5302734375, 0.0014829635620117188), vec2<f32>(0.464111328125, 0.0011587142944335938), vec2<f32>(0.402099609375, 0.0008993148803710938),
	vec2<f32>(0.99951171875, 0.0005011558532714844), vec2<f32>(0.99951171875, 0.0005154609680175781), vec2<f32>(0.998046875, 0.000583648681640625), vec2<f32>(0.99658203125, 0.0007505416870117188), vec2<f32>(0.9892578125, 0.00101470947265625), vec2<f32>(0.97607421875, 0.001346588134765625), vec2<f32>(0.95263671875, 0.0016527175903320312), vec2<f32>(0.916015625, 0.0018558502197265625), vec2<f32>(0.8671875, 0.0019054412841796875), vec2<f32>(0.8076171875, 0.0018167495727539062), vec2<f32>(0.7392578125, 0.001621246337890625), vec2<f32>(0.6669921875, 0.0013799667358398438), vec2<f32>(0.59326171875, 0.0011358261108398438), vec2<f32>(0.52001953125, 0.0009121894836425781), vec2<f32>(0.450439453125, 0.0007219314575195312), vec2<f32>(0.385986328125, 0.0005650520324707031),
	vec2<f32>(1.0, 9.316205978393555e-05), vec2<f32>(1.0, 9.78708267211914e-05), vec2<f32>(0.9990234375, 0.00012540817260742188), vec2<f32>(0.9970703125, 0.00019216537475585938), vec2<f32>(0.99072265625, 0.0003104209899902344), vec2<f32>(0.97900390625, 0.0004699230194091797), vec2<f32>(0.95751953125, 0.0006470680236816406), vec2<f32>(0.92333984375, 0.0007915496826171875), vec2<f32>(0.87548828125, 0.0008769035339355469), vec2<f32>(0.81494140625, 0.0008869171142578125), vec2<f32>(0.744140625, 0.0008325576782226562), vec2<f32>(0.66748046875, 0.0007386207580566406), vec2<f32>(0.58837890625, 0.0006265640258789062), vec2<f32>(0.51123046875, 0.0005168914794921875), vec2<f32>(0.438232421875, 0.0004165172576904297), vec2<f32>(0.37109375, 0.0003311634063720703),
	vec2<f32>(1.0, 7.271766662597656e-06), vec2<f32>(1.0, 8.165836334228516e-06), vec2<f32>(0.9990234375, 1.6987323760986328e-05), vec2<f32>(0.99755859375, 3.790855407714844e-05), vec2<f32>(0.9921875, 7.593631744384766e-05), vec2<f32>(0.9814453125, 0.00013744831085205078), vec2<f32>(0.96142578125, 0.00020754337310791016), vec2<f32>(0.92919921875, 0.00028014183044433594), vec2<f32>(0.8828125, 0.0003345012664794922), vec2<f32>(0.82177734375, 0.00036263465881347656), vec2<f32>(0.7490234375, 0.00036215782165527344), vec2<f32>(0.66845703125, 0.0003380775451660156), vec2<f32>(0.58544921875, 0.00029969215393066406), vec2<f32>(0.50390625, 0.00025582313537597656), vec2<f32>(0.427001953125, 0.0002117156982421875), vec2<f32>(0.357666015625, 0.00017201900482177734),
	vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 5.960464477539063e-08), vec2<f32>(0.99951171875, 1.2516975402832031e-06), vec2<f32>(0.99755859375, 5.304813385009766e-06), vec2<f32>(0.9931640625, 1.5079975128173828e-05), vec2<f32>(0.98291015625, 2.855062484741211e-05), vec2<f32>(0.96435546875, 4.744529724121094e-05), vec2<f32>(0.93408203125, 6.842613220214844e-05), vec2<f32>(0.88916015625, 8.893013000488281e-05), vec2<f32>(0.828125, 0.0001042485237121582), vec2<f32>(0.75390625, 0.00011217594146728516), vec2<f32>(0.67041015625, 0.00011241436004638672), vec2<f32>(0.5830078125, 0.00010627508163452148), vec2<f32>(0.4970703125, 9.584426879882812e-05), vec2<f32>(0.4169921875, 8.33272933959961e-05), vec2<f32>(0.34521484375, 7.051229476928711e-05),
);
const PI: f32 = 3.141592653589793;
const RECIPROCAL_PI: f32 = 0.3183098861837907;
const EPSILON: f32 = 1e-6;

fn pow2(x: f32) -> f32 { return x * x; }
fn pow4(x: f32) -> f32 { let x2 = x * x; return x2 * x2; }
fn max3(v: vec3<f32>) -> f32 { return max(max(v.x, v.y), v.z); }
fn sat(a: f32) -> f32 { return clamp(a, 0.0, 1.0); }
fn transform_direction(dir: vec3<f32>, m: mat4x4<f32>) -> vec3<f32> { return normalize((m * vec4(dir, 0.0)).xyz); }
// ( vec4( dir, 0.0 ) * viewMatrix ).xyz: the transpose of the view's rotation
fn by_inverse_view(dir: vec3<f32>) -> vec3<f32> {
	let m = frame.view;
	return normalize(vec3(dot(dir, m[0].xyz), dot(dir, m[1].xyz), dot(dir, m[2].xyz)));
}
fn brdf_lambert(c: vec3<f32>) -> vec3<f32> { return RECIPROCAL_PI * c; }
fn f_schlick(f0: vec3<f32>, f90: f32, dot_vh: f32) -> vec3<f32> {
	let fresnel = exp2((-5.55473 * dot_vh - 6.98316) * dot_vh);
	return f0 * (1.0 - fresnel) + (f90 * fresnel);
}

struct PhysicalMaterial {
	diffuse_color: vec3<f32>,
	diffuse_contribution: vec3<f32>,
	specular_color: vec3<f32>,
	specular_color_blended: vec3<f32>,
	roughness: f32,
	metalness: f32,
	specular_f90: f32,
	dfg: vec2<f32>,
	multi_scattering_compensation: vec3<f32>,
	use_clearcoat: bool,
	clearcoat: f32,
	clearcoat_roughness: f32,
	clearcoat_f0: vec3<f32>,
	clearcoat_f90: f32,
	use_sheen: bool,
	sheen_color: vec3<f32>,
	sheen_roughness: f32,
	ior: f32,
}
struct ReflectedLight {
	direct_diffuse: vec3<f32>,
	direct_specular: vec3<f32>,
	indirect_diffuse: vec3<f32>,
	indirect_specular: vec3<f32>,
}
struct IncidentLight {
	color: vec3<f32>,
	direction: vec3<f32>,
	visible: bool,
}
// the "temporary" globals of lights_physical_pars_fragment
var<private> clearcoat_specular_direct: vec3<f32>;
var<private> clearcoat_specular_indirect: vec3<f32>;
var<private> sheen_specular_direct: vec3<f32>;
var<private> sheen_specular_indirect: vec3<f32>;

// texture2D( dfgLUT, uv ).rg: 16 x 16, linear filtering, clamped to the edge
fn dfg_lut(uv: vec2<f32>) -> vec2<f32> {
	let p = clamp(uv * 16.0 - 0.5, vec2(0.0), vec2(15.0));
	let i0 = vec2<i32>(floor(p));
	let i1 = min(i0 + vec2(1), vec2(15));
	let f = p - floor(p);
	let a = DFG_LUT[i0.y * 16 + i0.x];
	let b = DFG_LUT[i0.y * 16 + i1.x];
	let c = DFG_LUT[i1.y * 16 + i0.x];
	let d = DFG_LUT[i1.y * 16 + i1.x];
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn v_ggx_smith_correlated(alpha: f32, dot_nl: f32, dot_nv: f32) -> f32 {
	let a2 = pow2(alpha);
	let gv = dot_nl * sqrt(a2 + (1.0 - a2) * pow2(dot_nv));
	let gl = dot_nv * sqrt(a2 + (1.0 - a2) * pow2(dot_nl));
	return 0.5 / max(gv + gl, EPSILON);
}
fn d_ggx(alpha: f32, dot_nh: f32) -> f32 {
	let a2 = pow2(alpha);
	let denom = pow2(dot_nh) * (a2 - 1.0) + 1.0;
	return RECIPROCAL_PI * a2 / pow2(denom);
}
fn brdf_ggx_clearcoat(light_dir: vec3<f32>, view_dir: vec3<f32>, normal: vec3<f32>, m: PhysicalMaterial) -> vec3<f32> {
	let roughness = max(m.clearcoat_roughness, 0.045);
	let alpha = pow2(roughness);
	let half_dir = normalize(light_dir + view_dir);
	let dot_nl = sat(dot(normal, light_dir));
	let dot_nv = sat(dot(normal, view_dir));
	let dot_nh = sat(dot(normal, half_dir));
	let dot_vh = sat(dot(view_dir, half_dir));
	let f = f_schlick(m.clearcoat_f0, m.clearcoat_f90, dot_vh);
	return f * (v_ggx_smith_correlated(alpha, dot_nl, dot_nv) * d_ggx(alpha, dot_nh));
}
fn brdf_ggx(light_dir: vec3<f32>, view_dir: vec3<f32>, normal: vec3<f32>, m: PhysicalMaterial) -> vec3<f32> {
	let f0 = m.specular_color_blended;
	let f90 = m.specular_f90;
	let roughness = max(m.roughness, 0.045);
	let alpha = pow2(roughness);
	let half_dir = normalize(light_dir + view_dir);
	let dot_nl = sat(dot(normal, light_dir));
	let dot_nv = sat(dot(normal, view_dir));
	let dot_nh = sat(dot(normal, half_dir));
	let dot_vh = sat(dot(view_dir, half_dir));
	let f = f_schlick(f0, f90, dot_vh);
	return f * (v_ggx_smith_correlated(alpha, dot_nl, dot_nv) * d_ggx(alpha, dot_nh));
}
fn d_charlie(roughness: f32, dot_nh: f32) -> f32 {
	let alpha = pow2(roughness);
	let inv_alpha = 1.0 / alpha;
	let cos2h = dot_nh * dot_nh;
	let sin2h = max(1.0 - cos2h, 0.0078125);
	return (2.0 + inv_alpha) * pow(sin2h, inv_alpha * 0.5) / (2.0 * PI);
}
fn v_neubelt(dot_nv: f32, dot_nl: f32) -> f32 {
	return sat(1.0 / (4.0 * (dot_nl + dot_nv - dot_nl * dot_nv)));
}
fn brdf_sheen(light_dir: vec3<f32>, view_dir: vec3<f32>, normal: vec3<f32>, sheen_color: vec3<f32>, sheen_roughness: f32) -> vec3<f32> {
	let half_dir = normalize(light_dir + view_dir);
	let dot_nl = sat(dot(normal, light_dir));
	let dot_nv = sat(dot(normal, view_dir));
	let dot_nh = sat(dot(normal, half_dir));
	return sheen_color * (d_charlie(sheen_roughness, dot_nh) * v_neubelt(dot_nv, dot_nl));
}
fn ibl_sheen_brdf(normal: vec3<f32>, view_dir: vec3<f32>, roughness: f32) -> f32 {
	let dot_nv = sat(dot(normal, view_dir));
	let r2 = roughness * roughness;
	let r_inv = 1.0 / (roughness + 0.1);
	let a = -1.9362 + 1.0678 * roughness + 0.4573 * r2 - 0.8469 * r_inv;
	let b = -0.6014 + 0.5538 * roughness - 0.4670 * r2 - 0.1255 * r_inv;
	return sat(exp(a * dot_nv + b));
}
fn environment_brdf(normal: vec3<f32>, view_dir: vec3<f32>, specular_color: vec3<f32>, specular_f90: f32, roughness: f32) -> vec3<f32> {
	let dot_nv = sat(dot(normal, view_dir));
	let fab = dfg_lut(vec2(roughness, dot_nv));
	return specular_color * fab.x + specular_f90 * fab.y;
}
struct Scatter { single: vec3<f32>, multi: vec3<f32> }
fn compute_multiscattering(fab: vec2<f32>, specular_color: vec3<f32>, specular_f90: f32) -> Scatter {
	let fr = specular_color;
	let fss_ess = fr * fab.x + specular_f90 * fab.y;
	let ess = fab.x + fab.y;
	let ems = 1.0 - ess;
	let favg = fr + (1.0 - fr) * 0.047619;
	let fms = fss_ess * favg / (1.0 - ems * favg);
	return Scatter(fss_ess, fms * ems);
}

// RE_Direct_Physical with DIRECT_BANDS
fn re_direct(direct_light: IncidentLight, geometry_normal: vec3<f32>, geometry_view_dir: vec3<f32>, geometry_clearcoat_normal: vec3<f32>, m: PhysicalMaterial, s: CozySurface, stock_lamp: bool, rl: ptr<function, ReflectedLight>) {
	var dot_nl = sat(dot(geometry_normal, direct_light.direction));
	dot_nl = cozy_direct_dot_nl(s, dot_nl, direct_light.direction, stock_lamp);
	var irradiance = dot_nl * direct_light.color;
	if (m.use_clearcoat) {
		let dot_nlcc = sat(dot(geometry_clearcoat_normal, direct_light.direction));
		let cc_irradiance = dot_nlcc * direct_light.color;
		clearcoat_specular_direct += cc_irradiance * brdf_ggx_clearcoat(direct_light.direction, geometry_view_dir, geometry_clearcoat_normal, m);
	}
	if (m.use_sheen) {
		sheen_specular_direct += irradiance * brdf_sheen(direct_light.direction, geometry_view_dir, geometry_normal, m.sheen_color, m.sheen_roughness);
		let sheen_albedo_v = ibl_sheen_brdf(geometry_normal, geometry_view_dir, m.sheen_roughness);
		let sheen_albedo_l = ibl_sheen_brdf(geometry_normal, direct_light.direction, m.sheen_roughness);
		let sheen_energy_comp = 1.0 - max3(m.sheen_color) * max(sheen_albedo_v, sheen_albedo_l);
		irradiance *= sheen_energy_comp;
	}
	let specular_brdf = brdf_ggx(direct_light.direction, geometry_view_dir, geometry_normal, m);
	(*rl).direct_specular += irradiance * specular_brdf * m.multi_scattering_compensation;
	let half_dir = normalize(direct_light.direction + geometry_view_dir);
	let dot_vh = sat(dot(geometry_view_dir, half_dir));
	let f = f_schlick(m.specular_color, m.specular_f90, dot_vh);
	let diffuse_brdf = brdf_lambert(m.diffuse_contribution);
	(*rl).direct_diffuse += irradiance * diffuse_brdf * (1.0 - f);
}

// RE_IndirectDiffuse_Physical with FILL_BANDS
fn re_indirect_diffuse(irradiance: vec3<f32>, geometry_normal: vec3<f32>, geometry_view_dir: vec3<f32>, m: PhysicalMaterial, s: CozySurface, rl: ptr<function, ReflectedLight>) {
	let sc = compute_multiscattering(m.dfg, m.specular_color, m.specular_f90);
	var diffuse = irradiance * s.fill_gain * brdf_lambert(m.diffuse_contribution) * (1.0 - sc.single - sc.multi);
	if (m.use_sheen) {
		let sheen_albedo = ibl_sheen_brdf(geometry_normal, geometry_view_dir, m.sheen_roughness);
		sheen_specular_indirect += irradiance * m.sheen_color * sheen_albedo * RECIPROCAL_PI;
		let sheen_energy_comp = 1.0 - max3(m.sheen_color) * sheen_albedo;
		diffuse *= sheen_energy_comp;
	}
	(*rl).indirect_diffuse += diffuse;
}

// RE_IndirectSpecular_Physical with IBL_DIFFUSE_BANDS
fn re_indirect_specular(radiance: vec3<f32>, irradiance: vec3<f32>, clearcoat_radiance: vec3<f32>, geometry_normal: vec3<f32>, geometry_view_dir: vec3<f32>, geometry_clearcoat_normal: vec3<f32>, m: PhysicalMaterial, s: CozySurface, rl: ptr<function, ReflectedLight>) {
	if (m.use_clearcoat) {
		clearcoat_specular_indirect += clearcoat_radiance * environment_brdf(geometry_clearcoat_normal, geometry_view_dir, m.clearcoat_f0, m.clearcoat_f90, m.clearcoat_roughness);
	}
	if (m.use_sheen) {
		sheen_specular_indirect += irradiance * m.sheen_color * ibl_sheen_brdf(geometry_normal, geometry_view_dir, m.sheen_roughness) * RECIPROCAL_PI;
	}
	let d = compute_multiscattering(m.dfg, m.specular_color, m.specular_f90);
	let me = compute_multiscattering(m.dfg, m.diffuse_color, m.specular_f90);
	let single = mix(d.single, me.single, m.metalness);
	let multi = mix(d.multi, me.multi, m.metalness);
	let total_dielectric = d.single + d.multi;
	let diffuse = m.diffuse_contribution * (1.0 - total_dielectric);
	let cosine_weighted_irradiance = irradiance * RECIPROCAL_PI;
	var indirect_specular = radiance * single;
	indirect_specular += multi * cosine_weighted_irradiance;
	var indirect_diffuse = diffuse * cosine_weighted_irradiance * s.fill_gain;
	if (m.use_sheen) {
		let sheen_albedo = ibl_sheen_brdf(geometry_normal, geometry_view_dir, m.sheen_roughness);
		let sheen_energy_comp = 1.0 - max3(m.sheen_color) * sheen_albedo;
		indirect_specular *= sheen_energy_comp;
		indirect_diffuse *= sheen_energy_comp;
	}
	(*rl).indirect_specular += indirect_specular;
	(*rl).indirect_diffuse += indirect_diffuse;
}

// getDistanceAttenuation with FALLOFF_BANDS
fn get_distance_attenuation(s: CozySurface, light_distance: f32, cutoff_distance: f32, decay_exponent: f32) -> f32 {
	var distance_falloff = 1.0 / max(pow(light_distance, decay_exponent), 0.01);
	if (cutoff_distance > 0.0) {
		distance_falloff *= pow2(sat(1.0 - pow4(light_distance / cutoff_distance)));
	}
	return cozy_distance_falloff(s, distance_falloff, light_distance, cutoff_distance, decay_exponent);
}


// material-look.js: the pattern's uniforms in the material params (material_look.rs `pattern_params`): p14 lookExtent
// and lookTile, p15 lookGrain and lookAmount.xyz, p13.z lookAmount.w, lookMask in p10.z, p10.w, p13.w; lookMap t5
fn look_amount() -> vec4<f32> { return vec4(material.p[15].y, material.p[15].z, material.p[15].w, material.p[13].z); }
fn look_mask() -> vec3<f32> { return vec3(material.p[10].z, material.p[10].w, material.p[13].w); }
struct LookFrame { pos: vec3<f32>, w: vec3<f32> }
fn look_pattern(v: VsOut) -> LookFrame {
	let model = object.model;
	let c0 = model[0].xyz;
	let c1 = model[1].xyz;
	let c2 = model[2].xyz;
	let size = max(vec3(length(c0), length(c1), length(c2)), vec3(1e-6));
	let extent = material.p[14].xyz;
	let tile = max(material.p[14].w, 1e-6);
	let grain = material.p[15].x;
	let ext = extent * size;
	let up = vec3(c0.y, c1.y, c2.y) / size;
	var axis = 1;
	if (grain > 1.5) {
		var score = abs(up);
		let thin = min(ext.x, min(ext.y, ext.z));
		let mid = ext.x + ext.y + ext.z - thin - max(ext.x, max(ext.y, ext.z));
		if (thin < 0.35 * mid) { score -= 2.0 * vec3<f32>(ext == vec3(thin)); }
		axis = select(select(2, 1, score.y >= score.z), 0, score.x >= score.y && score.x >= score.z);
	} else if (grain > 0.5) {
		axis = select(select(2, 1, ext.y >= ext.z), 0, ext.x >= ext.y && ext.x >= ext.z);
	}
	// transformed: the object-space position (model^-1 of the world position)
	let transformed = look_inverse_apply(c0, c1, c2, v.world_position - model[3].xyz);
	// objectNormal's direction: transpose(model_view 3 x 3) * view normal
	let mv = object.model_view;
	let object_normal = vec3(dot(mv[0].xyz, v.view_normal), dot(mv[1].xyz, v.view_normal), dot(mv[2].xyz, v.view_normal));
	var p = transformed * size / tile;
	var n = object_normal / size;
	if (axis == 0) { p = p.yxz; n = n.yxz; } else if (axis == 2) { p = p.xzy; n = n.xzy; }
	var up_axis = up.y;
	if (axis == 0) { up_axis = up.x; } else if (axis == 2) { up_axis = up.z; }
	if (grain > 1.5 && up_axis < 0.0) { p.y = -p.y; n.y = -n.y; }
	var w = pow(abs(normalize(n)), vec3(4.0));
	w /= w.x + w.y + w.z;
	return LookFrame(p, w);
}
// (columns a, b, c)^-1 * x by the adjugate: the rows of the inverse are the cross products over the determinant
fn look_inverse_apply(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, x: vec3<f32>) -> vec3<f32> {
	let r0 = cross(b, c);
	let r1 = cross(c, a);
	let r2 = cross(a, b);
	let det = dot(a, r0);
	return vec3(dot(r0, x), dot(r1, x), dot(r2, x)) / det;
}
// texture2D's implicit derivatives, given explicitly: those of vLookPos (dx, dy; the offset lookups of the relief
// have the same, a derivative of a derivative being 0 within a quad), so the tile's mips and anisotropy apply
fn look_triplanar(q: vec3<f32>, w: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> vec4<f32> {
	return textureSampleGrad(t5, s5, q.zy, dx.zy, dy.zy) * w.x + textureSampleGrad(t5, s5, q.xz, dx.xz, dy.xz) * w.y + textureSampleGrad(t5, s5, q.xy, dx.xy, dy.xy) * w.z;
}
fn look_perturb(sx: vec3<f32>, sy: vec3<f32>, n: vec3<f32>, dh: vec2<f32>, face: f32) -> vec3<f32> {
	let r1 = cross(sy, n);
	let r2 = cross(n, sx);
	let det = dot(sx, r1) * face;
	if (abs(det) < 1e-14) { return n; }
	return normalize(abs(det) * n - sign(det) * (dh.x * r1 + dh.y * r2));
}

fn lit_fragment(v: VsOut, front: bool) -> vec4<f32> {
	clearcoat_specular_direct = vec3(0.0);
	clearcoat_specular_indirect = vec3(0.0);
	sheen_specular_direct = vec3(0.0);
	sheen_specular_indirect = vec3(0.0);
	let p0 = material.p[0];
	let p1 = material.p[1];
	let p2 = material.p[2];
	let p3 = material.p[3];
	let p4 = material.p[4];
	let p5 = material.p[5];
	let p6 = material.p[6];
	let p10 = material.p[10];
	let s = cozy_surface();
	// MeshPhysicalMaterial defines IOR and USE_SPECULAR; with ior 1.5 and the default specular it gives the same
	// 0.04 as MeshStandardMaterial, so a material without its own ior takes Standard's branch
	let physical = p5.x != 1.5;
	// material-look.js (onBeforeCompile "cozyclay-look-1"): the pattern's frame. VERTEX_BODY runs here on the
	// interpolated world position (affine, so the same as three's interpolated vLookPos) and on the object normal's
	// direction recovered from the view normal (normal_matrix^-1 = transpose of model_view's 3 x 3)
	let pat = look_pattern(v);
	let look_dx = dpdx(pat.pos);
	let look_dy = dpdy(pat.pos);
	let look_on = material.p[14].w > 0.0;
	var look_tex = vec4(0.5, 0.5, 0.5, 0.0);
	var look_dh = vec2(0.0);
	if (look_on) {
		look_tex = look_triplanar(pat.pos, pat.w, look_dx, look_dy);
		look_dh = material.p[15].z * (vec2(look_triplanar(pat.pos + look_dx, pat.w, look_dx, look_dy).g, look_triplanar(pat.pos + look_dy, pat.w, look_dx, look_dy).g) - look_tex.g);
	}
	let view_pos_dx = dpdx(-v.view_position);
	let view_pos_dy = dpdy(-v.view_position);
	// the derivatives first (uniform control flow): flat normal, geometry roughness
	let fdx = dpdx(v.view_position);
	let fdy = dpdy(v.view_position);
	let face_direction = select(-1.0, 1.0, front);
	var normal: vec3<f32>;
	if (p5.z > 0.5) {
		normal = normalize(cross(fdx, fdy));
	} else {
		normal = normalize(v.view_normal);
		if (p5.w > 1.5) { normal *= face_direction; }
	}
	let non_perturbed_normal = normal;
	// FRAGMENT_NORMAL (after normal_fragment_maps): the pattern's relief by the surface gradient
	if (look_on && !s.plain) {
		normal = look_perturb(view_pos_dx, view_pos_dy, normal, look_dh, face_direction);
	}
	let dxy = max(abs(dpdx(non_perturbed_normal)), abs(dpdy(non_perturbed_normal)));
	let geometry_roughness = max(max(dxy.x, dxy.y), dxy.z);
	var map_texel = vec4(1.0);
	if (p3.x > 0.5) { map_texel = textureSample(t0, s0, uv_transform(v.uv, 7)); }
	var rough_texel = vec4(1.0);
	if (p3.z > 0.5) { rough_texel = textureSample(t2, s2, v.uv); }

	var diffuse_color = vec4(p0.rgb, p0.a);
	diffuse_color *= map_texel;
	if (p10.y > 0.5) { diffuse_color = vec4(diffuse_color.rgb * v.color.rgb, diffuse_color.a); }
	// FRAGMENT_COLOR (not under COZY_PLAIN)
	if (look_on && !s.plain) {
		let amount = look_amount();
		diffuse_color = vec4(diffuse_color.rgb * max(0.0, 1.0 + (look_tex.r - 0.5) * 2.0 * amount.x), diffuse_color.a);
		diffuse_color = vec4(mix(diffuse_color.rgb, look_mask(), look_tex.a * amount.w), diffuse_color.a);
	}
	if (p2.w > 0.0 && diffuse_color.a < p2.w) { discard; }
	var roughness_factor = p2.x * rough_texel.g;
	// FRAGMENT_ROUGHNESS
	if (look_on && !s.plain) {
		roughness_factor = clamp(roughness_factor + (look_tex.b - 0.5) * 2.0 * look_amount().z, 0.03, 1.0);
	}
	let metalness_factor = p2.y;
	let total_emissive_radiance = p1.rgb * p1.w;

	// lights_physical_fragment
	var m: PhysicalMaterial;
	m.diffuse_color = diffuse_color.rgb;
	m.diffuse_contribution = diffuse_color.rgb * (1.0 - metalness_factor);
	m.metalness = metalness_factor;
	m.roughness = max(roughness_factor, 0.045);
	m.roughness += geometry_roughness;
	m.roughness = min(m.roughness, 1.0);
	// MeshPhysicalMaterial's specularIntensity as 1 - p9.w: 0 there leaves three's default 1 (every other draw); the
	// deck's own 0 (room.jsx makeDeckMaterial) gives no specular at all. An ior of 1.5 makes the physical branch's
	// numbers those of the branch below (0.04), so the factor is taken in both.
	let specular_intensity = 1.0 - material.p[9].w;
	if (physical) {
		// IOR and USE_SPECULAR (specularColor white)
		m.ior = p5.x;
		m.specular_f90 = mix(specular_intensity, 1.0, metalness_factor);
		m.specular_color = min(vec3(pow2((m.ior - 1.0) / (m.ior + 1.0))), vec3(1.0)) * specular_intensity;
		m.specular_color_blended = mix(m.specular_color, diffuse_color.rgb, metalness_factor);
	} else {
		// IOR is defined for every MeshPhysicalMaterial (transmission reads it); 1.5 here (lit_draw's Standard too)
		m.ior = p5.x;
		m.specular_color = vec3(0.04) * specular_intensity;
		m.specular_color_blended = mix(m.specular_color, diffuse_color.rgb, metalness_factor);
		m.specular_f90 = mix(specular_intensity, 1.0, metalness_factor);
	}
	m.use_clearcoat = p4.x > 0.0;
	if (m.use_clearcoat) {
		m.clearcoat = sat(p4.x);
		m.clearcoat_roughness = max(p4.y, 0.045);
		m.clearcoat_roughness += geometry_roughness;
		m.clearcoat_roughness = min(m.clearcoat_roughness, 1.0);
		m.clearcoat_f0 = vec3(0.04);
		m.clearcoat_f90 = 1.0;
	}
	m.use_sheen = p5.y > 0.0;
	if (m.use_sheen) {
		// WebGLMaterials: sheenColor times sheen
		m.sheen_color = p6.rgb * p5.y;
		m.sheen_roughness = clamp(p6.w, 0.0001, 1.0);
	}
	// FLAT: no highlight and no mirrored surroundings under the bands and the plain look
	if (s.bands || s.plain) {
		m.diffuse_contribution = diffuse_color.rgb;
		m.specular_color = vec3(0.0);
		m.specular_color_blended = vec3(0.0);
		m.specular_f90 = 0.0;
	}

	// lights_fragment_begin
	let geometry_position = -v.view_position;
	let geometry_normal = normal;
	let is_orthographic = frame.projection[2][3] != -1.0;
	var geometry_view_dir = normalize(v.view_position);
	if (is_orthographic) { geometry_view_dir = vec3(0.0, 0.0, 1.0); }
	var geometry_clearcoat_normal = vec3(0.0);
	if (m.use_clearcoat) { geometry_clearcoat_normal = non_perturbed_normal; }
	let dot_nv_ms = sat(dot(geometry_normal, geometry_view_dir));
	m.dfg = dfg_lut(vec2(m.roughness, dot_nv_ms));
	let ess_ms = m.dfg.x + m.dfg.y;
	m.multi_scattering_compensation = 1.0 + m.specular_color_blended * (1.0 / ess_ms - 1.0);

	var rl: ReflectedLight;
	rl.direct_diffuse = vec3(0.0);
	rl.direct_specular = vec3(0.0);
	rl.indirect_diffuse = vec3(0.0);
	rl.indirect_specular = vec3(0.0);
	let world_normal = by_inverse_view(v.view_normal);
	var stock_lamp = false;
	let n_lights = arrayLength(&lights);
	// three's loops: point lights, spot lights, directional lights (device.rs keeps each kind in three's order)
	for (var round = 0u; round < 3u; round++) {
		let want = select(select(2.0, 4.0, round == 1u), 3.0, round == 0u);
		for (var i = 0u; i < n_lights; i++) {
			let l = lights[i];
			if (l.kind.x != want) { continue; }
			var direct_light: IncidentLight;
			if (want == 3.0) {
				// getPointLightInfo
				let l_vector = l.position.xyz - geometry_position;
				direct_light.direction = normalize(l_vector);
				let light_distance = length(l_vector);
				direct_light.color = l.color.rgb * get_distance_attenuation(s, light_distance, l.params.x, l.params.y);
				direct_light.visible = any(direct_light.color != vec3(0.0));
				if (s.lamp_stock) { stock_lamp = true; }
			} else if (want == 4.0) {
				// getSpotLightInfo
				let l_vector = l.position.xyz - geometry_position;
				direct_light.direction = normalize(l_vector);
				let angle_cos = dot(direct_light.direction, l.direction.xyz);
				let spot_attenuation = smoothstep(l.params.z, l.params.w, angle_cos);
				if (spot_attenuation > 0.0) {
					let light_distance = length(l_vector);
					direct_light.color = l.color.rgb * spot_attenuation;
					direct_light.color *= get_distance_attenuation(s, light_distance, l.params.x, l.params.y);
					direct_light.visible = any(direct_light.color != vec3(0.0));
				} else {
					direct_light.color = vec3(0.0);
					direct_light.visible = false;
				}
				if (s.lamp_stock) { stock_lamp = true; }
			} else {
				// getDirectionalLightInfo
				direct_light.color = l.color.rgb;
				direct_light.direction = l.direction.xyz;
				direct_light.visible = true;
				if (s.lamp_stock) { stock_lamp = false; }
			}
			let si = i32(l.kind.y);
			if (si >= 0 && direct_light.visible) {
				direct_light.color *= cozy_light_shadow(si, u32(want), v.world_position, world_normal, s.bands);
			}
			re_direct(direct_light, geometry_normal, geometry_view_dir, geometry_clearcoat_normal, m, s, stock_lamp, &rl);
		}
	}
	// indirect: ambient, hemisphere (HEMI_BANDS), environment (IBL_BANDS)
	var ibl_irradiance = vec3(0.0);
	var irradiance = light_info.ambient.rgb;
	for (var i = 0u; i < n_lights; i++) {
		let l = lights[i];
		if (l.kind.x != 1.0) { continue; }
		let dot_nl = dot(geometry_normal, l.position.xyz);
		let w = cozy_hemi_weight(s, dot_nl);
		irradiance += mix(l.direction.rgb, l.color.rgb, w);
	}
	var radiance = vec3(0.0);
	var clearcoat_radiance = vec3(0.0);
	if (env_present()) {
		// the studio room (light_info.environment.w 1, material-look.js reflectWhenBare): each material's own
		// envMapIntensity (p2.z, 0 for a material that does not reflect it); a scene environment: the scene's alone
		let own = select(1.0, p2.z, light_info.environment.w > 0.5);
		ibl_irradiance += cozy_ibl_irradiance(s, geometry_normal) * own;
		radiance += getIBLRadiance(geometry_view_dir, geometry_normal, m.roughness) * own;
		if (m.use_clearcoat) {
			clearcoat_radiance += getIBLRadiance(geometry_view_dir, geometry_clearcoat_normal, m.clearcoat_roughness) * own;
		}
	}
	re_indirect_diffuse(irradiance, geometry_normal, geometry_view_dir, m, s, &rl);
	re_indirect_specular(radiance, ibl_irradiance, clearcoat_radiance, geometry_normal, geometry_view_dir, geometry_clearcoat_normal, m, s, &rl);

	var total_diffuse = rl.direct_diffuse + rl.indirect_diffuse;
	let total_specular = rl.direct_specular + rl.indirect_specular;
	var alpha = diffuse_color.a;
	// transmission_fragment
	if (p4.z > 0.0) {
		let t = transmission_mix(v, normal, m, p4.z, p4.w);
		alpha = mix(1.0, t.a, p4.z) * alpha;
		total_diffuse = mix(total_diffuse, t.rgb, p4.z);
	}
	var outgoing = total_diffuse + total_specular + total_emissive_radiance;
	if (m.use_sheen) {
		outgoing = outgoing + sheen_specular_direct + sheen_specular_indirect;
	}
	if (m.use_clearcoat) {
		let dot_nvcc = sat(dot(geometry_clearcoat_normal, geometry_view_dir));
		let fcc = f_schlick(m.clearcoat_f0, m.clearcoat_f90, dot_nvcc);
		outgoing = outgoing * (1.0 - m.clearcoat * fcc) + (clearcoat_specular_direct + clearcoat_specular_indirect) * m.clearcoat;
	}
	// opaque_fragment: OPAQUE (not transparent, normal blending) gives alpha 1 (p13.y, see port/picture-surface.md)
	if (material.p[13].y > 0.5) { alpha = 1.0; }
	return vec4(outgoing, alpha);
}
"#
	};
}

/// A stand-in for the shadow lookup while picture-light's shadow::WGSL does not define `cozy_light_shadow`: nothing
/// is shadowed (every frame drawn with it is reported as such).
macro_rules! shadow_stand_in {
	() => {
		r#"
fn cozy_light_shadow(shadow_index: i32, kind: u32, world_position: vec3<f32>, world_normal: vec3<f32>, bands: bool) -> f32 { return 1.0; }
"#
	};
}

/// The name of the shadow hook the lit program calls: `cozy_light_shadow(shadow_index: i32, kind: u32 (2
/// directional, 3 point, 4 spot), world_position: vec3<f32>, world_normal: vec3<f32>, bands: bool) -> f32` (three's
/// `getShadow` / `getPointShadow` with the light's ShadowRec, the shadow coordinate made from the world position and
/// normal as shadowmap_pars_vertex does, and the bands' patch of the shadow chunk when `bands`).
pub const SHADOW_HOOK: &str = "fn cozy_light_shadow";

const fn has(hay: &[u8], needle: &[u8]) -> bool {
	if needle.len() > hay.len() {
		return false;
	}
	let mut i = 0;
	while i + needle.len() <= hay.len() {
		let mut j = 0;
		while j < needle.len() && hay[i + j] == needle[j] {
			j += 1;
		}
		if j == needle.len() {
			return true;
		}
		i += 1;
	}
	false
}

/// Whether picture-light's shadow lookup is in (else [`WGSL`] carries the stand-in).
pub const SHADOWS_IN: bool = has(crate::shadow::WGSL.as_bytes(), SHADOW_HOOK.as_bytes());

/// WGSL of the physical lighting model (Standard, and Physical's clearcoat, sheen, ior), the direct light loops
/// (ambient, hemisphere, directional, point, spot) with the shadow lookup the shadow module gives, and the material
/// inputs (colour, map, roughness, metalness, emissive, vertex colours, flat normals, alpha test).
pub const WGSL: &str = if SHADOWS_IN { concat!(lit_body!()) } else { concat!(shadow_stand_in!(), lit_body!()) };

/// The program as the device puts it together (device.rs head), for a check that compiles it.
pub fn program_source() -> String {
	format!(
		"{}{}{}{}{}{}{}{}{}",
		crate::device::PRELUDE,
		crate::output::WGSL,
		crate::device::LIGHTS_PRELUDE,
		crate::shadow::WGSL,
		crate::env_light::WGSL,
		crate::transmission::WGSL,
		crate::surface_look::WGSL,
		WGSL,
		crate::device::LIT_MAIN
	)
}

/// The module against the JS original's records (tests/traces.rs runs it). The lit picture is measured by the frames
/// (tests/picture-surface.rs, the oracle); here: the program compiles on this machine's device, and every lit
/// material of the dumps converts to a lit draw of the device (one case a capture).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = vec![];
	match crate::Gpu::headless() {
		Ok(gpu) => {
			let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
			let _m = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("lit"), source: wgpu::ShaderSource::Wgsl(program_source().into()) });
			let err = crate::block_on(scope.pop());
			out.push(match err {
				None => CaseResult::same(format!("lit program compiles (shadows {})", if SHADOWS_IN { "in" } else { "stand-in" })),
				Some(e) => CaseResult::differs("lit program compiles", e.to_string()),
			});
		}
		Err(e) => out.push(CaseResult::differs("lit program compiles", format!("no device: {e:?}"))),
	}
	for (doc, name) in inputs.captures().into_iter().filter(|(_, n)| n.starts_with("off-") || n.starts_with("toon-") || n.starts_with("plain-")) {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let lit = cap.materials.iter().filter(|(_, m)| matches!(m.kind.as_str(), "MeshStandardMaterial" | "MeshPhysicalMaterial")).count();
		if lit == 0 {
			continue;
		}
		out.push(match crate::from_trace::draw_list(&cap) {
			Ok((list, _)) => {
				let n = list.materials.iter().filter(|m| matches!(m, crate::frame::Material::Standard { .. } | crate::frame::Material::Physical { .. })).count();
				if n > 0 { CaseResult::same(format!("{case} ({n} lit materials)")) } else { CaseResult::differs(case, "no lit material in the draw list") }
			}
			Err(e) => CaseResult::differs(case, e),
		});
	}
	out
}
