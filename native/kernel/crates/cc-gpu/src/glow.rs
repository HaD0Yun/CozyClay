//! Object glow (emissive and halo).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/object-glow.js 139 (hasGlow, placeObjectGlow)`
//!
//! Measured by: the glow nodes of objects with glow in the dumps.
//!
//! A glow is two parts: an emissive colour on every lit material the record draws (and those meshes stop casting
//! shadows), and an additive camera-facing halo sprite. [`glow_plan`] gives every number `placeObjectGlow` sets;
//! [`object_glow`] the halo as a fragment in the record's group frame (the caller multiplies the group's world matrix
//! in; the materials' emissive is [`GlowPlan::emissive`]).
use crate::fragment::Fragment;
use crate::frame::{Blend, Filter, Item, Layer, Material, MaterialBase, Mesh, MeshId, MaterialId, PickId, Side, Texture, TextureId, Topology, Wrap};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::Value;

/// Halo brightness per unit of glow intensity.
pub const HALO_GAIN: f64 = 0.2;
/// Radius used for a record with no size of its own (a light, an Empty), metres.
pub const POINT_RADIUS: f64 = 0.02;
/// The halo texture's side.
pub const HALO_SIZE: usize = 64;

/// `haloTexture()`'s bytes: a white disc whose alpha is a bright core over a long soft tail (RGBA8, row 0 first).
pub fn halo_pixels() -> Vec<u8> {
	let size = HALO_SIZE;
	let mut data = vec![0u8; size * size * 4];
	let half = (size / 2) as f64;
	for y in 0..size {
		for x in 0..size {
			let r = (x as f64 + 0.5 - half).hypot(y as f64 + 0.5 - half) / half;
			let tail = if r >= 1.0 { 0.0 } else { (1.0 - r).powf(1.6) };
			let alpha = 1f64.min(0.7 * (-((r / 0.25).powi(2))).exp() + 0.5 * tail);
			let i = (y * size + x) * 4;
			// Uint8Array.set of Math.round(alpha * 255)
			data[i..i + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0 + 0.5).floor() as u8]);
		}
	}
	data
}

