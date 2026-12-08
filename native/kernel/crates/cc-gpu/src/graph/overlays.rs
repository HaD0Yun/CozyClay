//! Slot `overlays` of the pass graph (after the read-back). Owner: lane bind-export (PORT-BIND.md).
//!
//! Lays the list's overlays (`frame::Overlay`) on the read-back picture, in list order: lines, points and fills
//! (`overlay::composite`, the editor furniture's handles), then text and images as pictures blended by their alpha.
//! A text is the furniture's DOM label in the JS (drei `Html`, centred on its point): its lettering
//! (`lettering::flat_card`) is centred on `at`. An image (a second picture, the shot inset) is placed by its top left
//! corner at `at` on the screen, centred on `at` in the world, scaled to `size_px` (bilinear). An exported picture has
//! none (the capture camera's gizmo layer is off; picture.rs clears them).
use crate::frame::{DrawList, Overlay, Pixels, Texture};

/// Blends `tex` (sRGB bytes, straight alpha) over `pixels` with its top left corner at (`x`, `y`), scaled to `w` x `h`
/// pixels.
fn lay(pixels: &mut Pixels, tex: &Texture, x: f32, y: f32, w: f32, h: f32) {
	if tex.width == 0 || tex.height == 0 || !(w > 0.0 && h > 0.0) {
		return;
	}
	let (pw, ph) = (pixels.width as i64, pixels.height as i64);
	let (x0, y0) = ((x.floor() as i64).max(0), (y.floor() as i64).max(0));
	let (x1, y1) = (((x + w).ceil() as i64).min(pw), ((y + h).ceil() as i64).min(ph));
	let same = (w - tex.width as f32).abs() < 1e-3 && (h - tex.height as f32).abs() < 1e-3 && x.fract() == 0.0 && y.fract() == 0.0;
	let texel = |tx: i64, ty: i64| -> [f32; 4] {
		let (tx, ty) = (tx.clamp(0, tex.width as i64 - 1) as usize, ty.clamp(0, tex.height as i64 - 1) as usize);
		let i = (ty * tex.width as usize + tx) * 4;
		[tex.rgba[i] as f32, tex.rgba[i + 1] as f32, tex.rgba[i + 2] as f32, tex.rgba[i + 3] as f32]
	};
	for py in y0..y1 {
		for px in x0..x1 {
			let src = if same {
				let (tx, ty) = (px - x as i64, py - y as i64);
				if tx < 0 || ty < 0 || tx >= tex.width as i64 || ty >= tex.height as i64 {
					continue;
				}
				texel(tx, ty)
			} else {
				// the pixel's centre in texels, bilinear
				let u = (px as f32 + 0.5 - x) / w * tex.width as f32 - 0.5;
				let v = (py as f32 + 0.5 - y) / h * tex.height as f32 - 0.5;
				if u < -0.5 || v < -0.5 || u > tex.width as f32 - 0.5 || v > tex.height as f32 - 0.5 {
					continue;
				}
				let (fu, fv) = (u.floor(), v.floor());
				let (a, b) = (u - fu, v - fv);
				let (iu, iv) = (fu as i64, fv as i64);
				let (t00, t10, t01, t11) = (texel(iu, iv), texel(iu + 1, iv), texel(iu, iv + 1), texel(iu + 1, iv + 1));
				std::array::from_fn(|k| (t00[k] * (1.0 - a) + t10[k] * a) * (1.0 - b) + (t01[k] * (1.0 - a) + t11[k] * a) * b)
			};
			let alpha = src[3] / 255.0;
			if alpha <= 0.0 {
				continue;
			}
			let i = ((py * pw + px) * 4) as usize;
			for k in 0..3 {
				let dst = pixels.rgba[i + k] as f32;
				pixels.rgba[i + k] = (src[k] * alpha + dst * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8;
			}
			let da = pixels.rgba[i + 3] as f32 / 255.0;
			pixels.rgba[i + 3] = ((alpha + da * (1.0 - alpha)) * 255.0).round().clamp(0.0, 255.0) as u8;
		}
	}
}

pub fn compose(pixels: &mut Pixels, list: &DrawList) {
	if list.overlays.is_empty() {
		return;
	}
	crate::overlay::composite(pixels, &list.overlays, &list.camera);
	let (w, h) = (pixels.width, pixels.height);
	for o in &list.overlays {
		match o {
			Overlay::Text { space, at, text, size_px, color, .. } => {
				let Some(p) = crate::overlay::to_pixels(&list.camera, w, h, *space, *at) else { continue };
				let Some(tex) = super::lettering::flat_card(text, *size_px, *color) else { continue };
				let (tw, th) = (tex.width as f32, tex.height as f32);
				lay(pixels, &tex, (p[0] - tw / 2.0).round(), (p[1] - th / 2.0).round(), tw, th);
			}
			Overlay::Image { space, at, size_px, texture, .. } => {
				let Some(p) = crate::overlay::to_pixels(&list.camera, w, h, *space, *at) else { continue };
				let Some(tex) = list.textures.get(texture.0 as usize) else { continue };
				let (x, y) = match space {
					crate::frame::Space::Screen => (p[0], p[1]),
					crate::frame::Space::World => (p[0] - size_px[0] / 2.0, p[1] - size_px[1] / 2.0),
				};
				lay(pixels, tex, x, y, size_px[0], size_px[1]);
			}
			_ => {}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::frame::*;

	fn list(overlays: Vec<Overlay>, textures: Vec<Texture>) -> DrawList {
		let cam = Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], projection: Projection::Perspective { fov_y_deg: 50.0, aspect: 1.0, near: 0.1, far: 10.0, zoom: 1.0 }, lens: None, frame_aspect: None };
		DrawList {
			meshes: vec![],
			textures,
			materials: vec![],
			items: vec![],
			lights: vec![],
			camera: cam,
			look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
			overlays,
			layer: Layer::ViewOnly,
			ext: Default::default(),
		}
	}

	#[test]
	fn a_label_is_lettered_on_the_picture() {
		let mut px = Pixels { width: 64, height: 64, rgba: vec![0; 64 * 64 * 4] };
		compose(&mut px, &list(vec![Overlay::Text { space: Space::Screen, at: [32.0, 32.0, 0.0], text: "AB".into(), size_px: 16.0, color: [1.0; 4], pick: PickId(0) }], vec![]));
		let lit: Vec<usize> = px.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[0] > 128).map(|(i, _)| i).collect();
		assert!(lit.len() > 30, "{} pixels lettered", lit.len());
		// centred on its point
		let mean_x = lit.iter().map(|i| (i % 64) as f64).sum::<f64>() / lit.len() as f64;
		assert!((mean_x - 32.0).abs() < 4.0, "{mean_x}");
	}

	#[test]
	fn an_image_is_laid_at_its_corner() {
		let tex = Texture { width: 2, height: 2, rgba: vec![255; 16], srgb: true, wrap: [Wrap::Clamp; 2], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 };
		let mut px = Pixels { width: 16, height: 16, rgba: vec![0; 16 * 16 * 4] };
		compose(&mut px, &list(vec![Overlay::Image { space: Space::Screen, at: [4.0, 4.0, 0.0], size_px: [4.0, 4.0], texture: TextureId(0), pick: PickId(0) }], vec![tex]));
		let lit: Vec<(usize, usize)> = px.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[0] == 255).map(|(i, _)| (i % 16, i / 16)).collect();
		assert_eq!(lit.len(), 16);
		assert!(lit.iter().all(|&(x, y)| (4..8).contains(&x) && (4..8).contains(&y)));
	}
}
