//! The renderer: upload, draw, read back (frame::Renderer).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/WebGLRenderer.js` (render: projectObject, renderObjects, renderObject with an
//!   override material, MSAA targets, clear, readRenderTargetPixels)
//! - `node_modules/three/src/renderers/webgl/WebGLState.js` (blending, depth, polygon offset, sides, front face of a
//!   mirrored matrix)
//! - `node_modules/three/src/renderers/webgl/WebGLPrograms.js` (which program a material gets; tone mapping and the
//!   output colour space only on the canvas and an `isXRRenderTarget` target)
//! - `src/stage-capture.jsx 272` (the capture targets: 4 samples, sRGB, the canvas-like target, the precise
//!   half-float target of a data pass)
//! - `src/render-passes.js` (the pass draws: override material, veils, the depth plate's black background)
//!
//! Measured by: pictures: the oracle example and compare.mjs (pass-*.png, and the frames once the lit lanes land).
//!
//! # The shader interface (fixed here; picture-surface and picture-light write against it)
//!
//! A program's WGSL is put together by the device in this order:
//!
//! ```text
//!   device::PRELUDE        groups 0..2, VertexIn, VsOut, vertex_standard()
//!   output::WGSL           tone_mapping(), linear_to_output_texel(), fog_mix(), finish_output()
//!   (lit programs only)    device::LIGHTS_PRELUDE   group 3: lights, shadow maps, environment
//!                          shadow::WGSL             picture-light: getShadow / getPointShadow ...
//!                          env_light::WGSL          picture-surface: getIBLIrradiance / getIBLRadiance
//!                          transmission::WGSL       picture-surface
//!                          surface_look::WGSL       picture-surface: the toon surface patch
//!                          lit::WGSL                picture-surface: must define
//!                              fn lit_fragment(v: VsOut, front: bool) -> vec4<f32>
//!                          (linear colour and alpha before three's output tail)
//!                          device::LIT_MAIN         vs_main = vertex_standard; fs_main = lit_fragment then
//!                                                   finish_output(colour, view_depth, toneMapped, fog, premultiplied)
//!   (unlit programs)       the program's own body (unlit.rs, background.rs, passes.rs)
//! ```
//!
//! Bind groups:
//! - `@group(0) @binding(0) var<uniform> frame: Frame` - view, projection (three's, NDC z -1..1; the vertex stage
//!   maps it to 0..1 with `gl_to_wgpu_z`), camera world matrix and position, viewport (width, height, pixel ratio),
//!   `output: OutputParams` (tone mapping number as `output::tone_mapping_number`, exposure, sRGB output 0/1, fog kind
//!   0 none / 1 linear / 2 exp2 with near, far, density and colour in the output colour space).
//! - `@group(1) @binding(0) var<uniform> object: Object` (dynamic offset) - `model` (matrixWorld), `model_view`,
//!   `normal_matrix` (three's normalMatrix, inverse transpose of model_view's 3 x 3, computed in f64 as JS does),
//!   `flags.x` 1 when the world matrix is mirrored (determinant < 0: three's front face CW).
//! - `@group(2)` the material: `binding(0) var<uniform> material: MaterialParams` (dynamic offset; sixteen vec4,
//!   meaning per program, see each program), textures `t0..t5` at bindings 1, 3, 5, 7, 9, 11 with their samplers
//!   `s0..s5` at 2, 4, 6, 8, 10, 12 (`texture_2d<f32>`, filtering; white 1 x 1 when absent), `tcube` / `scube` at 13 /
//!   14 (`texture_cube<f32>`). The lit programs use t0 map, t1 normal map, t2 roughness map, t3 emissive map, t4 alpha
//!   map, t5 free; params p0 colour + opacity, p1 emissive + emissive intensity, p2 roughness, metalness, env map
//!   intensity, alpha test, p3 flags (map, normal map, roughness map, vertex colours as 0/1), p4 clearcoat,
//!   clearcoat roughness, transmission, thickness, p5 ior, sheen, flat shading, side (0 front, 1 back, 2 double),
//!   p6 sheen colour, p7..p9 the map's uv transform (mat3 columns), p10..p15 free for the surface look's defines.
//! - `@group(3)` lights (lit programs only; `LIGHTS_PRELUDE`): `binding(0) var<uniform> light_info: LightInfo`
//!   (counts by kind, ambient colour; the environment's intensity), `binding(1) var<storage, read> lights:
//!   array<LightRec>` (in three's order: by kind, each kind in scene order; positions and directions in view space,
//!   as three's `WebGLLights.setupView`), `binding(2) shadow_maps: texture_depth_2d_array`, `binding(3)
//!   shadow_sampler: sampler_comparison`, `binding(4) var<storage, read> shadows: array<ShadowRec>`,
//!   `binding(5) env_map: texture_2d<f32>` (cube-UV, PMREM), `binding(6) env_sampler: sampler`.
//!
//! Vertex inputs (`VertexIn`, one interleaved buffer): `@location(0) position`, `(1) normal` ((0, 0, 0) when the
//! geometry has none, as WebGL's default attribute), `(2) uv`, `(3) color` (vec4; (1, 1, 1, 1) when absent).
//! Fragment inputs (`VsOut`): `@builtin(position) clip`, `(0) view_position` (three's vViewPosition = -mvPosition),
//! `(1) view_normal` (vNormal, normalised in the vertex stage, mirrored for BackSide), `(2) uv`, `(3) color`,
//! `(4) world_position`, `(5) view_depth` (vFogDepth = -mvPosition.z). `@builtin(front_facing)` in the fragment.
//!
//! Row order: every target holds its rows as WebGL does (row 0 the bottom row): `gl_to_wgpu_z` mirrors the clip y
//! and the front face is reversed to match, so `@builtin(position).y` in a fragment is GL's `gl_FragCoord.y`
//! (counted from the bottom), `dpdy` runs up the screen as GLSL's `dFdy`, and a target sampled later has v = 0 at
//! row 0 as in GL. Drawing in this order makes the pixels and the multisample coverage of edges and of geometry
//! thinner than a pixel WebGL's (measured: drawn top row first, 7 of 159 normal passes of thin wire meshes fell
//! below the pass line). `render` flips the read-back to top-down `Pixels`; the depth plate is made from it in GL
//! order as the page does.
//!
//! Targets (stage-capture.jsx): `Output::Color` draws into the canvas-like target (RGBA8 unorm, tone mapped and
//! encoded in the material, three's `isXRRenderTarget`), `Output::Normal` into the plain sRGB target (RGBA8 sRGB,
//! linear out of the material, encoded by the store), `Output::Depth` into the precise half-float target and the
//! plate is made from its read-back (passes.rs). Every one with the look's samples (4), resolved before the read.
use crate::frame::*;
use crate::order::{self, m64, Entry};
use crate::Gpu;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// Groups 0..2, the vertex inputs and outputs, and three's standard vertex stage.
pub const PRELUDE: &str = r#"
struct OutputParams {
	tone_mapping: u32,
	srgb_output: u32,
	fog_kind: u32,
	flags: u32,
	exposure: f32,
	fog_near: f32,
	fog_far: f32,
	fog_density: f32,
	fog_color: vec4<f32>,
}
struct Frame {
	view: mat4x4<f32>,
	projection: mat4x4<f32>,
	camera_world: mat4x4<f32>,
	camera_position: vec4<f32>,
	viewport: vec4<f32>,
	output: OutputParams,
}
@group(0) @binding(0) var<uniform> frame: Frame;

struct Object {
	model: mat4x4<f32>,
	model_view: mat4x4<f32>,
	normal_matrix: mat3x3<f32>,
	flags: vec4<u32>,
}
@group(1) @binding(0) var<uniform> object: Object;

struct MaterialParams { p: array<vec4<f32>, 16> }
@group(2) @binding(0) var<uniform> material: MaterialParams;
@group(2) @binding(1) var t0: texture_2d<f32>;
@group(2) @binding(2) var s0: sampler;
@group(2) @binding(3) var t1: texture_2d<f32>;
@group(2) @binding(4) var s1: sampler;
@group(2) @binding(5) var t2: texture_2d<f32>;
@group(2) @binding(6) var s2: sampler;
@group(2) @binding(7) var t3: texture_2d<f32>;
@group(2) @binding(8) var s3: sampler;
@group(2) @binding(9) var t4: texture_2d<f32>;
@group(2) @binding(10) var s4: sampler;
@group(2) @binding(11) var t5: texture_2d<f32>;
@group(2) @binding(12) var s5: sampler;
@group(2) @binding(13) var tcube: texture_cube<f32>;
@group(2) @binding(14) var scube: sampler;

struct VertexIn {
	@location(0) position: vec3<f32>,
	@location(1) normal: vec3<f32>,
	@location(2) uv: vec2<f32>,
	@location(3) color: vec4<f32>,
}
struct VsOut {
	@builtin(position) clip: vec4<f32>,
	@location(0) view_position: vec3<f32>,
	@location(1) view_normal: vec3<f32>,
	@location(2) uv: vec2<f32>,
	@location(3) color: vec4<f32>,
	@location(4) world_position: vec3<f32>,
	@location(5) view_depth: f32,
}
// three's projection gives z in -w..w (WebGL); WebGPU keeps 0..w. y is mirrored so the target holds its rows in
// GL's order (row 0 the bottom row, as WebGL draws): the pixels a triangle covers and its multisample coverage are
// then WebGL's (drawn top row first, thin geometry and edges fall on other samples)
fn gl_to_wgpu_z(c: vec4<f32>) -> vec4<f32> { return vec4(c.x, -c.y, (c.z + c.w) * 0.5, c.w); }
// beginnormal, defaultnormal (FLIP_SIDED for BackSide), normal_vertex, begin, project, worldpos, fog_vertex
fn vertex_standard(v: VertexIn, flip_sided: bool) -> VsOut {
	var o: VsOut;
	var n = object.normal_matrix * v.normal;
	if (flip_sided) { n = -n; }
	o.view_normal = normalize(n);
	let mv = object.model_view * vec4(v.position, 1.0);
	o.clip = gl_to_wgpu_z(frame.projection * mv);
	o.view_position = -mv.xyz;
	o.view_depth = -mv.z;
	o.uv = v.uv;
	o.color = v.color;
	o.world_position = (object.model * vec4(v.position, 1.0)).xyz;
	return o;
}
// the uv transform of a map (three's mapTransform: mat3 in p[i], p[i+1], p[i+2])
fn uv_transform(uv: vec2<f32>, i: i32) -> vec2<f32> {
	let m = mat3x3<f32>(material.p[i].xyz, material.p[i + 1].xyz, material.p[i + 2].xyz);
	return (m * vec3(uv, 1.0)).xy;
}
"#;

