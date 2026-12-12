//! Native readback. A buffer belongs to exactly one submitted copy until
//! its rows have been read and unmapped. Video keeps at most two in use.

use crate::device::GpuRenderer;
use crate::frame::{DrawList, FrameSource, GpuError, Pixels, RangeReport, Target, VideoSink};
use crate::Gpu;
use std::time::Instant;

struct Buffer {
	data: wgpu::Buffer,
	row: u32,
	stride: u32,
}

struct Pending {
	buffer: Buffer,
	submission: wgpu::SubmissionIndex,
}

impl Buffer {
	fn new(gpu: &Gpu, target: Target, bpp: u32) -> Self {
		let row = target.width * bpp;
		let stride = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let data = gpu.device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("read-back"),
			size: u64::from(stride) * u64::from(target.height),
			usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
			mapped_at_creation: false,
		});
		Self { data, row, stride }
	}

	fn copy(self, gpu: &Gpu, texture: &wgpu::Texture, target: Target) -> Pending {
		let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
		let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.stride), rows_per_image: Some(target.height) };
		encoder.copy_texture_to_buffer(
			texture.as_image_copy(),
			wgpu::TexelCopyBufferInfo { buffer: &self.data, layout },
			wgpu::Extent3d { width: target.width, height: target.height, depth_or_array_layers: 1 },
		);
		let submission = gpu.queue.submit([encoder.finish()]);
		self.data.slice(..).map_async(wgpu::MapMode::Read, |_| {});
		Pending { buffer: self, submission }
	}
}

impl Pending {
	fn collect(self, gpu: &Gpu, dst: &mut Vec<u8>, flip: bool) -> Result<Buffer, GpuError> {
		let Self { buffer, submission } = self;
		// Waiting for the entire queue would also stall on the next frame.
		gpu.device
			.poll(wgpu::PollType::Wait { submission_index: Some(submission), timeout: None })
			.map_err(|e| GpuError(format!("waiting for a frame: {e}")))?;
		{
			let data = buffer.data.slice(..).get_mapped_range().map_err(|e| GpuError(format!("reading a frame: {e}")))?;
			let rows = data.chunks_exact(buffer.stride as usize);
			dst.clear();
			dst.reserve(rows.len() * buffer.row as usize);
			// Strip the GPU's padding and put GL rows in display order in one pass.
			let pack = |row: &[u8]| dst.extend_from_slice(&row[..buffer.row as usize]);
			if flip {
				rows.rev().for_each(pack);
			} else {
				rows.for_each(pack);
			}
		}
		buffer.data.unmap();
		Ok(buffer)
	}

	fn color(self, gpu: &Gpu, pixels: &mut Pixels, overlays: Option<&DrawList>) -> Result<Buffer, GpuError> {
		let buffer = self.collect(gpu, &mut pixels.rgba, true)?;
		if let Some(list) = overlays {
			crate::graph::overlays::compose(pixels, list);
		}
		Ok(buffer)
	}
}

/// Read the packed bytes of a texture in its original row order.
pub fn read_texture(gpu: &Gpu, tex: &wgpu::Texture, width: u32, height: u32, bpp: u32) -> Vec<u8> {
	let target = Target { width, height };
	let mut out = Vec::new();
	Buffer::new(gpu, target, bpp).copy(gpu, tex, target).collect(gpu, &mut out, false).expect("read texture");
	out
}

fn draw(r: &mut GpuRenderer, list: &DrawList, target: Target, free: Option<Buffer>) -> Result<Pending, GpuError> {
	let texture = r.picture(list, target)?;
	let buffer = free.unwrap_or_else(|| Buffer::new(&r.gpu, target, 4));
	Ok(buffer.copy(&r.gpu, &texture, target))
}

pub fn render_color(r: &mut GpuRenderer, list: &DrawList, target: Target) -> Result<Pixels, GpuError> {
	let mut pixels = Pixels { width: target.width, height: target.height, rgba: Vec::new() };
	draw(r, list, target, None)?.color(&r.gpu, &mut pixels, Some(list))?;
	Ok(pixels)
}

pub(crate) fn render_range(
	r: &mut GpuRenderer,
	source: &mut dyn FrameSource,
	first: u32,
	last: u32,
	fps: f32,
	target: Target,
	sink: &mut dyn VideoSink,
) -> Result<RangeReport, GpuError> {
	let (start, end, count) = crate::capture::normalize_frame_range(first as f64, last as f64).map_err(GpuError)?;
	sink.begin(target.width, target.height, fps, count)?;
	let mut report = RangeReport::default();
	let mut pixels = Pixels { width: target.width, height: target.height, rgba: Vec::new() };
	let mut free = None;
	let mut previous: Option<(Pending, Option<DrawList>)> = None;
	// Submit the next frame before copying, composing and encoding the
	// previous one. The final empty step delivers the last frame once.
	for frame in (start..=end).map(Some).chain([None]) {
		let next = frame.map(|frame| {
			let list = source.frame(frame)?;
			let t = Instant::now();
			let ticket = draw(r, &list, target, free.take())?;
			report.draw_ms += t.elapsed().as_secs_f64() * 1000.0;
			// A plain picture needs no scene data after submission.
			let overlays = (!list.overlays.is_empty()).then_some(list);
			Ok((ticket, overlays))
		});
		if let Some((ticket, overlays)) = previous {
			let t = Instant::now();
			free = Some(ticket.color(&r.gpu, &mut pixels, overlays.as_ref())?);
			let read = t.elapsed().as_secs_f64() * 1000.0;
			report.read_ms += read;
			report.draw_ms += read;
			pixels = sink.submit(report.frames, pixels)?;
			report.frames += 1;
		}
		// A later source error must not discard an earlier valid frame.
		previous = next.transpose()?;
	}
	sink.end()?;
	Ok(report)
}
