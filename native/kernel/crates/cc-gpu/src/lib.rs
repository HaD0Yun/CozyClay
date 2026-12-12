//! GPU device layer of the scene kernel (PORT-FULL.md, group picture).
//!
//! `frame.rs` is the interface every group codes against (a draw list, offscreen render and read-back, a frame
//! range into a raw video sink, pick). The map gives it as types only, plus a headless device and a read-back of one
//! RGBA frame, proven by `examples/triangle.rs` on Metal (macOS) and Vulkan (Linux). The picture group implements
//! [`frame::Renderer`] here.

pub mod frame;

// Group picture (PORT-PICTURE.md). The map's files, read only for lanes: the JS original's records, the measures,
// the cases a check reads, a producer's fragment, PNG writing.
pub mod cases;
pub mod fragment;
pub mod measure;
pub mod png;
pub mod trace;
// lane picture-core
pub mod from_trace;
pub mod device;
pub mod order;
pub mod unlit;
pub mod output;
pub mod background;
pub mod passes;
pub mod capture;
pub mod overlay;
pub mod pick;
// lane picture-surface
pub mod lit;
pub mod env_light;
pub mod pmrem;
pub mod transmission;
pub mod surface_look;
pub mod material_look;
pub mod glow;
// lane picture-light
pub mod lights;
pub mod shadow;
pub mod shadow_fit;
pub mod stage_set;
pub mod hdr;
// lane picture-finish
pub mod finish;
pub mod occlusion;
pub mod composite;
pub mod effects;
pub mod effect_meshes;
// lane picture-figure
pub mod looks;
pub mod look_parts;
pub mod look_solids;
pub mod look_block;
pub mod look_box;
pub mod look_cube;
pub mod look_capsule;
pub mod look_mannequin;
pub mod look_loft;
pub mod look_slab;
pub mod look_stick;
pub mod skin_pose;
pub mod rig;
pub mod part_colours;
pub mod characters;
pub mod text;
// PORT-BIND.md: the pass graph every colour picture goes through, a slot file per pass
pub mod graph;
// what a device keeps from one draw to the next (uploads and bounding spheres by content)
pub mod kept;
// the page's live stage and a window's surface: a picture put on a shown surface without a read-back
pub mod present;
pub mod sheet;

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Runs a future to its end on this thread. wgpu's native futures are ready at once or after `Device::poll`.
pub fn block_on<F: Future>(f: F) -> F::Output {
	let mut f = pin!(f);
	let mut cx = Context::from_waker(Waker::noop());
	loop {
		if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
			return v;
		}
		std::thread::yield_now();
	}
}

/// A headless device: no window, no surface.
pub struct Gpu {
	pub adapter: wgpu::Adapter,
	pub device: wgpu::Device,
	pub queue: wgpu::Queue,
}

/// What the device is, for a run's record ("renderer" field).
#[derive(Debug, Clone)]
pub struct GpuInfo {
	pub backend: String,
	pub name: String,
	pub driver: String,
}

impl Gpu {
	/// The first high-performance adapter of the native backends (Metal on macOS, Vulkan elsewhere).
	pub fn headless() -> Result<Gpu, String> {
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
			backends: wgpu::Backends::METAL | wgpu::Backends::VULKAN | wgpu::Backends::DX12,
			..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
		});
		let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
			power_preference: wgpu::PowerPreference::HighPerformance,
			force_fallback_adapter: false,
			compatible_surface: None,
			apply_limit_buckets: false,
		}))
		.map_err(|e| format!("no GPU adapter: {e}"))?;
		let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
			.map_err(|e| format!("no GPU device: {e}"))?;
		Ok(Gpu { adapter, device, queue })
	}

	pub fn info(&self) -> GpuInfo {
		let i = self.adapter.get_info();
		GpuInfo { backend: format!("{:?}", i.backend), name: i.name, driver: format!("{} {}", i.driver, i.driver_info) }
	}

	/// Reads an RGBA8 texture of `w` x `h` back to memory, rows packed.
	pub fn read_rgba(&self, tex: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
		let row = w * 4;
		let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("read-back"),
			size: (padded * h) as u64,
			usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
			mapped_at_creation: false,
		});
		let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
		enc.copy_texture_to_buffer(
			tex.as_image_copy(),
			wgpu::TexelCopyBufferInfo {
				buffer: &buf,
				layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
			},
			wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
		);
		self.queue.submit([enc.finish()]);
		let slice = buf.slice(..);
		slice.map_async(wgpu::MapMode::Read, |_| {});
		self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("poll");
		let data = slice.get_mapped_range().expect("mapped");
		let mut out = Vec::with_capacity((row * h) as usize);
		for y in 0..h {
			let s = (y * padded) as usize;
			out.extend_from_slice(&data[s..s + row as usize]);
		}
		out
	}
}
// lane tr-assets: the page export's MP4 muxer (src/mp4-muxer.js)
pub mod mp4;
