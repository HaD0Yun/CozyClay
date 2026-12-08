//! The renderer: upload, draw, read back (frame::Renderer).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/WebGLRenderer.js (render: projectObject, renderObjects, MSAA targets, clear, readRenderTargetPixels)`
//! - `node_modules/three/src/renderers/webgl/WebGLState.js (blending, depth, polygon offset, sides)`
//! - `node_modules/three/src/renderers/webgl/WebGLPrograms.js (which program a material gets)`
//! - `src/stage-capture.jsx 272 (the capture targets: 4 samples, sRGB, the canvas-like target)`
//!
//! Measured by: pictures: the oracle example and compare.mjs.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::{DrawList, FrameSource, GpuError, Output, Pick, Pixels, RangeReport, Renderer, Target, VideoSink};
use crate::Gpu;

/// The cc-gpu renderer: headless (Metal, Vulkan) natively, WebGPU in the page. Caches meshes and textures by content
/// between calls. The shaders of the lit materials, the lights, the shadows and the finish passes are the other lanes'
/// modules (lit, env_light, shadow, finish); this module draws with them in three's order.
pub struct GpuRenderer {
	pub gpu: Gpu,
}

impl GpuRenderer {
	pub fn new(gpu: Gpu) -> GpuRenderer {
		GpuRenderer { gpu }
	}
}

impl Renderer for GpuRenderer {
	fn render(&mut self, list: &DrawList, target: Target, output: Output) -> Result<Pixels, GpuError> {
		let _ = (list, target, output);
		unimplemented!("picture-core: device::render")
	}
	fn render_range(&mut self, source: &mut dyn FrameSource, first: u32, last: u32, fps: f32, target: Target, sink: &mut dyn VideoSink) -> Result<RangeReport, GpuError> {
		let _ = (source, first, last, fps, target, sink);
		unimplemented!("picture-core: device::render_range (capture.rs owns the frame loop)")
	}
	fn pick(&mut self, list: &DrawList, target: Target, x: u32, y: u32) -> Result<Option<Pick>, GpuError> {
		let _ = (list, target, x, y);
		unimplemented!("picture-core: device::pick (pick.rs)")
	}
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("device ({} captures)", inputs.captures().len()), "not ported")]
}