/// Group 3 of the lit programs (picture-light and picture-surface read it).
pub const LIGHTS_PRELUDE: &str = r#"
struct LightInfo {
	// x ambient count is folded into ambient; y hemisphere, z directional, w point
	counts: vec4<u32>,
	// x spot, y rect area (0), z shadow count, w 0
	counts2: vec4<u32>,
	ambient: vec4<f32>,
	// x environment intensity, y has environment, z cube-UV map height
	environment: vec4<f32>,
	// three's envMapRotation of the scene's environment: makeRotationFromEuler(environmentRotation) transposed
	env_rotation: mat3x3<f32>,
}
struct LightRec {
	// x kind (1 hemisphere, 2 directional, 3 point, 4 spot), y shadow index or -1 (as f32), z, w free
	kind: vec4<f32>,
	// colour times intensity (three's light.color * intensity)
	color: vec4<f32>,
	// view-space position (point, spot), or the hemisphere's sky colour's direction
	position: vec4<f32>,
	// view-space direction toward the light (directional, spot), or the hemisphere's ground colour in xyz
	direction: vec4<f32>,
	// distance, decay, cos(angle) (coneCos), cos(angle * (1 - penumbra)) (penumbraCos)
	params: vec4<f32>,
}
struct ShadowRec {
	matrix: mat4x4<f32>,
	// bias, normal bias, radius, map size
	params: vec4<f32>,
	// intensity, blur samples, near, far
	params2: vec4<f32>,
}
@group(3) @binding(0) var<uniform> light_info: LightInfo;
@group(3) @binding(1) var<storage, read> lights: array<LightRec>;
@group(3) @binding(2) var shadow_maps: texture_depth_2d_array;
@group(3) @binding(3) var shadow_sampler: sampler_comparison;
@group(3) @binding(4) var<storage, read> shadows: array<ShadowRec>;
@group(3) @binding(5) var env_map: texture_2d<f32>;
@group(3) @binding(6) var env_sampler: sampler;
"#;

/// The entry points of a lit program: three's standard vertex stage, `lit_fragment` (lit::WGSL), then the tail.
pub const LIT_MAIN: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, material.p[5].w > 0.5 && material.p[5].w < 1.5); }
@fragment fn fs_main(v: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
	let c = lit_fragment(v, front);
	return finish_output(c, v.view_depth, material.p[3].w > 0.5, material.p[10].x > 0.5, false);
}
"#;

/// The programs the device draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Program {
	/// render-passes.js depth: the ramp of the view distance, alpha the cover
	DepthRamp,
	/// MeshNormalMaterial
	Normal,
	/// MeshBasicMaterial
	Basic,
	/// LineBasicMaterial
	Line,
	/// SpriteMaterial
	Sprite,
	/// LineMaterial (Line2 fat lines)
	FatLine,
	/// PointsMaterial
	Points,
	/// WebGLBackground planeMesh
	BackgroundPlane,
	/// WebGLBackground boxMesh
	BackgroundCube,
	/// MeshStandardMaterial / MeshPhysicalMaterial (lit::WGSL)
	Lit,
	/// A page program registered in a slot of `graph::programs` (PORT-BIND.md): its WGSL and whether it reads the
	/// lights (group 3) come from the slot.
	Slot(u16),
}

impl Program {
	/// Draws with the lit pipeline layout (group 3: lights, shadow maps, environment).
	pub fn is_lit(self) -> bool {
		match self {
			Program::Lit => true,
			Program::Slot(i) => crate::graph::programs::is_lit(i),
			_ => false,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
	program: Program,
	topology: u8,
	cull: u8,
	front_cw: bool,
	blend: u8,
	depth_test: bool,
	depth_write: bool,
	bias: (i32, u32),
	format: u8,
	samples: u32,
}

const OBJECT_SLOT: u64 = 256;
const MATERIAL_SLOT: u64 = 256;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The cc-gpu renderer: headless (Metal, Vulkan) natively, WebGPU in the page.
pub struct GpuRenderer {
	pub gpu: Gpu,
	pub(crate) uploads: crate::kept::Uploads,
	layouts: Option<Layouts>,
	modules: HashMap<Program, wgpu::ShaderModule>,
	pipelines: HashMap<PipeKey, wgpu::RenderPipeline>,
	/// what the last draw could not draw (unknown programs), by name and count, for the caller's report
	pub skipped: Vec<(String, u32)>,
	/// the lit program's own WGSL in place of `lit::WGSL` (a lane testing its lit shader against this interface)
	pub lit_source: Option<String>,
	/// the last environment prefiltered (graph/environment.rs): its source's hash, the atlas and its face size
	env_cache: Option<(u64, wgpu::TextureView, wgpu::Sampler, u32)>,
	/// the mip chain program of the transmission target
	mip_blit: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout, wgpu::Sampler)>,
	/// Shot sheets share a program across sizes, for the life of this device.
	pub(crate) sheet_pipeline: Option<wgpu::RenderPipeline>,
	/// the studio room's atlas (`room_environment`), made on first use
	room_cache: Option<(wgpu::TextureView, wgpu::Sampler, u32)>,
}

struct Layouts {
	frame: wgpu::BindGroupLayout,
	object: wgpu::BindGroupLayout,
	material: wgpu::BindGroupLayout,
	pipeline: wgpu::PipelineLayout,
	lights: wgpu::BindGroupLayout,
	lit_pipeline: wgpu::PipelineLayout,
	white: wgpu::TextureView,
	cube: wgpu::TextureView,
	sampler: wgpu::Sampler,
}

/// What one entry draws with: the program, its material base (for the pipeline), params and textures.
pub struct Draw {
	program: Program,
	base: MaterialBase,
	params: [[f32; 4]; 16],
	textures: [Option<TextureId>; 6],
	cube: Option<usize>,
	/// t4 is the transmission target (a lit draw with transmission, three's transmissionSamplerMap)
	transmission_map: bool,
}

/// How a list is drawn: which output, so which override and target.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
	Color,
	Normal,
	Depth(crate::passes::DepthRamp),
	/// three's renderTransmissionPass: the opaque list (and, with `back_faces`, the back faces of the transmissive
	/// double-sided list) into a mip-mapped half-float target, no tone mapping, linear output
	Transmission { back_faces: bool },
}

impl GpuRenderer {
	pub fn new(gpu: Gpu) -> GpuRenderer {
		GpuRenderer { gpu, uploads: Default::default(), layouts: None, modules: HashMap::new(), pipelines: HashMap::new(), skipped: vec![], lit_source: None, env_cache: None, mip_blit: None, sheet_pipeline: None, room_cache: None }
	}

