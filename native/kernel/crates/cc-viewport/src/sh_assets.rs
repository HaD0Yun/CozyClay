//! Lane sh-assets: the imported model's and the picture card's materials (cc-view `scene::sh_assets`) as cc-gpu
//! materials, each picture added to the list once; and, in the page, the module's doors for the asset bytes (the
//! page's asset store is IndexedDB, read by `src/kernel/sh-assets.js`, which also decodes the pictures).
//!
//! A material keeps three's class: `MeshStandardMaterial`, `MeshPhysicalMaterial` and `MeshBasicMaterial` become the
//! same cc-gpu kinds, `LineBasicMaterial` a line and `PointsMaterial` a basic material over points. cc-gpu has no
//! Phong program: an OBJ file's `MeshPhongMaterial` (white, shininess 30) is drawn as a standard material of
//! roughness sqrt(2 / (30 + 2)) = 0.25, metalness 0 (a change listed in PORT-sh-assets.md).
use cc_gpu::frame::*;
use cc_view::scene::sh_assets::{texture, CUTOUT_PROGRAM, MESH_PROGRAM};

fn uniform<'a>(uniforms: &'a [(String, Param)], key: &str) -> Option<&'a Param> {
	uniforms.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}
fn ufloat(uniforms: &[(String, Param)], key: &str, d: f32) -> f32 {
	match uniform(uniforms, key) {
		Some(Param::Float(x)) => *x,
		_ => d,
	}
}
fn ubool(uniforms: &[(String, Param)], key: &str, d: bool) -> bool {
	match uniform(uniforms, key) {
		Some(Param::Bool(b)) => *b,
		_ => d,
	}
}
fn ucolor(uniforms: &[(String, Param)], key: &str, d: Rgb) -> Rgb {
	match uniform(uniforms, key) {
		Some(Param::Vec3(c)) => *c,
		Some(Param::Floats(f)) if f.len() == 3 => [f[0], f[1], f[2]],
		_ => d,
	}
}

thread_local! {
	/// A slot's name in a list's dedupe table (one leaked name per slot, made once).
	static NAMES: std::cell::RefCell<Vec<(usize, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn slot_name(slot: usize) -> &'static str {
	NAMES.with(|n| {
		let mut n = n.borrow_mut();
		if let Some((_, s)) = n.iter().find(|(k, _)| *k == slot) {
			return *s;
		}
		let s: &'static str = Box::leak(format!("sh-assets {slot}").into_boxed_str());
		n.push((slot, s));
		s
	})
}

/// The cc-gpu material of an imported model's or a picture card's material (`program` one of the two this lane
/// names), or `None` for any other program. `kind` is three's class; `seen` dedupes a list's textures.
pub fn material(base: &MaterialBase, program: &str, uniforms: &[(String, Param)], kind: &str, textures: &mut Vec<Texture>, seen: &mut Vec<(&'static str, TextureId)>) -> Option<Material> {
	if program != MESH_PROGRAM && program != CUTOUT_PROGRAM {
		return None;
	}
	let mut base = base.clone();
	base.alpha_test = ufloat(uniforms, "alphaTest", 0.0);
	base.side = match ufloat(uniforms, "side", 0.0) as u32 {
		1 => Side::Back,
		2 => Side::Double,
		_ => Side::Front,
	};
	let map = match uniform(uniforms, "map") {
		Some(Param::Float(s)) if *s >= 0.0 => {
			let slot = *s as usize;
			let name = slot_name(slot);
			match seen.iter().find(|(n, _)| *n == name) {
				Some((_, id)) => Some(*id),
				None => texture(slot).map(|t| {
					textures.push((*t).clone());
					let id = TextureId(textures.len() as u32 - 1);
					seen.push((name, id));
					id
				}),
			}
		}
		_ => None,
	};
	let color = ucolor(uniforms, "color", [1.0; 3]);
	let roughness = ufloat(uniforms, "roughness", 1.0);
	let metalness = ufloat(uniforms, "metalness", 0.0);
	let emissive = ucolor(uniforms, "emissive", [0.0; 3]);
	let emissive_intensity = ufloat(uniforms, "emissiveIntensity", 1.0);
	let flat_shading = ubool(uniforms, "flatShading", false);
	Some(match kind {
		"MeshPhysicalMaterial" => Material::Physical {
			base,
			color,
			roughness,
			metalness,
			emissive,
			emissive_intensity,
			flat_shading,
			map,
			clearcoat: 0.0,
			clearcoat_roughness: 0.0,
			transmission: ufloat(uniforms, "transmission", 0.0),
			thickness: ufloat(uniforms, "thickness", 0.0),
			ior: ufloat(uniforms, "ior", 1.5),
			sheen: 0.0,
			sheen_color: [0.0; 3],
		},
		"MeshBasicMaterial" | "PointsMaterial" => Material::Basic { base, color, map },
		"LineBasicMaterial" => Material::Line { base, color, width: 1.0 },
		"MeshPhongMaterial" => Material::Standard { base, color, roughness: (2.0f32 / 32.0).sqrt(), metalness: 0.0, emissive, emissive_intensity, flat_shading, map, normal_map: None, roughness_map: None, env_map_intensity: 1.0 },
		_ => Material::Standard { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, normal_map: None, roughness_map: None, env_map_intensity: ufloat(uniforms, "envMapIntensity", 1.0) },
	})
}

/// The page module's doors (wasm32): bytes in, what the kernel holds out.
#[cfg(target_arch = "wasm32")]
mod web {
	use cc_doc::json::Value;
	use cc_view::scene::sh_assets as held;
	use wasm_bindgen::prelude::*;

	/// A model file's bytes for asset `id` (`kind`: its stored MIME type). Answers `{ ok, images: [{ index, mime }] }`
	/// (the pictures inside it to decode and hand back with `asset_texels`) or `{ ok: false, error }`.
	#[wasm_bindgen]
	pub fn asset_model(id: &str, kind: &str, bytes: &[u8]) -> String {
		match held::put_model(id, kind, bytes) {
			Ok(v) => Value::obj(vec![("ok", Value::Bool(true)), ("images", v.get("images").cloned().unwrap_or(Value::Arr(vec![])))]).to_json(),
			Err(e) => Value::obj(vec![("ok", Value::Bool(false)), ("error", Value::str(e))]).to_json(),
		}
	}

	/// The bytes of picture `index` inside model `id` (empty when there is none).
	#[wasm_bindgen]
	pub fn asset_model_image(id: &str, index: u32) -> Vec<u8> {
		held::model_image(id, index as usize).unwrap_or_default()
	}

	/// Decoded RGBA rows (top first) of picture `image` inside model `id`, or of the picture asset `id` itself when
	/// `image` is negative.
	#[wasm_bindgen]
	pub fn asset_texels(id: &str, image: i32, width: u32, height: u32, rgba: &[u8]) -> bool {
		if image < 0 {
			held::put_picture(id, width, height, rgba)
		} else {
			held::put_model_texels(id, image as usize, width, height, rgba)
		}
	}

	/// Forgets asset `id` (a deleted asset).
	#[wasm_bindgen]
	pub fn asset_forget(id: &str) {
		held::forget(id)
	}

	/// What the module holds and what its draws did since the last call (JSON text).
	#[wasm_bindgen]
	pub fn asset_report() -> String {
		held::report().to_json()
	}
}
