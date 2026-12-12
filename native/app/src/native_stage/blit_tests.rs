//! Read the same stage pass used by the window into an offscreen texture.
use super::*;
use cc_gpu::frame::Target;
use wgpu::{TextureFormat, TextureUsages as Uses};

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const SIZE: (u32, u32) = (58, 44);

fn texture(gpu: &Gpu, size: (u32, u32), usage: Uses) -> wgpu::Texture {
	gpu.device.create_texture(&wgpu::TextureDescriptor {
		label: None,
		size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: FORMAT,
		usage,
		view_formats: &[],
	})
}

fn picture(gpu: &Gpu, scaled: bool) -> Picture {
	let frame = Frame { drawn: Target { width: 74, height: 46 }, x: 9, y: 4, shown: Target { width: 47, height: 33 } };
	let (size, usage) = if scaled { ((37, 23), Uses::COPY_SRC) } else { ((74, 46), Uses::TEXTURE_BINDING) };
	let texture = texture(gpu, size, usage | Uses::COPY_DST);
	let data = [0u8, 0, 255, 255].repeat((size.0 * size.1) as usize);
	gpu.queue.write_texture(
		texture.as_image_copy(),
		&data,
		wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.0), rows_per_image: Some(size.1) },
		texture.size(),
	);
	Picture { texture: texture.into(), layer: None, frame, viewport: [2.0, 6.0, 47.0, 33.0] }
}

fn layer(x: u32, y: u32, w: u32, h: u32) -> Layer {
	Layer { x, y, width: w, height: h, rgba: [128, 0, 0, 128].repeat((w * h) as usize) }
}

#[test]
fn cropped_overlays_keep_their_pixels_during_camera_navigation() {
	let Ok(gpu) = Gpu::headless() else { return };
	let mut blit = Blit::new(&gpu.device);
	let dst = texture(&gpu, SIZE, Uses::RENDER_ATTACHMENT | Uses::COPY_SRC);
	let view = dst.create_view(&Default::default());
	for scaled in [false, true] {
		let mut p = picture(&gpu, scaled);
		// Clip, shrink, clear, grow, and move the overlay completely off the shown window.
		for next in [Some(layer(7, 3, 15, 17)), Some(layer(22, 18, 1, 2)), None, Some(layer(19, 15, 42, 4)), Some(layer(65, 42, 9, 4))] {
			p.layer = next;
			blit.draw(&gpu, &view, FORMAT, Some(&p));
			let bytes = gpu.read_rgba(&dst, SIZE.0, SIZE.1);
			for y in 0..SIZE.1 {
				for x in 0..SIZE.0 {
					let at = (x.saturating_sub(2) + p.frame.x, y.saturating_sub(6) + p.frame.y);
					let expected = if !(2..49).contains(&x) || !(6..39).contains(&y) {
						[0, 0, 0, 0]
					} else if p.layer.as_ref().is_some_and(|l| (l.x..l.x + l.width).contains(&at.0) && (l.y..l.y + l.height).contains(&at.1)) {
						[128, 0, 127, 255]
					} else {
						[0, 0, 255, 255]
					};
					let i = ((y * SIZE.0 + x) * 4) as usize;
					assert_eq!(bytes[i..i + 4], expected, "at ({x}, {y}), scaled={scaled}");
				}
			}
		}
	}
	blit.draw(&gpu, &view, FORMAT, None);
	assert!(gpu.read_rgba(&dst, SIZE.0, SIZE.1).iter().all(|b| *b == 0));
	println!("stage overlays matched at both resolutions on {}", gpu.info().name);
}