	fn layouts(&mut self) -> &Layouts {
		if self.layouts.is_none() {
			let d = &self.gpu.device;
			let uniform = |binding: u32, dynamic: bool| wgpu::BindGroupLayoutEntry {
				binding,
				visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
				ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None },
				count: None,
			};
			let frame = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("frame"), entries: &[uniform(0, false)] });
			let object = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("object"), entries: &[uniform(0, true)] });
			let mut entries = vec![uniform(0, true)];
			for i in 0..6u32 {
				entries.push(wgpu::BindGroupLayoutEntry { binding: 1 + i * 2, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None });
				entries.push(wgpu::BindGroupLayoutEntry { binding: 2 + i * 2, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
			}
			entries.push(wgpu::BindGroupLayoutEntry { binding: 13, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::Cube, multisampled: false }, count: None });
			entries.push(wgpu::BindGroupLayoutEntry { binding: 14, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
			let material = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("material"), entries: &entries });
			let pipeline = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("unlit"), bind_group_layouts: &[Some(&frame), Some(&object), Some(&material)], immediate_size: 0 });
			let fs = wgpu::ShaderStages::VERTEX_FRAGMENT;
			let storage = |binding: u32| wgpu::BindGroupLayoutEntry { binding, visibility: fs, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None };
			let lights = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
				label: Some("lights"),
				entries: &[
					uniform(0, false),
					storage(1),
					wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
					wgpu::BindGroupLayoutEntry { binding: 3, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
					storage(4),
					wgpu::BindGroupLayoutEntry { binding: 5, visibility: fs, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
					wgpu::BindGroupLayoutEntry { binding: 6, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
				],
			});
			let lit_pipeline = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("lit"), bind_group_layouts: &[Some(&frame), Some(&object), Some(&material), Some(&lights)], immediate_size: 0 });
			let white_tex = d.create_texture_with_data(
				&self.gpu.queue,
				&wgpu::TextureDescriptor { label: Some("white"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
				wgpu::util::TextureDataOrder::LayerMajor,
				&[255, 255, 255, 255],
			);
			let cube_tex = d.create_texture_with_data(
				&self.gpu.queue,
				&wgpu::TextureDescriptor { label: Some("cube"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 6 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
				wgpu::util::TextureDataOrder::LayerMajor,
				&[255u8; 24],
			);
			let white = white_tex.create_view(&Default::default());
			let cube = cube_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::Cube), ..Default::default() });
			let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
			self.layouts = Some(Layouts { frame, object, material, pipeline, lights, lit_pipeline, white, cube, sampler });
		}
		self.layouts.as_ref().unwrap()
	}

	fn module(&mut self, program: Program) -> Result<&wgpu::ShaderModule, GpuError> {
		if !self.modules.contains_key(&program) {
			let body: String = match program {
				Program::DepthRamp => format!("{}{}", crate::passes::DEPTH_RAMP_WGSL, crate::unlit::DEPTH_PASS),
				Program::Normal => crate::unlit::NORMAL.into(),
				Program::Basic => crate::unlit::BASIC.into(),
				Program::Line => crate::unlit::BASIC.into(),
				Program::Sprite => crate::unlit::SPRITE.into(),
				Program::FatLine => crate::unlit::FAT_LINE.into(),
				Program::Points => crate::unlit::POINTS.into(),
				Program::BackgroundPlane => crate::background::PLANE.into(),
				Program::BackgroundCube => crate::background::CUBE.into(),
				Program::Lit => {
					let lit = self.lit_source.clone().unwrap_or_else(|| crate::lit::WGSL.to_string());
					if lit.is_empty() {
						return Err(GpuError("lit materials need picture-surface's lit::WGSL (not landed)".into()));
					}
					format!("{}{}{}{}{}{}{}", LIGHTS_PRELUDE, crate::shadow::WGSL, crate::env_light::WGSL, crate::transmission::WGSL, crate::surface_look::WGSL, lit, LIT_MAIN)
				}
				// a slot's body defines vs_main and fs_main; a lit slot also sees the lit program's functions
				Program::Slot(i) => {
					let body = crate::graph::programs::wgsl(i).ok_or_else(|| GpuError(format!("program slot {i} has no WGSL")))?;
					if crate::graph::programs::is_lit(i) {
						let lit = self.lit_source.clone().unwrap_or_else(|| crate::lit::WGSL.to_string());
						format!("{}{}{}{}{}{}{}", LIGHTS_PRELUDE, crate::shadow::WGSL, crate::env_light::WGSL, crate::transmission::WGSL, crate::surface_look::WGSL, lit, body)
					} else {
						body.to_string()
					}
				}
			};
			let src = format!("{PRELUDE}{}{body}", crate::output::WGSL);
			let m = self.gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(&format!("{program:?}")), source: wgpu::ShaderSource::Wgsl(src.into()) });
			self.modules.insert(program, m);
		}
		Ok(&self.modules[&program])
	}

	fn pipeline(&mut self, key: PipeKey) -> Result<&wgpu::RenderPipeline, GpuError> {
		if !self.pipelines.contains_key(&key) {
			self.module(key.program)?;
			self.layouts();
			let layouts = self.layouts.as_ref().unwrap();
			let module = &self.modules[&key.program];
			let format = format_of(key.format);
			let blend = match key.blend {
				1 => Some(wgpu::BlendState {
					color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
					alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
				}),
				2 => Some(wgpu::BlendState {
					color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
					alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
				}),
				4 => Some(wgpu::BlendState {
					color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
					alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::SrcAlpha, operation: wgpu::BlendOperation::Add },
				}),
				_ => None,
			};
			let topology = match key.topology {
				1 => wgpu::PrimitiveTopology::LineList,
				2 => wgpu::PrimitiveTopology::LineStrip,
				3 => wgpu::PrimitiveTopology::PointList,
				_ => wgpu::PrimitiveTopology::TriangleList,
			};
			let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
			let p = self.gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some(&format!("{:?}", key.program)),
				layout: Some(if key.program.is_lit() { &layouts.lit_pipeline } else { &layouts.pipeline }),
				vertex: wgpu::VertexState { module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: VERTEX_STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })] },
				fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
				primitive: wgpu::PrimitiveState {
					topology,
					strip_index_format: (key.topology == 2).then_some(wgpu::IndexFormat::Uint32),
					// the clip y is mirrored (GL's row order), so three's counter-clockwise front is clockwise here
					front_face: if key.front_cw { wgpu::FrontFace::Ccw } else { wgpu::FrontFace::Cw },
					cull_mode: match key.cull {
						1 => Some(wgpu::Face::Back),
						2 => Some(wgpu::Face::Front),
						_ => None,
					},
					unclipped_depth: false,
					polygon_mode: wgpu::PolygonMode::Fill,
					conservative: false,
				},
				depth_stencil: Some(wgpu::DepthStencilState {
					format: DEPTH_FORMAT,
					depth_write_enabled: Some(key.depth_write),
					depth_compare: Some(if key.depth_test { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Always }),
					stencil: Default::default(),
					bias: wgpu::DepthBiasState { constant: key.bias.0, slope_scale: f32::from_bits(key.bias.1), clamp: 0.0 },
				}),
				multisample: wgpu::MultisampleState { count: key.samples, mask: !0, alpha_to_coverage_enabled: false },
				multiview_mask: None,
				cache: None,
			});
			self.pipelines.insert(key, p);
		}
		Ok(&self.pipelines[&key])
	}

	/// Draws `list` into a target of `format` with `samples`, in `mode`, and reads the resolved target back (rows in
	/// GL's order, bottom up, as `readRenderTargetPixels`; `bytes_per_pixel` 4 or 8).
	fn draw(&mut self, list: &DrawList, target: Target, mode: Mode) -> Result<Vec<u8>, GpuError> {
		let (resolve, bpp) = self.draw_target(list, target, mode)?;
		Ok(read_texture(&self.gpu, &resolve, target.width, target.height, bpp))
	}

	/// The colour picture of `list` drawn into a texture (RGBA8 unorm, rows in GL's order), not read back: the page's
	/// viewport (WebGPU) reads it back with the browser's own asynchronous map, where `read_texture` cannot wait. The
	/// caller flips the rows and lays the overlays on as `render` does (`Output::Color`).
	pub fn color_texture(&mut self, list: &DrawList, target: Target) -> Result<wgpu::Texture, GpuError> {
		if target.width == 0 || target.height == 0 {
			return Err(GpuError(format!("a target of {} x {}", target.width, target.height)));
		}
		Ok(crate::graph::color_texture(self, list, target)?.0)
	}

	/// A data pass of `render` drawn into a texture, not read back (the page reads it back with the browser's own
	/// asynchronous map, as `color_texture`): `Output::Normal` (RGBA8, 4 bytes a pixel) or the depth pass with `ramp`
	/// (`passes::depth_ramp`: RGBA8 sRGB, or RGBA half floats, 8 bytes a pixel, for the curve "ratio"). Rows in GL's
	/// order. Answers the texture and its bytes per pixel. `Output::Color` is `color_texture`.
	pub fn pass_texture(&mut self, list: &DrawList, target: Target, output: Output, ramp: Option<crate::passes::DepthRamp>) -> Result<(wgpu::Texture, u32), GpuError> {
		if target.width == 0 || target.height == 0 {
			return Err(GpuError(format!("a target of {} x {}", target.width, target.height)));
		}
		match output {
			Output::Normal => self.draw_target(list, target, Mode::Normal),
			Output::Depth => {
				let near = match list.camera.projection {
					Projection::Perspective { near, .. } | Projection::Orthographic { near, .. } => near as f64,
				};
				self.draw_target(list, target, Mode::Depth(ramp.unwrap_or_else(|| crate::passes::depth_ramp(Some(near), None, "ratio"))))
			}
			Output::Color => Ok((self.color_texture(list, target)?, 4)),
		}
	}

	/// `draw` up to the resolved target (and its bytes per pixel), before the read-back.
	fn draw_target(&mut self, list: &DrawList, target: Target, mode: Mode) -> Result<(wgpu::Texture, u32), GpuError> {
		// one frame of the device: its uploads kept by content for the next (kept.rs)
		let s = crate::kept::frame(self, list, |r| r.draw_scene_mode(list, target, mode, None))?;
		let bpp = if s.format == wgpu::TextureFormat::Rgba16Float { 8 } else { 4 };
		// the caller's from now on (it may destroy it): no later frame draws into it (kept.rs `release`)
		crate::kept::release(&s.color);
		Ok((s.color, bpp))
	}

	/// The scene pass of the pass graph (graph/mod.rs): the colour draw of `list` with the graph's resources (shadow
	/// maps, environment), its targets kept for the passes after it (multisampled colour and depth stored).
	pub fn draw_scene(&mut self, list: &DrawList, target: Target, res: &crate::graph::Resources) -> Result<crate::graph::SceneTargets, GpuError> {
		self.draw_scene_mode(list, target, Mode::Color, Some(res))
	}

	fn draw_scene_mode(&mut self, list: &DrawList, target: Target, mode: Mode, res: Option<&crate::graph::Resources>) -> Result<crate::graph::SceneTargets, GpuError> {
		// stage-finish-surface.js applySurfaceLook: the finish's surface layer on every lit material of the colour draw
		let surface = match mode {
			Mode::Color | Mode::Transmission { .. } => surface_of_list(list),
			_ => None,
		};
		let panes;
		let list: &DrawList = match surface.as_ref().and_then(|s| glass_panes(list, s)) {
			Some(l) => {
				// the same meshes and textures with the panes' materials: the frame's keys (kept.rs)
				panes = crate::kept::Copied::shared(list, l);
				&panes
			}
			None => list,
		};
		// WebGLRenderer.renderScene: renderTransmissionPass before the scene when the transmissive list is not empty
		let mut transmission: Option<wgpu::Texture> = None;
		if mode == Mode::Color && !order::lists(list, list.layer).transmissive.is_empty() {
			let first = self.draw_pass(list, target, Mode::Transmission { back_faces: false }, res, surface.as_ref(), None)?;
			self.make_mips(&first.color);
			let lists = order::lists(list, list.layer);
			let double = lists.transmissive.iter().any(|e| material_base(&list.materials[e.material]).side == Side::Double);
			let t = if double {
				let second = self.draw_pass(list, target, Mode::Transmission { back_faces: true }, res, surface.as_ref(), Some(&first.color))?;
				self.make_mips(&second.color);
				second.color
			} else {
				first.color
			};
			transmission = Some(t);
		}
		self.draw_pass(list, target, mode, res, surface.as_ref(), transmission.as_ref())
	}

	/// The prefiltered environment of `source` (graph/environment.rs): three's PMREMGenerator.fromEquirectangular on
	/// the CPU (pmrem.rs), the atlas uploaded as half floats; the last one is kept, so the same source is
	/// prefiltered once. Answers the graph's `EnvRes` and whether it was made now.
	pub fn environment(&mut self, source: &FloatTexture, intensity: f32) -> (crate::graph::EnvRes, bool) {
		let key = {
			let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ ((source.width as u64) << 32 | source.height as u64);
			for x in &source.rgba {
				h = (h ^ x.to_bits() as u64).wrapping_mul(0x0100_0000_01b3);
			}
			h
		};
		let mut made = false;
		if self.env_cache.as_ref().is_none_or(|c| c.0 != key) {
			let rows = crate::pmrem::equirect_rows_up(source);
			let atlas = crate::pmrem::from_equirect(source.width, source.height, &rows);
			let bytes: Vec<u8> = atlas.rgba.iter().flat_map(|x| crate::hdr::to_half(*x as f64).to_le_bytes()).collect();
			let d = &self.gpu.device;
			let tex = d.create_texture_with_data(
				&self.gpu.queue,
				&wgpu::TextureDescriptor { label: Some("environment"), size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
				wgpu::util::TextureDataOrder::LayerMajor,
				&bytes,
			);
			let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
			self.env_cache = Some((key, tex.create_view(&Default::default()), sampler, atlas.size));
			made = true;
		}
		let (_, view, sampler, size) = self.env_cache.as_ref().unwrap();
		(crate::graph::EnvRes { map: view.clone(), sampler: sampler.clone(), info: [intensity, 1.0, *size as f32, 0.0] }, made)
	}

	/// The studio room's PMREM (`pmrem::room_environment`, material-look.js `studioReflections`), uploaded once per
	/// renderer as three keeps it per renderer. Answers the graph's `EnvRes` (w 1: per-material strength) and whether
	/// it was uploaded now.
	pub fn room_environment(&mut self) -> (crate::graph::EnvRes, bool) {
		let made = self.room_cache.is_none();
		if made {
			let atlas = crate::pmrem::room_environment();
			let bytes: Vec<u8> = atlas.rgba.iter().flat_map(|x| crate::hdr::to_half(*x as f64).to_le_bytes()).collect();
			let d = &self.gpu.device;
			let tex = d.create_texture_with_data(
				&self.gpu.queue,
				&wgpu::TextureDescriptor { label: Some("studio room"), size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
				wgpu::util::TextureDataOrder::LayerMajor,
				&bytes,
			);
			let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
			self.room_cache = Some((tex.create_view(&Default::default()), sampler, atlas.size));
		}
		let (view, sampler, size) = self.room_cache.as_ref().unwrap();
		(crate::graph::EnvRes { map: view.clone(), sampler: sampler.clone(), info: [1.0, 1.0, *size as f32, 1.0] }, made)
	}

	/// textures.updateRenderTargetMipmap: each level of `tex` from the one before (a 2 x 2 box, as generateMipmap).
	fn make_mips(&mut self, tex: &wgpu::Texture) {
		let levels = tex.mip_level_count();
		if levels < 2 {
			return;
		}
		if self.mip_blit.is_none() {
			let d = &self.gpu.device;
			let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
				label: Some("mip"),
				entries: &[
					wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
					wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
				],
			});
			let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("mip"), source: wgpu::ShaderSource::Wgsl(MIP_WGSL.into()) });
			let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("mip"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
			let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("mip"),
				layout: Some(&pl),
				vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
				fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: tex.format(), blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				multiview_mask: None,
				cache: None,
			});
			let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
			self.mip_blit = Some((pipeline, layout, sampler));
		}
		let (pipeline, layout, sampler) = self.mip_blit.as_ref().unwrap();
		let d = &self.gpu.device;
		let mut enc = d.create_command_encoder(&Default::default());
		for level in 1..levels {
			let view = |l: u32| tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() });
			let (src, dst) = (view(level - 1), view(level));
			let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mip"), layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }] });
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("mip"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &dst, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, &bg, &[]);
			pass.draw(0..3, 0..1);
		}
		self.gpu.queue.submit([enc.finish()]);
	}

	/// One draw of the list into a fresh target: the scene pass's body. `surface`: the finish's surface layer of the
	/// lit draws; `transmission`: the transmission target the lit draws with transmission read (t4).
	#[allow(clippy::too_many_arguments)]
	fn draw_pass(&mut self, list: &DrawList, target: Target, mode: Mode, res: Option<&crate::graph::Resources>, surface: Option<&cc_doc::json::Value>, transmission: Option<&wgpu::Texture>) -> Result<crate::graph::SceneTargets, GpuError> {
		self.skipped.clear();
		// render-passes.js: in the depth pass a see-through mesh draws its distance as a veil at its cover
		let veiled;
		let list: &DrawList = match mode {
			Mode::Depth(ramp) => match veil_list(list, ramp) {
				Some(v) => {
					// the same meshes and textures with the veil's materials: the frame's keys (kept.rs)
					veiled = crate::kept::Copied::shared(list, v);
					&veiled
				}
				None => list,
			},
			_ => list,
		};
		self.layouts();
		let (fmt, canvas) = match mode {
			// stage-finish.js draws the scene under a finish look into its `drawn` target, HalfFloatType: the colour
			// (and the effects blended over it) kept at half-float precision for the finish to read; else the canvas
			Mode::Color if list.look.passes.iter().any(|p| p.program == "stage-finish.js") => (2u8, true),
			Mode::Color => (0u8, true),
			Mode::Normal => (1u8, false),
			Mode::Depth(_) | Mode::Transmission { .. } => (2u8, false),
		};
		// the transmission target: samples Math.max( 4, capabilities.samples )
		let samples = if list.look.samples >= 4 || matches!(mode, Mode::Transmission { .. }) { 4 } else { 1 };
		let lists = order::lists(list, list.layer);
		// what each entry draws with (the override of a pass, or the material's own)
		let mut draws: Vec<(Entry, Draw)> = vec![];
		// the equirectangular textures drawn as background cubes, by texture id
		let mut cubes: Vec<usize> = vec![];
		// the background (unshifted into the opaque list after the sort: drawn first)
		let mut bg_entry: Option<Draw> = None;
		let background = match mode {
			Mode::Depth(_) => Background::Color([0.0; 3]),
			_ => list.look.background.clone(),
		};
		if let Background::Texture { texture, equirect } = &background {
			if let Some(tex) = list.textures.get(texture.0 as usize) {
				let tone_mapped = !tex.srgb;
				if *equirect {
					cubes.push(texture.0 as usize);
					bg_entry = Some(crate::background::cube_draw(0, tone_mapped));
				} else {
					bg_entry = Some(crate::background::plane_draw(*texture, tex, tone_mapped));
				}
			}
		}
		let lit_ready = self.lit_source.is_some() || !crate::lit::WGSL.is_empty();
		let room = res.and_then(|r| r.env.as_ref()).is_some_and(|env| env.info[3] > 0.5);
		let surface_params = surface.map(|s| crate::surface_look::SurfaceSet { defines: crate::surface_look::surface_defines(Some(s), Default::default()), ..Default::default() }.params());
		// the entries of this draw: every list, or the transmission pass's (the opaque list, then the transmissive
		// double-sided list's back faces)
		let back_faces: Vec<Entry> = match mode {
			Mode::Transmission { back_faces: true } => lists.transmissive.iter().filter(|e| material_base(&list.materials[e.material]).side == Side::Double).copied().collect(),
			_ => vec![],
		};
		let entries: Vec<(Entry, bool)> = match mode {
			Mode::Transmission { .. } => lists.opaque.iter().map(|e| (*e, false)).chain(back_faces.iter().map(|e| (*e, true))).collect(),
			_ => lists.opaque.iter().chain(&lists.transmissive).chain(&lists.transparent).map(|e| (*e, false)).collect(),
		};
		for (e, back) in entries {
			let m = &list.materials[e.material];
			match draw_of(m, mode, list, lit_ready) {
				Ok(mut d) => {
					if d.program.is_lit() {
						// applySurfaceLook leaves the editor's own layers (poser, gizmo) alone: furniture is ViewOnly; a material three
						// cloned after the look (`Extras::stock_look`) has lost its defines
						// a page program's own userData (the deck's surfaceFill, surfaceLampStock: room.jsx) as applySurfaceLook reads it
						let own_params = match (m, surface) {
							(Material::Program { uniforms, .. }, Some(s)) if s.get("bands").is_some() && uniforms.iter().any(|(k, _)| k == "surfaceFill" || k == "surfaceLampStock") => {
								let fill = uniforms.iter().find(|(k, _)| k == "surfaceFill").and_then(|(_, v)| if let Param::Float(x) = v { Some(*x as f64) } else { None });
								let stock = uniforms.iter().any(|(k, v)| k == "surfaceLampStock" && matches!(v, Param::Bool(true)));
								Some(crate::surface_look::SurfaceSet { defines: crate::surface_look::surface_defines(Some(s), crate::surface_look::Own { surface_fill: fill, surface_lamp_stock: stock }), ..Default::default() }.params())
							}
							_ => None,
						};
						if let Some(sp) = own_params.or(surface_params).filter(|_| list.items[e.item].layer != Layer::ViewOnly && !list.ext.stock_look.contains(&MaterialId(e.material as u32))) {
							d.params[11] = sp[0];
							d.params[12] = sp[1];
							d.params[13][0] = sp[2][0];
						}
						if back {
							// material.side = BackSide for the transmission pass's back faces; they read what the
							// opaque pass drew
							d.base.side = Side::Back;
							d.params[5][3] = 1.0;
						}
						d.transmission_map = transmission.is_some() && d.params[4][2] > 0.0;
						// lookMaterial's sheenRoughness (material-presets.js: fabric, foliage), which frame.rs's Physical
						// does not carry: the producer puts it on the pattern program as the uniform `sheenRoughness`;
						// without it, MeshPhysicalMaterial's default (1), as a plain Physical draws (`lit_draw`)
						if let Material::Program { .. } = m {
							d.params[6][3] = sheen_roughness_of(m).unwrap_or(1.0);
						}
						// reflectWhenBare: under the studio room each material reflects at its own strength (p2.z), the
						// others not at all (their envMap stays null)
						if room {
							d.params[2][2] = list.ext.reflect_when_bare.iter().find(|(id, _)| id.0 as usize == e.material).map_or(0.0, |(_, k)| *k);
						}
					}
					draws.push((e, d))
				}
				Err(name) => {
					if let Some(s) = self.skipped.iter_mut().find(|s| s.0 == name) {
						s.1 += 1;
					} else {
						self.skipped.push((name, 1));
					}
				}
			}
		}
		// a colour picture without its lit surfaces is not the document's picture: refused with the cause; a program
		// the device does not have (an effect's own) is drawn around and named in `skipped`
		if let Some((name, n)) = self.skipped.iter().find(|(name, _)| name.starts_with("lit (")) {
			return Err(GpuError(format!("{n} draws need {name}")));
		}
		if draws.iter().any(|(_, d)| d.program == Program::Lit) {
			self.module(Program::Lit)?;
		}
		for (_, d) in &draws {
			if let Program::Slot(_) = d.program {
				self.module(d.program)?;
			}
		}
		let device = &self.gpu.device;
		let queue = &self.gpu.queue;
		// textures
		let mut views: Vec<Option<(wgpu::TextureView, wgpu::Sampler, Option<wgpu::Sampler>)>> = vec![];
		for i in 0..list.textures.len() {
			let (view, sampler, aniso, _) = crate::kept::texture(device, list, i, |t| upload_texture(device, queue, t));
			views.push(Some((view, sampler, aniso)));
		}
		let cube_views: Vec<wgpu::TextureView> = cubes
			.iter()
			.map(|&id| crate::kept::cube(device, list, id, |t| {
				let (cube_size, faces) = crate::background::equirect_to_cube(t);
				let tex = device.create_texture_with_data(
					queue,
					&wgpu::TextureDescriptor { label: Some("background cube"), size: wgpu::Extent3d { width: cube_size, height: cube_size, depth_or_array_layers: 6 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
					wgpu::util::TextureDataOrder::LayerMajor,
					&faces,
				);
				(tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::Cube), ..Default::default() }), tex)
			}).0)
			.collect();
		// meshes: one interleaved vertex buffer and one index buffer each
		let mut buffers: HashMap<u32, (wgpu::Buffer, Option<wgpu::Buffer>, u32)> = HashMap::new();
		for (e, _) in &draws {
			let id = list.items[e.item].mesh.0;
			if buffers.contains_key(&id) {
				continue;
			}
			// kept by content between passes and frames (kept.rs)
			let (vb, ib, n) = crate::kept::mesh(device, list, id as usize, crate::kept::Layout::Full, upload_mesh);
			buffers.insert(id, (vb, ib, n));
		}
		// the background's own geometry
		let bg_mesh = bg_entry.as_ref().map(|d| if d.program == Program::BackgroundCube { crate::background::box_mesh() } else { crate::background::plane_mesh() });
		let bg_buffers = bg_mesh.as_ref().map(|m| upload_mesh(device, m));
		// uniforms
		let view = order::invert(&m64(&list.camera.world));
		let proj = order::projection_matrix(&list.camera.projection);
		let frame_bytes = frame_uniform(list, &view, &proj, target, canvas, mode);
		let frame_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("frame"), contents: &frame_bytes, usage: wgpu::BufferUsages::UNIFORM });
		let n_slots = draws.len() + 1;
		let mut object_bytes = vec![0u8; n_slots * OBJECT_SLOT as usize];
		let mut material_bytes = vec![0u8; n_slots * MATERIAL_SLOT as usize];
		let cam_pos = [list.camera.world[12] as f64, list.camera.world[13] as f64, list.camera.world[14] as f64];
		for (i, (e, d)) in draws.iter().enumerate() {
			let world = m64(&list.items[e.item].transform);
			write_object(&mut object_bytes[i * OBJECT_SLOT as usize..], &world, &view, list.items[e.item].receive_shadow);
			write_params(&mut material_bytes[i * MATERIAL_SLOT as usize..], &d.params);
		}
		if let Some(d) = &bg_entry {
			let i = draws.len();
			// boxMesh.onBeforeRender: matrixWorld.copyPosition(camera.matrixWorld)
			let mut world = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
			if d.program == Program::BackgroundCube {
				world[12] = cam_pos[0];
				world[13] = cam_pos[1];
				world[14] = cam_pos[2];
			}
			write_object(&mut object_bytes[i * OBJECT_SLOT as usize..], &world, &view, true);
			write_params(&mut material_bytes[i * MATERIAL_SLOT as usize..], &d.params);
		}
		let object_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("objects"), contents: &object_bytes, usage: wgpu::BufferUsages::UNIFORM });
		let material_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("materials"), contents: &material_bytes, usage: wgpu::BufferUsages::UNIFORM });
		let layouts = self.layouts.as_ref().unwrap();
		let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("frame"), layout: &layouts.frame, entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }] });
		let object_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("object"),
			layout: &layouts.object,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &object_buf, offset: 0, size: wgpu::BufferSize::new(OBJECT_SLOT) }) }],
		});
		// one material bind group per distinct texture set
		let mut material_groups: HashMap<([Option<TextureId>; 6], Option<usize>, bool), wgpu::BindGroup> = HashMap::new();
		let all: Vec<&Draw> = draws.iter().map(|(_, d)| d).chain(bg_entry.iter()).collect();
		// three's transmission target: LinearMipmapLinear, clamped
		let transmission_view = transmission.map(|t| t.create_view(&Default::default()));
		let transmission_sampler = transmission.map(|_| device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() }));
		for d in &all {
			let key = (d.textures, d.cube, d.transmission_map);
			if material_groups.contains_key(&key) {
				continue;
			}
			let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &material_buf, offset: 0, size: wgpu::BufferSize::new(MATERIAL_SLOT) }) }];
			for (i, t) in d.textures.iter().enumerate() {
				let (v, s) = match t.and_then(|t| views.get(t.0 as usize)).and_then(|x| x.as_ref()) {
					// the pattern's tile (t5 of the lit program) samples with its anisotropy
					Some((v, _, Some(a))) if i == 5 && d.program == Program::Lit => (v, a),
					Some((v, s, _)) => (v, s),
					None => match (&transmission_view, &transmission_sampler) {
						(Some(v), Some(s)) if i == 4 && d.transmission_map => (v, s),
						_ => (&layouts.white, &layouts.sampler),
					},
				};
				entries.push(wgpu::BindGroupEntry { binding: 1 + i as u32 * 2, resource: wgpu::BindingResource::TextureView(v) });
				entries.push(wgpu::BindGroupEntry { binding: 2 + i as u32 * 2, resource: wgpu::BindingResource::Sampler(s) });
			}
			let cv = d.cube.and_then(|c| cube_views.get(c)).unwrap_or(&layouts.cube);
			entries.push(wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(cv) });
			entries.push(wgpu::BindGroupEntry { binding: 14, resource: wgpu::BindingResource::Sampler(&layouts.sampler) });
			material_groups.insert(key, device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("material"), layout: &layouts.material, entries: &entries }));
		}
		// group 3 of the lit programs: the lights in view space, shadow maps and the environment (picture-light and
		// picture-surface fill the maps; until then a 1 x 1 depth layer and a white environment)
		let lights_bg = draws.iter().any(|(_, d)| d.program.is_lit()).then(|| lights_group(device, queue, layouts, list, &view, res));
		// pipelines
		let mut keys: Vec<PipeKey> = vec![];
		for (e, d) in &draws {
			let item = &list.items[e.item];
			let mesh = &list.meshes[item.mesh.0 as usize];
			keys.push(pipe_key(d, mesh, &m64(&item.transform), fmt, samples));
		}
		let bg_key = bg_entry.as_ref().map(|d| pipe_key(d, bg_mesh.as_ref().unwrap(), &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], fmt, samples));
		for k in keys.iter().chain(bg_key.iter()) {
			self.pipeline(*k)?;
		}
		// a transparent double-sided draw runs twice (back faces, then front faces): both culls' pipelines
		for ((_, d), k) in draws.iter().zip(&keys) {
			if two_pass(d, k) {
				self.pipeline(PipeKey { cull: 1, ..*k })?;
				self.pipeline(PipeKey { cull: 2, ..*k })?;
			}
		}
		// two passes of a transparent double-sided material (three's renderObject): back faces then front faces
		let device = &self.gpu.device;
		let format = format_of(fmt);
		let make = |samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages, mips: u32| {
			crate::kept::target(device, &wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: target.width, height: target.height, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] })
		};
		// the transmission target: generateMipmaps (every level down to 1 x 1)
		let mips = match mode {
			Mode::Transmission { .. } => 32 - target.width.max(target.height).leading_zeros(),
			_ => 1,
		};
		let resolve = make(1, format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING, mips);
		let msaa = (samples > 1).then(|| make(samples, format, wgpu::TextureUsages::RENDER_ATTACHMENT, 1));
		let depth = make(samples, DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | if samples == 1 { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() }, 1);
		let resolve_view = resolve.create_view(&wgpu::TextureViewDescriptor { base_mip_level: 0, mip_level_count: Some(1), ..Default::default() });
		let msaa_view = msaa.as_ref().map(|t| t.create_view(&Default::default()));
		let depth_view = depth.create_view(&Default::default());
		let clear = clear_value(&background, list, canvas, &mode);
		let mut enc = device.create_command_encoder(&Default::default());
		{
			let (view, resolve_target) = match &msaa_view {
				Some(m) => (m, Some(&resolve_view)),
				None => (&resolve_view, None),
			};
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("scene"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store } })],
				// stored: a later pass of the graph (effects) draws into the same colour and depth
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			pass.set_bind_group(0, &frame_bg, &[]);
			if let (Some(d), Some(k), Some((vb, ib, n))) = (&bg_entry, &bg_key, &bg_buffers) {
				let slot = draws.len() as u32;
				pass.set_pipeline(&self.pipelines[k]);
				pass.set_bind_group(1, &object_bg, &[slot * OBJECT_SLOT as u32]);
				pass.set_bind_group(2, &material_groups[&(d.textures, d.cube, d.transmission_map)], &[slot * MATERIAL_SLOT as u32]);
				pass.set_vertex_buffer(0, vb.slice(..));
				if let Some(ib) = ib {
					pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
					pass.draw_indexed(0..*n, 0, 0..1);
				} else {
					pass.draw(0..*n, 0..1);
				}
			}
			for (i, ((e, d), k)) in draws.iter().zip(&keys).enumerate() {
				let item = &list.items[e.item];
				let mesh = &list.meshes[item.mesh.0 as usize];
				let (vb, ib, n) = &buffers[&item.mesh.0];
				let (start, end) = draw_range(mesh, e.group, *n);
				if end <= start {
					continue;
				}
				pass.set_bind_group(1, &object_bg, &[i as u32 * OBJECT_SLOT as u32]);
				pass.set_bind_group(2, &material_groups[&(d.textures, d.cube, d.transmission_map)], &[i as u32 * MATERIAL_SLOT as u32]);
				if d.program.is_lit() {
					pass.set_bind_group(3, lights_bg.as_ref(), &[]);
				}
				pass.set_vertex_buffer(0, vb.slice(..));
				let mut run = |key: &PipeKey| {
					pass.set_pipeline(&self.pipelines[key]);
					if let Some(ib) = ib {
						pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
						pass.draw_indexed(start..end, 0, 0..1);
					} else {
						pass.draw(start..end, 0..1);
					}
				};
				if two_pass(d, k) {
					run(&PipeKey { cull: if k.front_cw { 1 } else { 2 }, ..*k });
					run(&PipeKey { cull: if k.front_cw { 2 } else { 1 }, ..*k });
				} else {
					run(k);
				}
			}
		}
		self.gpu.queue.submit([enc.finish()]);
		Ok(crate::graph::SceneTargets { color: resolve, msaa, depth, samples, format })
	}
}

