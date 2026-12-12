//! The page and native stage share the same full-resolution overlay pixels.
use crate::Gpu;

/// Premultiplied RGBA rows, top first. The origin is in the full drawing,
/// independent of the size at which the 3D picture was rendered.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
	pub x: u32,
	pub y: u32,
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// A sampled texture that grows with the overlay. The shader must use the
/// returned bounds, since pixels outside them can belong to an older frame.
pub struct LayerTexture {
	texture: wgpu::Texture,
	view: wgpu::TextureView,
}

impl LayerTexture {
	pub fn new(device: &wgpu::Device) -> Self {
		Self::allocate(device, 1, 1)
	}

	fn allocate(device: &wgpu::Device, width: u32, height: u32) -> Self {
		let texture = device.create_texture(&wgpu::TextureDescriptor {
			label: Some("present overlays"),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Rgba8Unorm,
			usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
			view_formats: &[],
		});
		let view = texture.create_view(&Default::default());
		Self { texture, view }
	}

	/// Upload only this frame's rectangle and return [left, top, width, height].
	pub fn upload(&mut self, gpu: &Gpu, layer: Option<&Layer>) -> [i32; 4] {
		let Some(l) = layer else { return [0; 4] };
		let (w, h) = (l.width, l.height);
		let bytes = w.checked_mul(4).and_then(|stride| stride.checked_mul(h));
		if w == 0 || h == 0 || bytes.map(|n| n as usize) != Some(l.rgba.len()) {
			return [0; 4];
		}
		let old = self.texture.size();
		if w > old.width || h > old.height {
			self.texture.destroy();
			*self = Self::allocate(&gpu.device, w.max(old.width), h.max(old.height));
		}
		gpu.queue.write_texture(
			self.texture.as_image_copy(),
			&l.rgba,
			wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
			wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
		);
		[l.x as i32, l.y as i32, w as i32, h as i32]
	}

	pub fn view(&self) -> &wgpu::TextureView {
		&self.view
	}
}
