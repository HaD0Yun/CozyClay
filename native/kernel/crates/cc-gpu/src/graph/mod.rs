//! The pass graph (PORT-BIND.md): every colour picture of a draw list, in the page's viewport (WebGPU), in the
//! kernel's video and stills (Metal, Vulkan), goes through these passes in this order. Each pass is a slot: one module
//! file owned by one bind lane, a function of the shared [`Frame`]. A slot that has nothing to do (or is not bound
//! yet) leaves the frame as it is; the order and the shared types here change only by the map (PORT-BIND.md).
//!
//! ```text
//!   shadow_maps    bind-shadow    depth maps of the casting lights          -> Frame.res.shadow
//!   environment    bind-surface   the environment's PMREM atlas              -> Frame.res.env
//!   scene          (device.rs)    the draw list's colour draw with the two   -> Frame.scene (colour, msaa, depth)
//!   effects        bind-effects   effect meshes and particles into the scene's colour and depth
//!   prepass        bind-finish    the finish's normal and depth prepass      -> Frame.normal, Frame.prepass_depth
//!   marks          bind-finish    own-line marks                             -> Frame.marks
//!   toon           bind-finish    the finish quad: lines, ink, grade         -> Frame.out
//!   occlusion      bind-finish    contact occlusion of the stock look        -> Frame.out
//!   composite      bind-finish    the viewport composite                     -> Frame.out
//!   (read back)                   rows flipped to top first
//!   overlays       bind-export    editor furniture's overlays and lettering laid on the picture (CPU, after read-back)
//! ```
//!
//! Programs the scene pass draws that are page `ShaderMaterial`s (deck grid, grid floor, patterns, glow, effect
//! programs) are slots of [`programs`], owned by the lanes named there.
use crate::device::GpuRenderer;
use crate::frame::*;

pub mod composite_pass;
pub mod effect_programs;
pub mod effects;
pub mod environment;
pub mod lettering;
pub mod marks;
pub mod occlusion_pass;
pub mod overlays;
pub mod prepass;
pub mod programs;
pub mod shadow_maps;
pub mod toon;

/// The shadow maps the lit programs sample (group 3, bindings 2..4 of `device::LIGHTS_PRELUDE`).
pub struct ShadowRes {
	/// `texture_depth_2d_array`: one layer per casting light (a point light's six faces as six layers), in the order
	/// `device::light_records` gives the casting lights their shadow index.
	pub maps: wgpu::TextureView,
	/// The comparison sampler of `shadow_sampler`.
	pub sampler: wgpu::Sampler,
	/// `array<ShadowRec>` bytes, one record per shadow index (`shadow::shadow_records`).
	pub records: Vec<u8>,
}

/// The environment the lit programs sample (group 3, bindings 5, 6).
pub struct EnvRes {
	/// The cube-UV atlas (`texture_2d<f32>`, filterable).
	pub map: wgpu::TextureView,
	pub sampler: wgpu::Sampler,
	/// `LightInfo.environment`: intensity, has environment (0/1), atlas height, free.
	pub info: [f32; 4],
}

/// What the passes before the scene make for it.
#[derive(Default)]
pub struct Resources {
	pub shadow: Option<ShadowRes>,
	pub env: Option<EnvRes>,
}

/// The scene pass's targets (rows in GL's order, see device.rs "Row order").
pub struct SceneTargets {
	/// Resolved colour (single sample), sampled by the screen passes and read back.
	pub color: wgpu::Texture,
	/// The multisampled colour when `samples` > 1 (a pass that adds to the scene draws here and resolves to `color`).
	pub msaa: Option<wgpu::Texture>,
	/// Depth (`Depth32Float`, `samples` samples), stored.
	pub depth: wgpu::Texture,
	pub samples: u32,
	pub format: wgpu::TextureFormat,
}

/// One frame going through the graph.
pub struct Frame<'a> {
	pub list: &'a DrawList,
	pub target: Target,
	pub res: Resources,
	pub scene: Option<SceneTargets>,
	/// The finish's prepass (normals RGBA8, depth as the finish reads it) and own-line marks.
	pub normal: Option<wgpu::Texture>,
	pub prepass_depth: Option<wgpu::Texture>,
	pub marks: Option<wgpu::Texture>,
	/// The picture after the screen passes (RGBA8 unorm, GL rows); `None`: the scene's colour is the picture.
	pub out: Option<wgpu::Texture>,
	/// What each pass did, by pass name, for the caller's report (empty text: nothing to do).
	pub log: Vec<(&'static str, String)>,
}

impl Frame<'_> {
	/// The colour picture as it stands after the passes run so far.
	pub fn picture(&self) -> Option<&wgpu::Texture> {
		self.out.as_ref().or(self.scene.as_ref().map(|s| &s.color))
	}
}