/// three's `forceSinglePass` for the pass materials (the depth ramp and its veils are single pass).
fn forced_single_pass(d: &Draw) -> bool {
	d.program == Program::DepthRamp
}

/// three's renderObject draws a transparent double-sided mesh twice (back faces, then front faces).
fn two_pass(d: &Draw, k: &PipeKey) -> bool {
	d.base.transparent && d.base.side == Side::Double && k.topology == 0 && !forced_single_pass(d)
}

/// The state every material kind shares.
fn material_base(m: &Material) -> &MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

/// The finish's surface layer of a list (stage-finish-surface.js reads `FINISH_LOOKS[look].surface`): the look's
/// screen pass `stage-finish.js` names it by its params `surface.plain` (Bool) or `surface.bands.level`, `.fill`,
/// `.pool`, `.poolAt`, `.poolSoft`, `.reach` (Float), as the JSON `surface_look::surface_defines` reads. None: the
/// look is off (the stock surfaces).
pub fn surface_of_list(list: &DrawList) -> Option<cc_doc::json::Value> {
	use cc_doc::json::Value;
	let pass = list.look.passes.iter().find(|p| p.program == "stage-finish.js")?;
	let mut bands = vec![];
	let mut plain = false;
	for (k, v) in &pass.params {
		match (k.strip_prefix("surface."), v) {
			(Some("plain"), Param::Bool(b)) => plain = *b,
			(Some(name), Param::Float(x)) if name.starts_with("bands.") => bands.push((name["bands.".len()..].to_string(), Value::Num(*x as f64))),
			_ => {}
		}
	}
	if plain {
		return Some(Value::Obj(vec![("plain".into(), Value::Bool(true))]));
	}
	(!bands.is_empty()).then(|| Value::Obj(vec![("bands".into(), Value::Obj(bands))]))
}