/// `haloTexture()` as a list texture (frame rows top first; the JS buffer's row 0 is uv y 0, so its last row comes
/// first), linear filtering: the map a halo sprite of the video's list carries (cc-view's halo material names no
/// texture; the list maker puts this one on a `SpriteMaterial` of `src/object-glow.js#makeHalo`).
pub fn halo_texture() -> Texture {
	let mut rgba = halo_pixels();
	crate::measure::flip_rows(&mut rgba, HALO_SIZE as u32, HALO_SIZE as u32);
	Texture { width: HALO_SIZE as u32, height: HALO_SIZE as u32, rgba, srgb: false, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

/// What `placeObjectGlow(group, object, gain)` sets for one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct GlowPlan {
	/// every lit material of the record: emissive (linear) and emissiveIntensity
	pub emissive: [f64; 3],
	pub emissive_intensity: f64,
	pub halo_visible: bool,
	/// the halo's local position and scale in the record's group
	pub halo_position: [f64; 3],
	pub halo_scale: [f64; 3],
	/// the halo material's colour (linear)
	pub halo_color: [f64; 3],
}

/// The record's group scale (props.jsx: scaleX, scaleY, scaleZ; 1 when absent).
pub fn group_scale(object: &Value) -> [f64; 3] {
	let s = |k: &str| object.get(k).and_then(Value::as_f64).unwrap_or(1.0);
	[s("scaleX"), s("scaleY"), s("scaleZ")]
}

/// `recordSphere(object, scale)`: the centre height (local) and radius (world).
pub fn record_sphere(object: &Value, scale: [f64; 3]) -> (f64, f64) {
	let n = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(0.0);
	let width = n(object.path(&["footprint", "width"])) * scale[0].abs();
	let height = n(object.get("height")) * scale[1].abs();
	let depth = n(object.path(&["footprint", "depth"])) * scale[2].abs();
	let radius = width.max(height).max(depth) / 2.0;
	(n(object.get("height")) / 2.0, if radius > 0.0 { radius } else { POINT_RADIUS })
}

/// The glow of `object` at `gain` with the record's group scale; None when the record has no glow (`placeObjectGlow`
/// then clears what an earlier frame set: each material's own emissive back, shadows back, the halo dropped).
pub fn glow_plan(object: &Value, gain: f64, scale: [f64; 3]) -> Option<GlowPlan> {
	let glow = object.get("glow").filter(|g| !g.is_null() && g.as_bool() != Some(false))?;
	let color = glow.get("color").and_then(Value::as_str).and_then(crate::material_look::color_of).unwrap_or([1.0; 3]);
	let n = |k: &str| glow.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let strength = n("intensity") * gain;
	let (centre_y, radius) = record_sphere(object, scale);
	let size = 2.0 * radius * n("halo") * gain;
	let div = |s: f64| if s.abs() != 0.0 { s.abs() } else { 1.0 };
	Some(GlowPlan {
		emissive: color,
		emissive_intensity: strength,
		halo_visible: size > 0.0 && strength > 0.0,
		halo_position: [0.0, centre_y, 0.0],
		halo_scale: [size / div(scale[0]), size / div(scale[1]), 1.0],
		halo_color: color.map(|c| c * (HALO_GAIN * strength)),
	})
}

/// `placeObjectGlow(group, object, gain)`: the halo part for one object record at `gain`, in the record's group
/// frame (one sprite item; empty when the record has no glow).
pub fn object_glow(object: &Value, gain: f64) -> Fragment {
	let Some(plan) = glow_plan(object, gain, group_scale(object)) else { return Fragment::default() };
	let texture = halo_texture();
	let base = MaterialBase { opacity: 1.0, transparent: true, side: Side::Front, blend: Blend::Additive, depth_test: true, depth_write: false, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: false };
	let c = plan.halo_color;
	let material = Material::Sprite { base, color: [c[0] as f32, c[1] as f32, c[2] as f32], map: Some(TextureId(0)), size_attenuation: true };
	// three's Sprite geometry: a unit quad centred on the origin
	let mesh = Mesh {
		positions: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]],
		uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
		indices: vec![0, 1, 2, 0, 2, 3],
		topology: Some(Topology::Triangles),
		..Default::default()
	};
	let (p, s) = (plan.halo_position, plan.halo_scale);
	let transform = [s[0] as f32, 0.0, 0.0, 0.0, 0.0, s[1] as f32, 0.0, 0.0, 0.0, 0.0, s[2] as f32, 0.0, p[0] as f32, p[1] as f32, p[2] as f32, 1.0];
	let item = Item { mesh: MeshId(0), transform, materials: vec![MaterialId(0)], pick: PickId(0), pick_sub: 0, visible: plan.halo_visible, cast_shadow: false, receive_shadow: false, outline: false, render_order: 2, layer: Layer::Both };
	Fragment { meshes: vec![mesh], textures: vec![texture], materials: vec![material], items: vec![item], lights: vec![] }
}

// ---------------------------------------------------------------------------------------------------------------
// The check

fn invert_affine(m: &[f64; 16]) -> Option<[f64; 16]> {
	let o = crate::order::invert(m);
	o.iter().all(|x| x.is_finite()).then_some(o)
}

fn mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
	crate::order::mul(a, b)
}