pub type PassFn = fn(&mut GpuRenderer, &mut Frame) -> Result<(), GpuError>;

fn scene(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	// a finish that draws its own beauty (stage-finish.js `beauty` false: prepass.rs draws the list again in the
	// finish's tone and puts it in `Frame::scene`) replaces this picture before any pass reads it: not drawn twice
	// (the effects slot between draws nothing on no scene, and runs again on the beauty)
	if crate::finish::pass_look(&f.list.look.passes).is_some_and(|pl| !pl.beauty_drawn) && !passes_off().iter().any(|o| o == "prepass") {
		f.log.push(("scene", "left to the finish's beauty (prepass)".into()));
		return Ok(());
	}
	f.scene = Some(r.draw_scene(f.list, f.target, &f.res)?);
	Ok(())
}

/// The passes in their order (PORT-BIND.md "Slots").
pub const PASSES: [(&str, PassFn); 9] = [
	("shadow_maps", shadow_maps::run),
	("environment", environment::run),
	("scene", scene),
	("effects", effects::run),
	("prepass", prepass::run),
	("marks", marks::run),
	("toon", toon::run),
	("occlusion", occlusion_pass::run),
	("composite", composite_pass::run),
];

/// Runs every pass on `list`; the frame holds the picture (`Frame::picture`), not read back.
pub fn draw<'a>(r: &mut GpuRenderer, list: &'a DrawList, target: Target) -> Result<Frame<'a>, GpuError> {
	let frame = draw_inner(r, list, target)?;
	// The caller can keep every attachment, including the shadow views.
	r.uploads.release_frame();
	Ok(frame)
}

fn draw_inner<'a>(r: &mut GpuRenderer, list: &'a DrawList, target: Target) -> Result<Frame<'a>, GpuError> {
	if target.width == 0 || target.height == 0 {
		return Err(GpuError(format!("a target of {} x {}", target.width, target.height)));
	}
	let mut f = Frame { list, target, res: Resources::default(), scene: None, normal: None, prepass_depth: None, marks: None, out: None, log: vec![] };
	let off = passes_off();
	// one frame of the device: the list's uploads and bounding spheres kept by content for the next (kept.rs)
	crate::kept::frame(r, list, |r| -> Result<(), GpuError> {
		for (name, pass) in PASSES {
			if name != "scene" && off.iter().any(|o| o == name) {
				f.log.push((name, "off (CC_GPU_PASSES_OFF)".into()));
				continue;
			}
			let before = f.log.len();
			pass(r, &mut f)?;
			if f.log.len() == before {
				f.log.push((name, String::new()));
			}
		}
		Ok(())
	})?;
	Ok(f)
}

/// Passes a measure turns off by name (`CC_GPU_PASSES_OFF=toon,effects`, natively only): the same list drawn with a
/// pass on and off shows what that pass changes (PORT-BIND.md, pass line 3). The scene pass cannot be turned off.
fn passes_off() -> Vec<String> {
	#[cfg(not(target_arch = "wasm32"))]
	{
		std::env::var("CC_GPU_PASSES_OFF").map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default()
	}
	#[cfg(target_arch = "wasm32")]
	{
		Vec::new()
	}
}

/// The picture of `list` as a texture (RGBA8 unorm, GL rows), for a caller that reads it back itself (the page).
pub fn color_texture(r: &mut GpuRenderer, list: &DrawList, target: Target) -> Result<(wgpu::Texture, Vec<(&'static str, String)>), GpuError> {
	let (tex, log) = color(r, list, target)?;
	r.uploads.release(&tex);
	Ok((tex, log))
}

impl GpuRenderer {
	/// A temporary picture for a stage, sheet or readback. Keep the handle
	/// through queue submission. Use color_texture for an owned texture.
	pub fn picture(&mut self, list: &DrawList, target: Target) -> Result<crate::kept::Picture, GpuError> {
		let (texture, _) = color(self, list, target)?;
		Ok(self.uploads.picture(texture))
	}
}

fn color(r: &mut GpuRenderer, list: &DrawList, target: Target) -> Result<(wgpu::Texture, Vec<(&'static str, String)>), GpuError> {
	let mut f = draw_inner(r, list, target)?;
	let tex = match f.out.take() {
		Some(t) => t,
		None => f.scene.take().ok_or_else(|| GpuError("the scene pass drew nothing".into()))?.color,
	};
	Ok((tex, f.log))
}

/// The picture of `list` read back, rows top first, the overlays laid on (`Renderer::render` with `Output::Color`).
pub use crate::readback::render_color;