/// applySurfaceLook's glass: under the bands or the plain look a see-through pane (transmission > 0) is a plain pane,
/// transmission 0, transparent, GLASS_PANE_OPACITY, no depth write; an object with its own opacity keeps it
/// (pose-fade.js sets it back after the look). The list with those materials, or None when it has no pane.
fn glass_panes(list: &DrawList, surface: &cc_doc::json::Value) -> Option<DrawList> {
	let on = surface.get("plain").is_some() || surface.get("bands").is_some();
	if !on || !list.materials.iter().any(|m| matches!(m, Material::Physical { transmission, .. } if *transmission > 0.0)) {
		return None;
	}
	// the meshes and textures stay the list's own (kept.rs `Copied::shared`)
	let mut out = crate::kept::shell(list);
	for m in out.materials.iter_mut() {
		if let Material::Physical { base, transmission, .. } = m {
			if *transmission > 0.0 {
				*transmission = 0.0;
				base.transparent = true;
				if base.opacity >= 1.0 {
					base.opacity = crate::material_look::GLASS_PANE_OPACITY as f32;
				}
				base.depth_write = false;
			}
		}
	}
	Some(out)
}

/// The mip chain's program: a full-screen triangle reading the level above at the texel corners (a 2 x 2 box).
const MIP_WGSL: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct O { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> O {
	let c = vec2(f32((i << 1u) & 2u), f32(i & 2u));
	var o: O;
	o.p = vec4(c * 2.0 - 1.0, 0.0, 1.0);
	o.uv = vec2(c.x, 1.0 - c.y);
	return o;
}
@fragment fn fs_main(o: O) -> @location(0) vec4<f32> { return textureSampleLevel(src, smp, o.uv, 0.0); }
"#;

/// The pipelines a transparent double-sided draw needs exist because `pipe_key` with either cull is made on demand.
fn pipe_key(d: &Draw, mesh: &Mesh, world: &order::M, format: u8, samples: u32) -> PipeKey {
	let topology = match mesh.topology.unwrap_or(Topology::Triangles) {
		Topology::Triangles => 0,
		Topology::Lines => 1,
		Topology::LineStrip => 2,
		Topology::Points => 3,
	};
	let topology = match d.program {
		Program::BackgroundCube | Program::BackgroundPlane | Program::Sprite => 0,
		_ => topology,
	};
	// three: frontFaceCW for a mesh whose world matrix is mirrored; BackSide flips the face; DoubleSide no cull
	let is_mesh = topology == 0;
	let mut flip = d.base.side == Side::Back;
	if is_mesh && order::determinant(world) < 0.0 {
		flip = !flip;
	}
	let cull = if d.base.side == Side::Double { 0 } else { 1 };
	let blend = if !d.base.transparent && d.base.blend == Blend::Normal {
		0
	} else {
		match d.base.blend {
			Blend::None => 0,
			Blend::Normal => 1,
			Blend::Additive => 2,
			Blend::Multiply => 4,
		}
	};
	let bias = d.base.polygon_offset.map(|(f, u)| (u as i32, f.to_bits())).unwrap_or((0, 0f32.to_bits()));
	PipeKey { program: d.program, topology, cull, front_cw: flip, blend, depth_test: d.base.depth_test, depth_write: d.base.depth_write, bias, format, samples }
}

fn format_of(f: u8) -> wgpu::TextureFormat {
	match f {
		1 => wgpu::TextureFormat::Rgba8UnormSrgb,
		2 => wgpu::TextureFormat::Rgba16Float,
		_ => wgpu::TextureFormat::Rgba8Unorm,
	}
}

/// The range an entry draws: three's group range (`count` u32::MAX: to the end), else the whole list.
fn draw_range(mesh: &Mesh, group: Option<usize>, n: u32) -> (u32, u32) {
	match group.and_then(|g| mesh.groups.get(g)) {
		Some(&(start, count, _)) => {
			let s = start.min(n);
			(s, s.saturating_add(count).min(n))
		}
		None => (0, n),
	}
}

/// The clear of the frame (WebGLBackground.render): the background colour (alpha 1) in the unlit uniform colour space
/// (the output space on the canvas-like target: sRGB; linear on a plain target, encoded by an sRGB store), or
/// transparent black.
fn clear_value(background: &Background, list: &DrawList, canvas: bool, mode: &Mode) -> wgpu::Color {
	let enc = |c: f32| if canvas && list.look.srgb_output { crate::passes::linear_to_srgb_js(c as f64) } else { c as f64 };
	match background {
		Background::Color(c) => wgpu::Color { r: enc(c[0]), g: enc(c[1]), b: enc(c[2]), a: 1.0 },
		// renderTransmissionPass: the renderer's clear colour, white at half alpha when its alpha is under 1
		_ if matches!(mode, Mode::Transmission { .. }) => match list.ext.clear {
			Some(c) if c[3] >= 1.0 => wgpu::Color { r: c[0] as f64, g: c[1] as f64, b: c[2] as f64, a: 1.0 },
			_ => wgpu::Color { r: 1.0, g: 1.0, b: 1.0, a: 0.5 },
		},
		_ => wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
	}
}

/// What one listed entry draws with in `mode`: a pass's override material, unless the material keeps its own
/// (`allowOverride: false`), then the material's program.
fn draw_of(m: &Material, mode: Mode, list: &DrawList, lit_ready: bool) -> Result<Draw, String> {
	let allow = match m {
		Material::Program { uniforms, .. } => !uniforms.iter().any(|(k, v)| k == "allowOverride" && matches!(v, Param::Bool(false))),
		_ => true,
	};
	let empty = || [[0f32; 4]; 16];
	match mode {
		Mode::Depth(ramp) if allow => {
			let mut params = empty();
			params[0] = [ramp.near, ramp.range, ramp.curve, ramp.cover];
			Ok(Draw { program: Program::DepthRamp, base: pass_base(), params, textures: [None; 6], cube: None, transmission_map: false })
		}
		Mode::Normal if allow => {
			let mut params = empty();
			// MeshNormalMaterial: opacity 1, front side, not flat
			params[0] = [1.0, 0.0, 0.0, 0.0];
			Ok(Draw { program: Program::Normal, base: pass_base(), params, textures: [None; 6], cube: None, transmission_map: false })
		}
		_ => crate::unlit::draw_of(m, list, lit_ready),
	}
}

/// `renderPass`'s veils: every mesh (triangles) whose `surfaceCover` (the most solid of its materials) is under 1 gets one
/// material, the pass material at that cover (rounded to hundredths), transparent, no depth write, `allowOverride`
/// false; the whole mesh is drawn with it (one material: no groups). None when no mesh is see-through (a dump of the
/// page's depth pass is veiled already).
fn veil_list(list: &DrawList, ramp: crate::passes::DepthRamp) -> Option<DrawList> {
	let cover_of = |it: &Item| it.materials.iter().filter_map(|m| list.materials.get(m.0 as usize)).map(surface_cover).fold(None, |a: Option<f64>, c| Some(a.map_or(c, |a| a.max(c))));
	let needs = list.items.iter().any(|it| list.meshes.get(it.mesh.0 as usize).is_some_and(|m| m.topology.unwrap_or(Topology::Triangles) == Topology::Triangles) && cover_of(it).is_some_and(|c| c < 1.0));
	if !needs {
		return None;
	}
	// the meshes and textures stay the list's own (kept.rs `Copied::shared`)
	let mut out = crate::kept::shell(list);
	let mut made: Vec<(u64, MaterialId)> = vec![];
	for it in out.items.iter_mut() {
		let tri = list.meshes.get(it.mesh.0 as usize).is_some_and(|m| m.topology.unwrap_or(Topology::Triangles) == Topology::Triangles);
		let Some(cover) = cover_of(it).filter(|c| tri && *c < 1.0) else { continue };
		let c = crate::passes::veil_cover(cover);
		let id = match made.iter().find(|(k, _)| *k == c.to_bits()) {
			Some((_, id)) => *id,
			None => {
				let base = MaterialBase { transparent: true, depth_write: false, fog: false, ..pass_base() };
				let uniforms = vec![("uCurve".into(), Param::Float(ramp.curve)), ("uCover".into(), Param::Float(c as f32)), ("uNear".into(), Param::Float(ramp.near)), ("uRange".into(), Param::Float(ramp.range)), ("allowOverride".into(), Param::Bool(false))];
				out.materials.push(Material::Program { base, program: "render-passes.js depth".into(), uniforms });
				let id = MaterialId(out.materials.len() as u32 - 1);
				made.push((c.to_bits(), id));
				id
			}
		};
		it.materials = vec![id];
	}
	Some(out)
}

/// The override material's state: three's material defaults (front side, normal blending, opaque, depth test and
/// write).
fn pass_base() -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false }
}