/// Every glow halo in the first dump of every capture, and the lit materials of its record's meshes, against
/// [`glow_plan`]. The glow's gain (the take's level times a light's flicker, from the timeline and the light group)
/// is not in the record: it is read from the materials' emissiveIntensity over `glow.intensity`, and every other
/// number (the emissive colour, the halo's place, scale, visibility and colour, the meshes casting no shadow, the
/// halo texture's bytes) must then follow from it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	let mut out = vec![];
	let halo = halo_pixels();
	for (doc, name) in inputs.captures() {
		// a data pass hides the halo (render-passes.js: userData.beautyOnly), and its dump holds it hidden
		if name.starts_with("pass-") {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Some(dump) = cap.dump.as_ref() else { continue };
		let halos: Vec<_> = dump.nodes.iter().filter(|n| n.rec.get("userData").and_then(|u| u.get("glowHalo")).and_then(Value::as_bool) == Some(true)).collect();
		if halos.is_empty() {
			continue;
		}
		let Ok(document) = cap.document(inputs.corpus()) else { continue };
		let Some(scene) = crate::trace::active_scene(&document) else { continue };
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		for h in halos {
			let crate::trace::Owner::Object(id) = &h.owner else { continue };
			let case = format!("{doc}/{name} glow {id}");
			let Some(object) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())) else {
				out.push(CaseResult::differs(case, "no record of the halo's owner"));
				continue;
			};
			let Some(glow) = object.get("glow").filter(|g| !g.is_null()) else {
				out.push(CaseResult::differs(case, "a halo on a record with no glow"));
				continue;
			};
			let Some(parent) = h.parent.and_then(|p| dump.nodes.iter().find(|n| n.id == p)) else { continue };
			// the record's meshes: the parent group's subtree on layer 0
			let mut subtree = vec![parent.id];
			for n in &dump.nodes {
				if n.parent.is_some_and(|p| subtree.contains(&p)) {
					subtree.push(n.id);
				}
			}
			let meshes: Vec<_> = dump.nodes.iter().filter(|n| subtree.contains(&n.id) && n.id != h.id && n.kind.contains("Mesh") && n.layers & 1 != 0).collect();
			let mut lit = vec![];
			for m in &meshes {
				for u in &m.materials {
					if let Some(mat) = cap.material(u) {
						if mat.color("emissive").is_some() {
							lit.push((m, mat));
						}
					}
				}
			}
			let intensity = glow.get("intensity").and_then(Value::as_f64).unwrap_or(0.0);
			let hm = h.materials.first().and_then(|u| cap.material(u));
			// a halo with no recorded material on a record with no lit mesh carries no number to read the gain from
			if lit.is_empty() && hm.is_none() {
				continue;
			}
			// the gain from the materials' intensity, or from the halo's colour when the record draws none
			let gain = match lit.first() {
				Some((_, mat)) if intensity != 0.0 => mat.num("emissiveIntensity").unwrap_or(0.0) / intensity,
				_ => {
					let c = glow.get("color").and_then(Value::as_str).and_then(crate::material_look::color_of).unwrap_or([1.0; 3]);
					let hc = hm.and_then(|m| m.color("color")).unwrap_or([0.0; 3]);
					let k = (0..3).max_by(|a, b| c[*a].total_cmp(&c[*b])).unwrap();
					if c[k] * intensity * HALO_GAIN != 0.0 { hc[k] / (c[k] * intensity * HALO_GAIN) } else { 0.0 }
				}
			};
			let scale = group_scale(object);
			let Some(plan) = glow_plan(object, gain, scale) else { continue };
			let mut why: Option<String> = None;
			let mut note = |w: String| {
				why.get_or_insert(w);
			};
			for (m, mat) in &lit {
				let e = mat.color("emissive").unwrap();
				if !(0..3).all(|i| same_num(e[i], plan.emissive[i])) {
					note(format!("emissive of node {}: js {e:?}, port {:?}", m.id, plan.emissive));
				}
				if !mat.num("emissiveIntensity").is_some_and(|x| same_num(x, plan.emissive_intensity)) {
					note(format!("emissiveIntensity of node {}: js {:?}, port {}", m.id, mat.num("emissiveIntensity"), plan.emissive_intensity));
				}
				if m.cast_shadow {
					note(format!("node {} casts a shadow while glowing", m.id));
				}
			}
			// the viewport's occlusion draw (a camera view offset, depth texture target) hides beauty-only nodes; such a
			// dump is not the capture's own draw (port/picture-core.md, the order check)
			let viewport = dump.camera.get("view").is_some_and(|v| v.get("enabled").and_then(Value::as_bool) == Some(true));
			if !viewport && h.visible != plan.halo_visible {
				note(format!("halo visible: js {}, port {}", h.visible, plan.halo_visible));
			}
			if let Some(hm) = hm {
				let c = hm.color("color").unwrap_or([f64::NAN; 3]);
				if !(0..3).all(|i| same_num(c[i], plan.halo_color[i])) {
					note(format!("halo colour: js {c:?}, port {:?}", plan.halo_color));
				}
				if hm.num("blending") != Some(2.0) || hm.bool("depthWrite") != Some(false) || hm.bool("transparent") != Some(true) || hm.bool("fog") != Some(false) {
					note("halo material state (additive, transparent, no depth write, no fog)".into());
				}
				match hm.texture("map").and_then(|t| t.texels()) {
					Some((w, ht, blob)) if w as usize == HALO_SIZE && ht as usize == HALO_SIZE => match blob.bytes(&cap.run) {
						Ok(bytes) if bytes == halo => {}
						Ok(bytes) => note(format!("halo texture: {} of {} bytes differ", bytes.iter().zip(&halo).filter(|(a, b)| a != b).count(), halo.len())),
						Err(e) => note(format!("halo texture: {e}")),
					},
					Some((w, ht, _)) => note(format!("halo texture {w} x {ht}")),
					None => {}
				}
			}
			// the halo's world matrix: the group's times the local place and scale (a sprite turns to the camera at draw)
			let (p, s) = (plan.halo_position, plan.halo_scale);
			let local = [s[0], 0.0, 0.0, 0.0, 0.0, s[1], 0.0, 0.0, 0.0, 0.0, s[2], 0.0, p[0], p[1], p[2], 1.0];
			// a text record's size is laid out again when the page loads it (text-record.js textRecord, picture-figure's
			// text_layout); the saved footprint can be an older layout's, so its halo's size is not checked here
			let text = object.get("renderer").and_then(Value::as_str) == Some("text");
			if !text && invert_affine(&parent.matrix_world).is_some() {
				let want = mul(&parent.matrix_world, &local);
				let span = want.iter().fold(1f64, |a, x| a.max(x.abs()));
				if let Some(k) = (0..16).find(|&k| (want[k] - h.matrix_world[k]).abs() > 1e-5 * span) {
					note(format!("halo matrix [{k}]: js {}, port {}", h.matrix_world[k], want[k]));
				}
			}
			out.push(match why {
				None => CaseResult::same(format!("{case} (gain {gain:.4}, {} lit materials{})", lit.len(), if text { ", halo size not checked: text layout" } else { "" })),
				Some(w) => CaseResult::differs(case, w),
			});
		}
	}
	out
}

