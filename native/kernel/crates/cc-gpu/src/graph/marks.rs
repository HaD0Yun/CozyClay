//! Slot `marks` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! stage-finish.js's mark pass, when the frame has own lines (the set's line geometry on the layers this draw shows,
//! not the editor's: `finish::own_line`): the solid set (the prepass's) as depth only, a hair back (polygon offset 1,
//! 1), then the own lines alone (`MARK_LAYER`) in white where they are seen, no depth write, into a 4-sample RGBA8
//! target cleared to transparent black and resolved (read filtered by the finish): `Frame.marks`.
//!
//! A list whose beauty was drawn by the finish already (a traced draw, `PassLook::beauty_drawn`) holds no own line
//! the finish hid (they were not shown in that draw): no marks, as the list cannot say where they were.
use super::prepass::{editor_layer, is_own_line, no_line, target, Kind, Solid, SAMPLES};
use super::Frame;
use crate::device::GpuRenderer;
use crate::finish;
use crate::frame::GpuError;

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(pl) = finish::pass_look(&f.list.look.passes) else { return Ok(()) };
	if pl.beauty_drawn {
		return Ok(());
	}
	let list = f.list;
	let lines = Solid::of(list, |_, it| !editor_layer(it) && is_own_line(list, it));
	if lines.entries.is_empty() {
		return Ok(());
	}
	let solid = Solid::of(list, |_, it| !editor_layer(it) && !no_line(list, it, &pl));
	let gpu = &r.gpu;
	let ms = target(gpu, "finish marks", f.target, SAMPLES, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT);
	let marks = target(gpu, "finish marks resolved", f.target, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
	let depth = target(gpu, "finish marks depth", f.target, SAMPLES, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::RENDER_ATTACHMENT);
	let (mv, rv, dv) = (ms.create_view(&Default::default()), marks.create_view(&Default::default()), depth.create_view(&Default::default()));
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	// the clear of the prepass's setClearColor(0x000000, 0); the depth-only draw writes no colour
	solid.draw(gpu, &mut enc, Kind::DepthOnly, Some((&mv, None, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), wgpu::TextureFormat::Rgba8Unorm)), &dv, wgpu::LoadOp::Clear(1.0), SAMPLES);
	// autoClear false: onto the same targets, resolved after
	lines.draw(gpu, &mut enc, Kind::WhiteLines, Some((&mv, Some(&rv), wgpu::LoadOp::Load, wgpu::TextureFormat::Rgba8Unorm)), &dv, wgpu::LoadOp::Load, SAMPLES);
	gpu.queue.submit([enc.finish()]);
	f.log.push(("marks", format!("{} own lines over {} solid entries", lines.entries.len(), solid.entries.len())));
	f.marks = Some(marks);
	Ok(())
}