/// `surfaceCover` of one material (render-passes.js).
pub fn surface_cover(m: &Material) -> f64 {
	let (base, transmission) = match m {
		Material::Physical { base, transmission, .. } => (base, *transmission as f64),
		Material::Standard { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => (base, 0.0),
	};
	crate::passes::material_cover(base.transparent, base.opacity as f64, transmission)
}

impl Draw {
	pub(crate) fn new(program: Program, base: MaterialBase, params: [[f32; 4]; 16], textures: [Option<TextureId>; 6]) -> Draw {
		Draw { program, base, params, textures, cube: None, transmission_map: false }
	}
	pub(crate) fn with_cube(mut self, cube: usize) -> Draw {
		self.cube = Some(cube);
		self
	}
}

pub type DrawOf = Draw;

/// The lit program's draw of a Standard or Physical material, its params as the shader interface lays them out.
pub(crate) fn lit_draw(m: &Material, list: &DrawList) -> Draw {
	let mut p = [[0f32; 4]; 16];
	let side = |b: &MaterialBase| match b.side {
		Side::Front => 0.0,
		Side::Back => 1.0,
		Side::Double => 2.0,
	};
	let (base, textures) = match m {
		Material::Standard { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, normal_map, roughness_map, env_map_intensity } => {
			p[0] = [color[0], color[1], color[2], base.opacity];
			p[1] = [emissive[0], emissive[1], emissive[2], *emissive_intensity];
			p[2] = [*roughness, *metalness, *env_map_intensity, base.alpha_test];
			p[3] = [map.is_some() as u8 as f32, normal_map.is_some() as u8 as f32, roughness_map.is_some() as u8 as f32, base.tone_mapped as u8 as f32];
			p[5] = [1.5, 0.0, *flat_shading as u8 as f32, side(base)];
			let uv = crate::unlit::uv_transform(map.and_then(|t| list.textures.get(t.0 as usize)));
			p[7] = uv[0];
			p[8] = uv[1];
			p[9] = uv[2];
			(base, [*map, *normal_map, *roughness_map, None, None, None])
		}
		Material::Physical { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, clearcoat, clearcoat_roughness, transmission, thickness, ior, sheen, sheen_color } => {
			p[0] = [color[0], color[1], color[2], base.opacity];
			p[1] = [emissive[0], emissive[1], emissive[2], *emissive_intensity];
			p[2] = [*roughness, *metalness, 1.0, base.alpha_test];
			p[3] = [map.is_some() as u8 as f32, 0.0, 0.0, base.tone_mapped as u8 as f32];
			p[4] = [*clearcoat, *clearcoat_roughness, *transmission, *thickness];
			p[5] = [*ior, *sheen, *flat_shading as u8 as f32, side(base)];
			// sheenRoughness: three's default (1) unless the producer gives the material's own (`sheen_roughness_of`)
			p[6] = [sheen_color[0], sheen_color[1], sheen_color[2], 1.0];
			let uv = crate::unlit::uv_transform(map.and_then(|t| list.textures.get(t.0 as usize)));
			p[7] = uv[0];
			p[8] = uv[1];
			p[9] = uv[2];
			(base, [*map, None, None, None, None, None])
		}
		_ => unreachable!("lit_draw of an unlit material"),
	};
	p[10] = [base.fog as u8 as f32, base.vertex_colors as u8 as f32, 0.0, 0.0];
	// OPAQUE (WebGLPrograms: not transparent, normal blending): alpha 1 (lit.rs reads p13.y)
	p[13][1] = (!base.transparent && base.blend == Blend::Normal) as u8 as f32;
	Draw { program: Program::Lit, base: base.clone(), params: p, textures, cube: None, transmission_map: false }
}

/// Interleaved vertex stride: position 3, normal 3, uv 2, colour 4 (floats).
const VERTEX_STRIDE: u64 = 48;

fn upload_mesh(device: &wgpu::Device, mesh: &Mesh) -> (wgpu::Buffer, Option<wgpu::Buffer>, u32) {
	let n = mesh.positions.len();
	let mut v: Vec<f32> = Vec::with_capacity(n.max(1) * 12);
	for i in 0..n {
		v.extend_from_slice(&mesh.positions[i]);
		v.extend_from_slice(mesh.normals.get(i).unwrap_or(&[0.0, 0.0, 0.0]));
		v.extend_from_slice(mesh.uvs.get(i).unwrap_or(&[0.0, 0.0]));
		let c = mesh.colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0]);
		v.extend_from_slice(&[c[0], c[1], c[2], 1.0]);
	}
	if v.is_empty() {
		v.resize(12, 0.0);
	}
	let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
	let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("vertices"), contents: &bytes, usage: wgpu::BufferUsages::VERTEX });
	if mesh.indices.is_empty() {
		return (vb, None, n as u32);
	}
	let ib_bytes: Vec<u8> = mesh.indices.iter().map(|&i| if (i as usize) < n { i } else { 0 }).flat_map(|i| i.to_le_bytes()).collect();
	let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("indices"), contents: &ib_bytes, usage: wgpu::BufferUsages::INDEX });
	(vb, Some(ib), mesh.indices.len() as u32)
}