#[cfg(test)]
mod tests {
	//! The glow half of the place pass test/bus/verify-object-look.mjs ran on the three.js stage: the take's level
	//! (the gain) scales the emissive and the halo; level 0 hides the halo; no glow is nothing to draw.
	use super::*;

	#[test]
	fn the_gain_scales_glow_and_halo() {
		let ember = cc_doc::json::parse(r##"{"id":"ember","renderer":"sphere","height":1,"footprint":{"width":1,"depth":1},"scaleX":0.01,"scaleY":0.01,"scaleZ":0.01,"glow":{"color":"#ff4a1a","intensity":6,"halo":3}}"##).unwrap();
		let scale = group_scale(&ember);
		let full = glow_plan(&ember, 1.0, scale).unwrap();
		assert_eq!(full.emissive_intensity, 6.0);
		assert!((full.halo_scale[0] - 2.0 * 0.005 * 3.0 / 0.01).abs() < 1e-9, "the halo is 3 x the 5 mm radius: {:?}", full.halo_scale);
		assert!(full.halo_visible);
		let half = glow_plan(&ember, 0.5, scale).unwrap();
		assert_eq!((half.emissive_intensity, half.halo_scale[0]), (full.emissive_intensity / 2.0, full.halo_scale[0] / 2.0));
		let double = glow_plan(&ember, 2.0, scale).unwrap();
		assert_eq!((double.emissive_intensity, double.halo_scale[0]), (full.emissive_intensity * 2.0, full.halo_scale[0] * 2.0));
		let none = glow_plan(&ember, 0.0, scale).unwrap();
		assert_eq!((none.emissive_intensity, none.halo_visible), (0.0, false), "level 0 is dark");
		let mut plain = ember.clone();
		plain.set("glow", Value::Null);
		assert!(glow_plan(&plain, 1.0, scale).is_none(), "no glow: nothing is drawn of it");
	}
}
