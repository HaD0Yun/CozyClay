//! Slot `toon` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! stage-finish.js `render`'s quad: the finish shader (`finish::finish_textures`: lines from the prepass's depth and
//! normals, the own lines' ink, saturation) over the beauty (`Frame.scene`'s resolved colour), into `Frame.out` (RGBA8
//! holding sRGB bytes, GL rows). Without a prepass (`CC_GPU_PASSES_OFF=prepass`) it reads an empty one (every pixel
//! facing the camera at the far plane: no lines), so the pass alone shows its grade.
use super::prepass::target;
use super::Frame;
use crate::device::GpuRenderer;
use crate::finish::{self, FinishInputs};
use crate::frame::*;

/// The camera's near and far planes (`camera.near`, `camera.far`).
pub fn near_far(p: &Projection) -> (f32, f32) {
	match *p {
		Projection::Perspective { near, far, .. } | Projection::Orthographic { near, far, .. } => (near, far),
	}
}

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(pl) = finish::pass_look(&f.list.look.passes) else {
		if let Some(p) = f.list.look.passes.iter().find(|p| p.program != finish::PASS_PROGRAM && p.program != super::occlusion_pass::PROGRAM) {
			return Err(GpuError(format!("a screen pass the graph does not have: {}", p.program)));
		}
		return Ok(());
	};
	let gpu = &r.gpu;
	let scene = f.scene.as_ref().ok_or_else(|| GpuError("the finish has no beauty: the scene pass drew nothing".into()))?;
	let (w, h) = (f.target.width, f.target.height);
	let one = |label: &str, format: wgpu::TextureFormat, bytes: &[u8]| {
		let t = target(gpu, label, Target { width: 1, height: 1 }, 1, format, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
		gpu.queue.write_texture(t.as_image_copy(), bytes, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes.len() as u32), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
		t
	};
	let empty_normal;
	let normal = match &f.normal {
		Some(t) => t,
		None => {
			empty_normal = one("finish no prepass", wgpu::TextureFormat::Rgba8Unorm, &[0, 0, 0, 0]);
			&empty_normal
		}
	};
	let empty_depth;
	let depth = match &f.prepass_depth {
		Some(t) => t,
		None => {
			empty_depth = one("finish no depth", wgpu::TextureFormat::R32Float, &1f32.to_le_bytes());
			&empty_depth
		}
	};
	let view = |t: &wgpu::Texture| t.create_view(&Default::default());
	let marks_view = f.marks.as_ref().map(view);
	let (cv, nv, dv) = (view(&scene.color), view(normal), view(depth));
	let inputs = FinishInputs { color: &cv, normal: &nv, depth: &dv, marks: marks_view.as_ref() };
	let (near, far) = near_far(&f.list.camera.projection);
	let out = finish::output_texture(gpu, w, h);
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	finish::finish_textures(gpu, &mut enc, &pl.look, w, h, near, far, &inputs, &finish::output_view(&out));
	gpu.queue.submit([enc.finish()]);
	dump(r, f, &out, near, far);
	f.out = Some(out);
	f.log.push(("toon", format!("finish {}{}", pl.name, if f.marks.is_some() { " with marks" } else { "" })));
	Ok(())
}

/// A measure's look at the finish's inputs and output in the real chain (natively, `CC_FINISH_DUMP=<dir>`): the beauty,
/// the normals, the marks and the finished picture as RGBA8, the prepass depth as f32, all in GL rows, written over
/// `<dir>/last-*` on every toon pass (the caller moves them after each picture), and `last.json` with the size and
/// the camera's planes. Nothing is written without the variable.
fn dump(r: &GpuRenderer, f: &Frame, out: &wgpu::Texture, near: f32, far: f32) {
	#[cfg(not(target_arch = "wasm32"))]
	{
		let Some(dir) = std::env::var_os("CC_FINISH_DUMP").map(std::path::PathBuf::from) else { return };
		let (w, h) = (f.target.width, f.target.height);
		let _ = std::fs::create_dir_all(&dir);
		let put = |name: &str, t: Option<&wgpu::Texture>| {
			if let Some(t) = t {
				let _ = std::fs::write(dir.join(format!("last-{name}")), crate::device::read_texture(&r.gpu, t, w, h, t.format().block_copy_size(None).unwrap_or(4)));
			} else {
				let _ = std::fs::remove_file(dir.join(format!("last-{name}")));
			}
		};
		put("beauty.rgba", f.scene.as_ref().map(|s| &s.color));
		put("normal.rgba", f.normal.as_ref());
		put("depth.r32", f.prepass_depth.as_ref());
		put("marks.rgba", f.marks.as_ref());
		put("out.rgba", Some(out));
		let _ = std::fs::write(dir.join("last.json"), format!("{{\"width\":{w},\"height\":{h},\"near\":{near},\"far\":{far},\"beauty\":\"{:?}\"}}", f.scene.as_ref().map(|s| s.format)));
	}
	#[cfg(target_arch = "wasm32")]
	{
		let _ = (r, f, out, near, far);
	}
}
