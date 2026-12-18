//! Lettering (PORT-BIND.md). Owner: lane bind-export.
//!
//! The flat lettering of text objects (text-object.jsx `flatTexture`: the page draws it into a canvas with the
//! browser's fonts) as the card's texture, drawn here from the bundled typeface (`text.rs`, the outlines the solid
//! letters use), antialiased by cover; and the lettering of `frame::Overlay::Text` (the editor furniture's labels,
//! DOM text in the JS) laid on a picture by `overlays.rs`. The browser's fonts cannot be reproduced outside it: this is
//! a change taken from Rust (PORT-BIND.md policy), measured by glyph cover against the page's canvas
//! (`text::glyph_f1`).
use crate::frame::{DrawList, Filter, Material, PickId, Rgba, Side, Texture, TextureId, Wrap};
use crate::text;
use cc_doc::json::Value;

/// A texture of lettering: sRGB, clamped, linear filter (three's CanvasTexture with `SRGBColorSpace`).
fn texture(width: u32, height: u32, rgba: Vec<u8>) -> Texture {
	Texture { width, height, rgba, srgb: true, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

/// A label's lettering: `text` (lines split at `\n`) at `size_px` pixels to the em, each line centred, in `color`
/// (linear, its alpha times the cover), on clear; one pixel of margin round it. `None` for blank text or no size.
pub fn flat_card(text: &str, size_px: f32, color: Rgba) -> Option<Texture> {
	if text.trim().is_empty() || !(size_px > 0.0) || !size_px.is_finite() {
		return None;
	}
	let px = size_px as f64;
	let (ascent, descent) = text::em_box();
	let pitch = (ascent + descent) * px;
	let lines: Vec<&str> = text.split('\n').collect();
	let mut scratch = Vec::new();
	let widths: Vec<f64> = lines.iter().map(|l| text::glyph_edges(l, px, 0.0, 0.0, &mut scratch)).collect();
	let width = widths.iter().copied().fold(0.0, f64::max);
	let (w, h) = ((width + 2.0).ceil().max(2.0) as u32, (pitch * lines.len() as f64 + 2.0).ceil().max(2.0) as u32);
	let mut edges = Vec::new();
	for (i, line) in lines.iter().enumerate() {
		let x = (w as f64 - widths[i]) / 2.0;
		let baseline = 1.0 + ascent * px + i as f64 * pitch;
		text::glyph_edges(line, px, x, baseline, &mut edges);
	}
	let enc = |c: f32| (crate::output::srgb_encode(c.clamp(0.0, 1.0)) * 255.0).round() as u8;
	let mut rgba = text::alpha_rgba(&text::coverage(&edges, w, h), [enc(color[0]), enc(color[1]), enc(color[2])]);
	let a = color[3].clamp(0.0, 1.0);
	if a < 1.0 {
		for p in rgba.chunks_exact_mut(4) {
			p[3] = (p[3] as f32 * a).round() as u8;
		}
	}
	Some(texture(w, h, rgba))
}

/// The card texture of a text record drawn as flat lettering (`flatTexture`: white on clear, the measured box at
/// CAP_PIXELS per capital height); `None` for solid letters.
pub fn card_texture(object: &Value) -> Option<Texture> {
	let tm = text::text_meshes(object, true);
	tm.flat.map(|(w, h, rgba)| texture(w, h, rgba))
}

/// Lays each flat text card's lettering on its material, as FlatText's material has it (`map` the card texture,
/// `alphaTest` 0.15, both sides): an item is a card when `owner` names a text record of `objects` drawn flat, and
/// its standard material has no map yet. Answers the count of cards lettered.
pub fn letter_cards(list: &mut DrawList, objects: &[Value], owner: &dyn Fn(PickId) -> Option<String>) -> usize {
	let mut made: Vec<(String, Option<TextureId>)> = Vec::new();
	let mut lettered = 0;
	for i in 0..list.items.len() {
		let Some(id) = owner(list.items[i].pick) else { continue };
		let tex = match made.iter().find(|(k, _)| *k == id) {
			Some((_, t)) => *t,
			None => {
				let t = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())).filter(|o| o.get("renderer").and_then(Value::as_str) == Some("text")).and_then(card_texture).map(|t| {
					list.textures.push(t);
					TextureId(list.textures.len() as u32 - 1)
				});
				made.push((id, t));
				t
			}
		};
		let Some(tex) = tex else { continue };
		let mut any = false;
		for m in list.items[i].materials.clone() {
			if let Some(Material::Standard { base, map, .. }) = list.materials.get_mut(m.0 as usize) {
				if map.is_none() {
					*map = Some(tex);
					base.alpha_test = 0.15;
					base.side = Side::Double;
					any = true;
				}
			}
		}
		lettered += any as usize;
	}
	lettered
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_label_has_lettering_in_its_colour() {
		let t = flat_card("AB", 12.0, [1.0, 0.0, 0.0, 1.0]).unwrap();
		let inked = t.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
		assert!(inked > 20, "{inked} pixels inked");
		assert!(t.rgba.chunks_exact(4).filter(|p| p[3] > 0).all(|p| p[0] == 255 && p[1] == 0 && p[2] == 0));
		assert!(flat_card("  ", 12.0, [1.0; 4]).is_none());
	}

	#[test]
	fn a_flat_card_is_lettered_once() {
		let object = cc_doc::json::parse(r##"{"id":"t1","renderer":"text","text":{"value":"Hi","size":0.3,"depth":0},"color":"#ff0000"}"##).unwrap();
		let tex = card_texture(&object).unwrap();
		assert!(tex.rgba.chunks_exact(4).any(|p| p[3] == 255));
		let solid = cc_doc::json::parse(r##"{"id":"t2","renderer":"text","text":{"value":"Hi","size":0.3,"depth":0.1}}"##).unwrap();
		assert!(card_texture(&solid).is_none());
	}
}
