//! The draw list: the one interface every group codes against (PORT-FULL.md, "The interface file").
//!
//! A producer (cc-view for the viewport and the final picture, cc-shape for thumbnails) fills a [`DrawList`]; a
//! [`Renderer`] (cc-gpu, group picture) draws it to an offscreen target, reads the pixels back, draws a frame range
//! into a [`VideoSink`], or answers which id is under a pixel. Types only: no group changes this file. A group that
//! needs more writes the need into its PORT file; the last lanes extend this file once for all.
//!
//! Conventions, the same as three.js so a port copies numbers without converting them:
//! right-handed, +y up, metres; a [`Mat4`] is column-major (three.js `Matrix4.elements`); colours are linear RGB in
//! 0..1 unless a field says sRGB; angles in radians unless the name ends in `_deg`; a quaternion is `[x, y, z, w]`.

/// Column-major 4 x 4 matrix (`m[col * 4 + row]`), as three.js `Matrix4.elements`.
pub type Mat4 = [f32; 16];
pub type Vec2 = [f32; 2];
pub type Vec3 = [f32; 3];
/// Linear RGB, 0..1.
pub type Rgb = [f32; 3];
/// Linear RGBA, 0..1, alpha not premultiplied.
pub type Rgba = [f32; 4];

/// Index into [`DrawList::meshes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshId(pub u32);
/// Index into [`DrawList::materials`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialId(pub u32);
/// Index into [`DrawList::textures`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(pub u32);
/// What [`Renderer::pick`] answers for an item or overlay. 0 is "nothing"; the producer owns the numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PickId(pub u32);

// ---------------------------------------------------------------------------------------------------------------
// Geometry

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
	Triangles,
	/// Pairs of indices (three.js `LineSegments`).
	Lines,
	/// Consecutive indices (three.js `Line`).
	LineStrip,
	Points,
}

/// One geometry in object space (three.js `BufferGeometry`). Shared by any number of [`Item`]s.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
	pub positions: Vec<Vec3>,
	/// Empty: flat normals from the faces.
	pub normals: Vec<Vec3>,
	/// Empty: no texture coordinates.
	pub uvs: Vec<Vec2>,
	/// Empty: no vertex colours. Linear RGB.
	pub colors: Vec<Rgb>,
	/// Empty: positions taken in order.
	pub indices: Vec<u32>,
	pub topology: Option<Topology>,
	/// Material groups (three.js `geometry.groups`): `(start, count, index into Item::materials)`.
	pub groups: Vec<(u32, u32, u32)>,
}

// ---------------------------------------------------------------------------------------------------------------
// Textures and materials

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrap {
	Clamp,
	Repeat,
	Mirror,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
	Nearest,
	Linear,
	/// Linear with mipmaps (three.js `LinearMipmapLinearFilter`).
	Mipmap,
}

/// RGBA8 rows top to bottom.
#[derive(Debug, Clone)]
pub struct Texture {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
	/// The bytes are sRGB-encoded colour (three.js `SRGBColorSpace`); false for data (normal maps, matcaps as data).
	pub srgb: bool,
	pub wrap: [Wrap; 2],
	pub filter: Filter,
	/// Texture transform (three.js `repeat`, `offset`, `rotation`).
	pub repeat: Vec2,
	pub offset: Vec2,
	pub rotation: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
	Front,
	Back,
	Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
	Normal,
	Additive,
	Multiply,
	None,
}

/// What every material kind shares (three.js `Material`).
#[derive(Debug, Clone)]
pub struct MaterialBase {
	pub opacity: f32,
	pub transparent: bool,
	pub side: Side,
	pub blend: Blend,
	pub depth_test: bool,
	pub depth_write: bool,
	pub alpha_test: f32,
	pub vertex_colors: bool,
	/// Polygon offset (factor, units), as `polygonOffset*`.
	pub polygon_offset: Option<(f32, f32)>,
	pub tone_mapped: bool,
	pub fog: bool,
}