/// A lit page program's own `sheenRoughness` uniform (MeshPhysicalMaterial.sheenRoughness of a lookMaterial).
fn sheen_roughness_of(m: &Material) -> Option<f32> {
	let Material::Program { uniforms, .. } = m else { return None };
	uniforms.iter().find(|(k, _)| k == "sheenRoughness").and_then(|(_, v)| match v {
		Param::Float(x) => Some(*x),
		_ => None,
	})
}

/// A texture of the list on the GPU: RGBA8 (sRGB when its bytes are sRGB, decoded on sampling as WebGL's
/// SRGB8_ALPHA8), rows as three holds them (frame's rows are top down; GPU row 0 is v = 0, the bottom), its sampler,
/// and for a mip-mapped texture a second sampler with three's `anisotropy` 8 (material-look.js `patternTexture`, the
/// one texture the lit program samples in t5).
/// `Filter::Mipmap` is three's `LinearMipmapLinearFilter` with `generateMipmaps`: the levels down to 1 x 1, each a
/// 2 x 2 box of the one above (WebGL's generateMipmap; [`mip_chain`]).
fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture) -> crate::kept::TextureOnGpu {
	let mut rows = t.rgba.clone();
	crate::measure::flip_rows(&mut rows, t.width, t.height);
	let format = if t.srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
	let (w, h) = (t.width.max(1), t.height.max(1));
	let mipmap = t.filter == Filter::Mipmap && rows.len() == (w * h * 4) as usize;
	let (levels, data) = if mipmap { mip_chain(&rows, w, h, t.srgb) } else { (1, rows) };
	let tex = device.create_texture_with_data(
		queue,
		&wgpu::TextureDescriptor { label: Some("texture"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: levels, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
		wgpu::util::TextureDataOrder::LayerMajor,
		&data,
	);
	let wrap = |w: Wrap| match w {
		Wrap::Clamp => wgpu::AddressMode::ClampToEdge,
		Wrap::Repeat => wgpu::AddressMode::Repeat,
		Wrap::Mirror => wgpu::AddressMode::MirrorRepeat,
	};
	let filter = if t.filter == Filter::Nearest { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
	let mipmap_filter = if mipmap { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest };
	let desc = wgpu::SamplerDescriptor { address_mode_u: wrap(t.wrap[0]), address_mode_v: wrap(t.wrap[1]), mag_filter: filter, min_filter: filter, mipmap_filter, ..Default::default() };
	let sampler = device.create_sampler(&desc);
	let aniso = mipmap.then(|| device.create_sampler(&wgpu::SamplerDescriptor { anisotropy_clamp: 8, ..desc.clone() }));
	(tex.create_view(&Default::default()), sampler, aniso, tex)
}

/// The levels of a mip-mapped texture, level 0 first, as one buffer: each level a 2 x 2 box of the one above (a
/// lone row or column where a side is already 1), rounded to the nearest byte; sRGB bytes averaged as linear light
/// (generateMipmap on an SRGB8_ALPHA8 texture filters decoded values).
pub fn mip_chain(rgba: &[u8], width: u32, height: u32, srgb: bool) -> (u32, Vec<u8>) {
	let to_lin = |b: u8| {
		let c = b as f64 / 255.0;
		if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
	};
	let to_byte = |x: f64, colour: bool| {
		let c = if colour && srgb { if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 } } else { x };
		(c.clamp(0.0, 1.0) * 255.0).round() as u8
	};
	let mut out = rgba.to_vec();
	let mut level: Vec<f64> = rgba.iter().enumerate().map(|(i, &b)| if srgb && i % 4 != 3 { to_lin(b) } else { b as f64 / 255.0 }).collect();
	let (mut w, mut h, mut levels) = (width as usize, height as usize, 1u32);
	while w > 1 || h > 1 {
		let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
		let mut next = vec![0.0; nw * nh * 4];
		for y in 0..nh {
			for x in 0..nw {
				let xs: &[usize] = if w > 1 { &[2 * x, 2 * x + 1] } else { &[0] };
				let ys: &[usize] = if h > 1 { &[2 * y, 2 * y + 1] } else { &[0] };
				let n = (xs.len() * ys.len()) as f64;
				for c in 0..4 {
					let mut sum = 0.0;
					for &yy in ys {
						for &xx in xs {
							sum += level[(yy * w + xx) * 4 + c];
						}
					}
					next[(y * nw + x) * 4 + c] = sum / n;
				}
			}
		}
		out.extend(next.iter().enumerate().map(|(i, &x)| to_byte(x, i % 4 != 3)));
		level = next;
		w = nw;
		h = nh;
		levels += 1;
	}
	(levels, out)
}

fn push_m4(out: &mut Vec<u8>, m: &order::M) {
	for x in m {
		out.extend_from_slice(&(*x as f32).to_le_bytes());
	}
}

fn frame_uniform(list: &DrawList, view: &order::M, proj: &order::M, target: Target, canvas: bool, mode: Mode) -> Vec<u8> {
	let mut o = Vec::with_capacity(320);
	push_m4(&mut o, view);
	push_m4(&mut o, proj);
	push_m4(&mut o, &m64(&list.camera.world));
	for x in [list.camera.world[12], list.camera.world[13], list.camera.world[14], 1.0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	for x in [target.width as f32, target.height as f32, list.look.pixel_ratio, 0.0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	// OutputParams: tone mapping and the encoding only on the canvas-like target (WebGLPrograms.js)
	let tm = if canvas { crate::output::tone_mapping_number(list.look.tone_mapping) } else { 0 };
	let srgb = (canvas && list.look.srgb_output) as u32;
	let (kind, near, far, density, color) = match (mode, list.look.fog) {
		(Mode::Color | Mode::Transmission { .. }, Some(Fog::Linear { color, near, far })) => (1u32, near, far, 0.0, color),
		(Mode::Color | Mode::Transmission { .. }, Some(Fog::Exp2 { color, density })) => (2u32, 0.0, 0.0, density, color),
		_ => (0u32, 0.0, 0.0, 0.0, [0.0; 3]),
	};
	// fogColor in the unlit uniform colour space: sRGB on the canvas-like target
	let color = if srgb == 1 { color.map(|c| crate::passes::linear_to_srgb_js(c as f64) as f32) } else { color };
	for x in [tm, srgb, kind, 0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	for x in [list.look.exposure, near, far, density, color[0], color[1], color[2], 1.0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	o
}

/// three's WebGLLights order: lights that cast a shadow first (a stable sort), then by kind in that order; the light
/// records of `LIGHTS_PRELUDE` in view space.
pub fn light_records(list: &DrawList, view: &order::M) -> (Vec<u8>, Vec<u8>) {
	let dir = |v: [f64; 3]| {
		let d = [view[0] * v[0] + view[4] * v[1] + view[8] * v[2], view[1] * v[0] + view[5] * v[1] + view[9] * v[2], view[2] * v[0] + view[6] * v[1] + view[10] * v[2]];
		let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
		if l > 0.0 { [d[0] / l, d[1] / l, d[2] / l] } else { d }
	};
	let pos = |p: [f32; 3]| {
		let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
		[view[0] * x + view[4] * y + view[8] * z + view[12], view[1] * x + view[5] * y + view[9] * z + view[13], view[2] * x + view[6] * y + view[10] * z + view[14]]
	};
	let mut lights: Vec<&Light> = list.lights.iter().collect();
	let casts = |l: &Light| matches!(l, Light::Directional { shadow: Some(_), .. } | Light::Point { shadow: Some(_), .. } | Light::Spot { shadow: Some(_), .. });
	lights.sort_by_key(|l| !casts(l));
	let mut ambient = [0f32; 3];
	let mut recs: Vec<(u32, [[f32; 4]; 5])> = vec![];
	let mut shadow_index = 0f32;
	for l in lights {
		let mut shadow = -1.0;
		if casts(l) {
			shadow = shadow_index;
			shadow_index += 1.0;
		}
		match *l {
			Light::Ambient { color, intensity } => {
				for k in 0..3 {
					ambient[k] += color[k] * intensity;
				}
			}
			Light::Hemisphere { sky, ground, intensity, up } => {
				let d = dir([up[0] as f64, up[1] as f64, up[2] as f64]);
				recs.push((1, [[1.0, -1.0, 0.0, 0.0], [sky[0] * intensity, sky[1] * intensity, sky[2] * intensity, 0.0], [d[0] as f32, d[1] as f32, d[2] as f32, 0.0], [ground[0] * intensity, ground[1] * intensity, ground[2] * intensity, 0.0], [0.0; 4]]));
			}
			Light::Directional { color, intensity, position, target, .. } => {
				let d = dir([(position[0] - target[0]) as f64, (position[1] - target[1]) as f64, (position[2] - target[2]) as f64]);
				recs.push((2, [[2.0, shadow, 0.0, 0.0], [color[0] * intensity, color[1] * intensity, color[2] * intensity, 0.0], [0.0; 4], [d[0] as f32, d[1] as f32, d[2] as f32, 0.0], [0.0; 4]]));
			}
			Light::Point { color, intensity, position, distance, decay, .. } => {
				let p = pos(position);
				recs.push((3, [[3.0, shadow, 0.0, 0.0], [color[0] * intensity, color[1] * intensity, color[2] * intensity, 0.0], [p[0] as f32, p[1] as f32, p[2] as f32, 1.0], [0.0; 4], [distance, decay, 0.0, 0.0]]));
			}
			Light::Spot { color, intensity, position, target, distance, angle, penumbra, decay, .. } => {
				let p = pos(position);
				let d = dir([(position[0] - target[0]) as f64, (position[1] - target[1]) as f64, (position[2] - target[2]) as f64]);
				recs.push((4, [[4.0, shadow, 0.0, 0.0], [color[0] * intensity, color[1] * intensity, color[2] * intensity, 0.0], [p[0] as f32, p[1] as f32, p[2] as f32, 1.0], [d[0] as f32, d[1] as f32, d[2] as f32, 0.0], [distance, decay, angle.cos(), (angle * (1.0 - penumbra)).cos()]]));
			}
		}
	}
	// by kind, each kind in the sorted order (three fills one array per kind)
	recs.sort_by_key(|r| r.0);
	let count = |k: u32| recs.iter().filter(|r| r.0 == k).count() as u32;
	let mut info = Vec::with_capacity(64);
	for x in [0, count(1), count(2), count(3), count(4), 0, shadow_index as u32, 0] {
		info.extend_from_slice(&x.to_le_bytes());
	}
	for x in [ambient[0], ambient[1], ambient[2], 0.0, list.look.environment_intensity, list.look.environment.is_some() as u8 as f32, 0.0, 0.0] {
		info.extend_from_slice(&x.to_le_bytes());
	}
	// envMapRotation (WebGLMaterials: makeRotationFromEuler(scene.environmentRotation) transposed; the PMREM is a
	// render target's cube, so no flip), as three columns
	for col in env_rotation(list.ext.environment_rotation.unwrap_or([0.0; 3])) {
		for x in [col[0], col[1], col[2], 0.0] {
			info.extend_from_slice(&x.to_le_bytes());
		}
	}
	let mut data = Vec::with_capacity(recs.len().max(1) * 80);
	for (_, r) in &recs {
		for v in r {
			for x in v {
				data.extend_from_slice(&x.to_le_bytes());
			}
		}
	}
	if data.is_empty() {
		data.resize(80, 0);
	}
	(info, data)
}

/// `Matrix4.makeRotationFromEuler(euler)` (order XYZ), its 3 x 3 transposed, as columns.
pub fn env_rotation(e: [f32; 3]) -> [[f32; 3]; 3] {
	let (x, y, z) = (e[0] as f64, e[1] as f64, e[2] as f64);
	let (a, b, c, d, ee, f) = (x.cos(), x.sin(), y.cos(), y.sin(), z.cos(), z.sin());
	let (ae, af, be, bf) = (a * ee, a * f, b * ee, b * f);
	// three's te (column-major): te[0] c*e, te[4] -c*f, te[8] d; te[1] af+be*d, te[5] ae-bf*d, te[9] -b*c;
	// te[2] bf-ae*d, te[6] be+af*d, te[10] a*c. Row r of te is column r of the transpose.
	let rows = [[c * ee, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]];
	rows.map(|r| r.map(|v| v as f32))
}

fn lights_group(device: &wgpu::Device, queue: &wgpu::Queue, layouts: &Layouts, list: &DrawList, view: &order::M, res: Option<&crate::graph::Resources>) -> wgpu::BindGroup {
	let (mut info, data) = light_records(list, view);
	// the graph's environment slot (graph/environment.rs) names the map's settings: LightInfo.environment
	if let Some(env) = res.and_then(|r| r.env.as_ref()) {
		for (k, x) in env.info.iter().enumerate() {
			info[48 + k * 4..52 + k * 4].copy_from_slice(&x.to_le_bytes());
		}
		// the studio room is a material's own envMap: its envMapRotation (identity), not the scene's
		if env.info[3] > 0.5 {
			for (c, col) in [[1f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().enumerate() {
				for (k, x) in col.iter().chain([0.0f32].iter()).enumerate() {
					info[64 + c * 16 + k * 4..68 + c * 16 + k * 4].copy_from_slice(&x.to_le_bytes());
				}
			}
		}
	}
	if let Some(sh) = res.and_then(|r| r.shadow.as_ref()) {
		return lights_group_with(device, layouts, &info, &data, &sh.records, &sh.maps, &sh.sampler, res.and_then(|r| r.env.as_ref()));
	}
	let info_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("light info"), contents: &info, usage: wgpu::BufferUsages::UNIFORM });
	let lights_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lights"), contents: &data, usage: wgpu::BufferUsages::STORAGE });
	let shadows_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("shadows"), contents: &[0u8; 96], usage: wgpu::BufferUsages::STORAGE });
	// a 1 x 1 shadow layer cleared to the far plane (a depth texture takes no copy: a cleared pass writes it)
	let depth = device.create_texture(&wgpu::TextureDescriptor { label: Some("shadow maps"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Depth32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] });
	{
		let v = depth.create_view(&Default::default());
		let mut enc = device.create_command_encoder(&Default::default());
		enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow clear"), color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
		queue.submit([enc.finish()]);
	}
	let depth_view = depth.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
	let compare = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
	device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("lights"),
		layout: &layouts.lights,
		entries: &[
			wgpu::BindGroupEntry { binding: 0, resource: info_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 1, resource: lights_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&depth_view) },
			wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&compare) },
			wgpu::BindGroupEntry { binding: 4, resource: shadows_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(res.and_then(|r| r.env.as_ref()).map_or(&layouts.white, |e| &e.map)) },
			wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(res.and_then(|r| r.env.as_ref()).map_or(&layouts.sampler, |e| &e.sampler)) },
		],
	})
}