/// The material kinds the page uses (three.js classes of the same name). A port maps each JS material to one of
/// these with the same numbers.
#[derive(Debug, Clone)]
pub enum Material {
	Standard {
		base: MaterialBase,
		color: Rgb,
		roughness: f32,
		metalness: f32,
		emissive: Rgb,
		emissive_intensity: f32,
		flat_shading: bool,
		map: Option<TextureId>,
		normal_map: Option<TextureId>,
		roughness_map: Option<TextureId>,
		env_map_intensity: f32,
	},
	/// `MeshPhysicalMaterial`: Standard plus the physical extras.
	Physical {
		base: MaterialBase,
		color: Rgb,
		roughness: f32,
		metalness: f32,
		emissive: Rgb,
		emissive_intensity: f32,
		flat_shading: bool,
		map: Option<TextureId>,
		clearcoat: f32,
		clearcoat_roughness: f32,
		transmission: f32,
		thickness: f32,
		ior: f32,
		sheen: f32,
		sheen_color: Rgb,
	},
	Basic {
		base: MaterialBase,
		color: Rgb,
		map: Option<TextureId>,
	},
	Normal {
		base: MaterialBase,
		flat_shading: bool,
	},
	Matcap {
		base: MaterialBase,
		color: Rgb,
		matcap: Option<TextureId>,
	},
	Line {
		base: MaterialBase,
		color: Rgb,
		/// Pixels; three.js draws every line 1 px wide on WebGL, which a port keeps.
		width: f32,
	},
	Sprite {
		base: MaterialBase,
		color: Rgb,
		map: Option<TextureId>,
		size_attenuation: bool,
	},
	/// A page `ShaderMaterial` (or an `onBeforeCompile` change): a program the picture group registers under
	/// `program` (the JS file and export it ports), with its uniforms by their JS names.
	Program {
		base: MaterialBase,
		program: String,
		uniforms: Vec<(String, Param)>,
	},
}

/// A uniform or setting value.
#[derive(Debug, Clone)]
pub enum Param {
	Bool(bool),
	Int(i32),
	Float(f32),
	Vec2(Vec2),
	Vec3(Vec3),
	Vec4([f32; 4]),
	Mat4(Mat4),
	Texture(TextureId),
	Floats(Vec<f32>),
}

// ---------------------------------------------------------------------------------------------------------------
// Items

/// Which pictures an item or overlay is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
	/// Viewport and final picture.
	Both,
	/// The Studio viewport only (helpers, stand-in marks).
	ViewOnly,
	/// The final picture and video only.
	PictureOnly,
}

/// One drawn instance of a mesh (a three.js `Mesh`, `Line`, `Points` or `Sprite` with its world matrix).
#[derive(Debug, Clone)]
pub struct Item {
	pub mesh: MeshId,
	/// Object to world (three.js `matrixWorld`).
	pub transform: Mat4,
	/// One material, or one per mesh group.
	pub materials: Vec<MaterialId>,
	pub pick: PickId,
	/// A second number the pick answers (a sculpt part, a bone, a face group); 0 when none.
	pub pick_sub: u32,
	pub visible: bool,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	/// Drawn in the look's outline pass.
	pub outline: bool,
	/// three.js `renderOrder`.
	pub render_order: i32,
	pub layer: Layer,
}

// ---------------------------------------------------------------------------------------------------------------
// Lights

#[derive(Debug, Clone)]
pub struct Shadow {
	pub map_size: u32,
	pub bias: f32,
	pub normal_bias: f32,
	pub radius: f32,
	/// Shadow camera: orthographic bounds (left, right, top, bottom) for a directional light; ignored otherwise.
	pub ortho: [f32; 4],
	pub near: f32,
	pub far: f32,
}

#[derive(Debug, Clone)]
pub enum Light {
	Ambient {
		color: Rgb,
		intensity: f32,
	},
	Hemisphere {
		sky: Rgb,
		ground: Rgb,
		intensity: f32,
		/// Direction toward the sky colour.
		up: Vec3,
	},
	Directional {
		color: Rgb,
		intensity: f32,
		position: Vec3,
		target: Vec3,
		shadow: Option<Shadow>,
	},
	Point {
		color: Rgb,
		intensity: f32,
		position: Vec3,
		distance: f32,
		decay: f32,
		shadow: Option<Shadow>,
	},
	Spot {
		color: Rgb,
		intensity: f32,
		position: Vec3,
		target: Vec3,
		distance: f32,
		/// Half cone angle, radians.
		angle: f32,
		penumbra: f32,
		decay: f32,
		shadow: Option<Shadow>,
	},
}

// ---------------------------------------------------------------------------------------------------------------
// Camera and lens

#[derive(Debug, Clone, Copy)]
pub enum Projection {
	Perspective {
		/// Vertical field of view of the drawn frame.
		fov_y_deg: f32,
		aspect: f32,
		near: f32,
		far: f32,
		zoom: f32,
	},
	Orthographic {
		left: f32,
		right: f32,
		top: f32,
		bottom: f32,
		near: f32,
		far: f32,
		zoom: f32,
	},
}

/// The shot lens the camera came from (CONTRACT.md section 10), for the record and lens effects.
#[derive(Debug, Clone, Copy)]
pub struct Lens {
	pub sensor_mm: [f32; 2],
	pub focal_mm: f32,
	/// Focus distance in metres; `None` when depth of field is off.
	pub focus_m: Option<f32>,
	pub f_stop: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
	/// Camera to world (three.js camera `matrixWorld`); the view matrix is its inverse.
	pub world: Mat4,
	pub projection: Projection,
	pub lens: Option<Lens>,
	/// The stage's picture aspect; a target of another aspect shows it letterboxed in `Look::letterbox`.
	pub frame_aspect: Option<f32>,
}

// ---------------------------------------------------------------------------------------------------------------
// The look

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneMapping {
	None,
	Linear,
	Reinhard,
	Cineon,
	AcesFilmic,
	AgX,
	Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowKind {
	Off,
	Basic,
	Pcf,
	PcfSoft,
	Vsm,
}

#[derive(Debug, Clone)]
pub enum Background {
	/// Cleared to transparent black.
	None,
	Color(Rgb),
	/// A picture drawn behind everything (equirectangular when `equirect`).
	Texture { texture: TextureId, equirect: bool },
}

#[derive(Debug, Clone, Copy)]
pub enum Fog {
	Linear { color: Rgb, near: f32, far: f32 },
	Exp2 { color: Rgb, density: f32 },
}

/// One screen pass after the scene is drawn (the page's outline, toon, occlusion, grading and effects passes), a
/// program the picture group registers under `program`, with its settings by their JS names. Run in list order.
#[derive(Debug, Clone)]
pub struct Pass {
	pub program: String,
	pub params: Vec<(String, Param)>,
}

/// Renderer-wide settings (three.js `WebGLRenderer` fields and the stage's look).
#[derive(Debug, Clone)]
pub struct Look {
	pub tone_mapping: ToneMapping,
	pub exposure: f32,
	/// Output encoded as sRGB (three.js `outputColorSpace = SRGBColorSpace`); else linear bytes.
	pub srgb_output: bool,
	pub shadows: ShadowKind,
	pub background: Background,
	/// Environment map for image-based light (three.js `scene.environment`).
	pub environment: Option<TextureId>,
	pub environment_intensity: f32,
	pub fog: Option<Fog>,
	/// Multisample count of the scene draw (1, 4).
	pub samples: u32,
	pub pixel_ratio: f32,
	pub letterbox: Rgb,
	pub passes: Vec<Pass>,
}

// ---------------------------------------------------------------------------------------------------------------
// Overlays (drawn after the look, in pixels or in the world, never tone mapped)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
	/// Positions are world points, projected by the camera.
	World,
	/// Positions are target pixels, origin top left, +y down.
	Screen,
}

#[derive(Debug, Clone)]
pub enum Overlay {
	Lines {
		space: Space,
		/// Pairs of points.
		points: Vec<Vec3>,
		color: Rgba,
		width_px: f32,
		depth_test: bool,
		pick: PickId,
	},
	Points {
		space: Space,
		points: Vec<Vec3>,
		color: Rgba,
		size_px: f32,
		depth_test: bool,
		pick: PickId,
	},
	/// A filled polygon in one plane (gizmo handles, rings, selection boxes).
	Fill {
		space: Space,
		points: Vec<Vec3>,
		color: Rgba,
		depth_test: bool,
		pick: PickId,
	},
	Text {
		space: Space,
		at: Vec3,
		text: String,
		size_px: f32,
		color: Rgba,
		pick: PickId,
	},
	Image {
		space: Space,
		at: Vec3,
		size_px: Vec2,
		texture: TextureId,
		pick: PickId,
	},
}