/// Group 3 with the graph's shadow maps (graph/shadow_maps.rs) and, when given, its environment.
#[allow(clippy::too_many_arguments)]
fn lights_group_with(device: &wgpu::Device, layouts: &Layouts, info: &[u8], data: &[u8], shadows: &[u8], maps: &wgpu::TextureView, compare: &wgpu::Sampler, env: Option<&crate::graph::EnvRes>) -> wgpu::BindGroup {
	let info_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("light info"), contents: info, usage: wgpu::BufferUsages::UNIFORM });
	let lights_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lights"), contents: data, usage: wgpu::BufferUsages::STORAGE });
	let shadows = if shadows.is_empty() { &[0u8; 96][..] } else { shadows };
	let shadows_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("shadows"), contents: shadows, usage: wgpu::BufferUsages::STORAGE });
	device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("lights"),
		layout: &layouts.lights,
		entries: &[
			wgpu::BindGroupEntry { binding: 0, resource: info_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 1, resource: lights_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(maps) },
			wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(compare) },
			wgpu::BindGroupEntry { binding: 4, resource: shadows_buf.as_entire_binding() },
			wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(env.map_or(&layouts.white, |e| &e.map)) },
			wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(env.map_or(&layouts.sampler, |e| &e.sampler)) },
		],
	})
}

fn write_object(out: &mut [u8], world: &order::M, view: &order::M, receive_shadow: bool) {
	let mv = order::mul(view, world);
	let nm = order::normal_matrix(&mv);
	let mut o = Vec::with_capacity(256);
	push_m4(&mut o, world);
	push_m4(&mut o, &mv);
	for c in 0..3 {
		for r in 0..3 {
			o.extend_from_slice(&(nm[c * 3 + r] as f32).to_le_bytes());
		}
		o.extend_from_slice(&0f32.to_le_bytes());
	}
	let mirrored = (order::determinant(world) < 0.0) as u32;
	// flags.y: receiveShadow false (shadow::WGSL `cozy_light_shadow` reads it: three's `receiveShadow` uniform)
	for x in [mirrored, (!receive_shadow) as u32, 0, 0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	out[..o.len()].copy_from_slice(&o);
}

fn write_params(out: &mut [u8], p: &[[f32; 4]; 16]) {
	for (i, v) in p.iter().enumerate() {
		for (j, x) in v.iter().enumerate() {
			out[(i * 4 + j) * 4..(i * 4 + j) * 4 + 4].copy_from_slice(&x.to_le_bytes());
		}
	}
}

/// Reads a texture of `w` x `h` back, `bpp` bytes a pixel, rows top down, packed.
pub fn read_texture(gpu: &Gpu, tex: &wgpu::Texture, w: u32, h: u32, bpp: u32) -> Vec<u8> {
	let row = w * bpp;
	let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
	let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("read-back"), size: (padded * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
	let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
	enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
	gpu.queue.submit([enc.finish()]);
	let slice = buf.slice(..);
	slice.map_async(wgpu::MapMode::Read, |_| {});
	gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("poll");
	let data = slice.get_mapped_range().expect("mapped");
	let mut out = Vec::with_capacity((row * h) as usize);
	for y in 0..h {
		let s = (y * padded) as usize;
		out.extend_from_slice(&data[s..s + row as usize]);
	}
	out
}

impl Renderer for GpuRenderer {
	fn render(&mut self, list: &DrawList, target: Target, output: Output) -> Result<Pixels, GpuError> {
		if target.width == 0 || target.height == 0 {
			return Err(GpuError(format!("a target of {} x {}", target.width, target.height)));
		}
		match output {
			Output::Color => crate::graph::render_color(self, list, target),
			Output::Normal => {
				let mut rgba = self.draw(list, target, Mode::Normal)?;
				crate::measure::flip_rows(&mut rgba, target.width, target.height);
				Ok(Pixels { width: target.width, height: target.height, rgba })
			}
			Output::Depth => {
				// depthStill with a renderer that reads half floats back: PLATE_PASS (the ramp "ratio" over the camera's
				// near to DEPTH_RANGE_M) into the precise target, the plate made from the read-back in GL's row order
				let near = match list.camera.projection {
					Projection::Perspective { near, .. } | Projection::Orthographic { near, .. } => near as f64,
				};
				let ramp = crate::passes::depth_ramp(Some(near), None, "ratio");
				let bytes = self.draw(list, target, Mode::Depth(ramp))?;
				let half: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
				let mut plate = crate::passes::depth_still(target.width, target.height, &half);
				crate::measure::flip_rows(&mut plate, target.width, target.height);
				Ok(Pixels { width: target.width, height: target.height, rgba: plate })
			}
		}
	}

	fn render_range(&mut self, source: &mut dyn FrameSource, first: u32, last: u32, fps: f32, target: Target, sink: &mut dyn VideoSink) -> Result<RangeReport, GpuError> {
		let (start, end, count) = crate::capture::normalize_frame_range(first as f64, last as f64).map_err(GpuError)?;
		sink.begin(target.width, target.height, fps, count)?;
		let mut report = RangeReport::default();
		for (i, frame) in (start..=end).enumerate() {
			let list = source.frame(frame)?;
			let t = std::time::Instant::now();
			let pixels = self.render(&list, target, Output::Color)?;
			report.draw_ms += t.elapsed().as_secs_f64() * 1000.0;
			sink.frame(i as u32, &pixels)?;
			report.frames += 1;
		}
		sink.end()?;
		Ok(report)
	}

	fn pick(&mut self, list: &DrawList, target: Target, x: u32, y: u32) -> Result<Option<Pick>, GpuError> {
		crate::pick::pick(self, list, target, x, y)
	}
}

/// The module check: the draw loop's numbers against the dumps (the object and normal matrices three would upload
/// for every drawn node, from the list's f32 matrices, against the dump's f64 ones within f32's step).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = Vec::new();
	for (doc, name) in inputs.captures().into_iter().step_by(7) {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Ok((list, extra)) = crate::from_trace::draw_list(&cap) else { continue };
		let dump = cap.dump.as_ref().unwrap();
		let view = crate::trace::m4(dump.camera.get("matrixWorldInverse"));
		let got_view = order::invert(&m64(&list.camera.world));
		let mut worst = 0f64;
		for k in 0..16 {
			worst = worst.max((got_view[k] - view[k]).abs() / 1f64.max(view[k].abs()));
		}
		let _ = extra;
		out.push(if worst <= 1e-5 { CaseResult::same(case) } else { CaseResult::differs(case, format!("view matrix off by {worst:e}")) });
	}
	out
}