// ---------------------------------------------------------------------------------------------------------------
// The list

/// Everything one frame draws. A producer builds it whole for each frame; the renderer may cache meshes and textures
/// by content between calls.
#[derive(Debug, Clone)]
pub struct DrawList {
	pub meshes: Vec<Mesh>,
	pub textures: Vec<Texture>,
	pub materials: Vec<Material>,
	pub items: Vec<Item>,
	pub lights: Vec<Light>,
	pub camera: Camera,
	pub look: Look,
	pub overlays: Vec<Overlay>,
	/// Which layer this draw is for: [`Layer::ViewOnly`] for the viewport, [`Layer::PictureOnly`] for the final
	/// picture and video; items of [`Layer::Both`] are always drawn.
	pub layer: Layer,
	/// What the list carries beyond the fields above (PORT-BIND.md, "Interface needs" of PORT-PICTURE.md): empty by
	/// default, so a producer that sets none draws as before.
	pub ext: Extras,
}

// ---------------------------------------------------------------------------------------------------------------
// Extras (PORT-BIND.md): one field per interface need, each filled by the lane named on it

/// A float texture (RGBA, linear, rows top first): an HDR picture or an environment's equirect source.
#[derive(Debug, Clone, Default)]
pub struct FloatTexture {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<f32>,
}

/// Per-instance data of one item (three.js `InstancedMesh` and instanced attributes): the item is drawn `count`
/// times; `matrices` (one per instance, column-major) when the instances move, and named attributes by their JS
/// names (`iPos`, `iParams`, `iColor`, `instanceColor`, ...), `size` floats an instance.
#[derive(Debug, Clone, Default)]
pub struct Instances {
	/// Index into `DrawList::items`.
	pub item: usize,
	pub count: u32,
	pub matrices: Vec<Mat4>,
	pub attributes: Vec<(String, u32, Vec<f32>)>,
}

/// A light's shadow settings `Shadow` has no field for (three.js `LightShadow.intensity`, `blurSamples`).
#[derive(Debug, Clone, Copy)]
pub struct LightShadowExtra {
	/// Index into `DrawList::lights`.
	pub light: usize,
	pub intensity: f32,
	pub blur_samples: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Extras {
	/// lane bind-surface: the environment's source as floats (three.js `scene.environment` before PMREM), when the
	/// stage gives one; `Look::environment` stays the RGBA8 form.
	pub environment_source: Option<FloatTexture>,
	/// lane bind-stage: three.js `backgroundIntensity`, `backgroundBlurriness`, background and environment rotation
	/// (Euler XYZ, radians), and the clear colour and alpha when they differ from the background.
	pub background_intensity: Option<f32>,
	pub background_blurriness: Option<f32>,
	pub background_rotation: Option<Vec3>,
	pub environment_rotation: Option<Vec3>,
	pub clear: Option<Rgba>,
	/// lanes bind-stage (scatter colours) and bind-effects (effect meshes): instanced items.
	pub instances: Vec<Instances>,
	/// lane bind-effects: a sprite's centre (three.js `Sprite.center`), by item index.
	pub sprite_centers: Vec<(usize, Vec2)>,
	/// lane bind-shadow: shadow intensity and blur samples, by light index.
	pub light_shadows: Vec<LightShadowExtra>,
	/// lane bind-stage: items three.js does not frustum-cull (`frustumCulled = false`), by item index.
	pub not_culled: Vec<usize>,
	/// lanes bind-video and bind-playback: the camera's view offset (three.js `setViewOffset`: full width, full
	/// height, x, y, width, height).
	pub view_offset: Option<[f64; 6]>,
	/// lane dev-surface: material-look.js `reflectWhenBare(env)`, by material: the strength (the preset's `env`) at
	/// which the material reflects the studio room (`pmrem::room_environment`) while the scene has no environment.
	pub reflect_when_bare: Vec<(MaterialId, f32)>,
	/// lane device-rest: materials drawn as three's `Material.clone()` leaves a lit material (capture-fade.js
	/// `withFaded`): `MeshStandardMaterial.copy` resets `defines`, so the finish's surface look (stage-finish-surface.js
	/// defines) is not on them, and the copy has no `onBeforeCompile`, so no pattern.
	pub stock_look: Vec<MaterialId>,
	/// lane dv-other: props.jsx `Primitive`'s `castShadow={!(look.transmission > 0)}`, by material: an item drawn with
	/// one of these casts no shadow while the look transmits, and casts once the finish's surface look has made it a
	/// plain pane (stage-finish-surface.js `applySurfaceLook` sets the look's transmission to 0; the primitive's next
	/// render reads it). `shadow::casts` reads it.
	pub cast_with_pane: Vec<MaterialId>,
	/// The content keys (`kept::mesh_key`) of meshes whose producer already knows them, by mesh, each with the mesh's
	/// `kept::mesh_check`: a producer that builds a mesh once and hands copies of it to many lists (cc-viewport
	/// list.rs) names its key here, so a frame does not hash the same content again (kept.rs). A frame takes a key only
	/// where the mesh at that index still gives the check (a list renumbered after the keys were named hashes again).
	pub mesh_keys: Vec<(MeshId, [u64; 2], [u64; 2])>,
}

// ---------------------------------------------------------------------------------------------------------------
// Targets, outputs and the renderer

/// What a draw writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
	/// The picture after the look and overlays.
	Color,
	/// The page's depth pass (`src/render-passes.js`).
	Depth,
	/// The page's normal pass (`src/render-passes.js`).
	Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
	pub width: u32,
	pub height: u32,
}

/// RGBA8 rows top to bottom.
#[derive(Debug, Clone)]
pub struct Pixels {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// What lies under a pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
	pub id: PickId,
	pub sub: u32,
	/// World point of the nearest surface under the pixel's centre.
	pub point: Vec3,
	/// Distance from the camera, metres.
	pub depth: f32,
}

#[derive(Debug, Clone)]
pub struct GpuError(pub String);

/// Where frames of a range come from: the producer answers one draw list per frame.
pub trait FrameSource {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError>;
}

/// Where a range's frames go, raw: encoding (to a file, a pipe, a page buffer) is the sink's job.
pub trait VideoSink {
	fn begin(&mut self, width: u32, height: u32, fps: f32, frames: u32) -> Result<(), GpuError>;
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError>;
	/// Accept the completed image and return storage for the next readback.
	/// Synchronous sinks reuse it immediately. A pipeline can return a spare.
	fn submit(&mut self, index: u32, pixels: Pixels) -> Result<Pixels, GpuError> {
		self.frame(index, &pixels)?;
		Ok(pixels)
	}
	fn end(&mut self) -> Result<(), GpuError>;
}

/// What a range draw reports.
#[derive(Debug, Clone, Default)]
pub struct RangeReport {
	pub frames: u32,
	/// Time spent rendering and collecting pixels, excluding source and sink calls.
	pub draw_ms: f64,
	/// Portion of draw_ms spent waiting for copies, unpacking rows and applying overlays.
	pub read_ms: f64,
}

/// The renderer (cc-gpu, group picture). One implementation draws natively (Metal, Vulkan) and in the page (WebGPU).
pub trait Renderer {
	/// Draws one frame offscreen and reads its pixels back.
	fn render(&mut self, list: &DrawList, target: Target, output: Output) -> Result<Pixels, GpuError>;
	/// Draws frames `first..=last` from `source` and hands each to `sink` in order, at `fps`.
	fn render_range(
		&mut self,
		source: &mut dyn FrameSource,
		first: u32,
		last: u32,
		fps: f32,
		target: Target,
		sink: &mut dyn VideoSink,
	) -> Result<RangeReport, GpuError>;
	/// What the frame shows at pixel (`x`, `y`) of `target` (origin top left); `None` over nothing pickable.
	fn pick(&mut self, list: &DrawList, target: Target, x: u32, y: u32) -> Result<Option<Pick>, GpuError>;
}
