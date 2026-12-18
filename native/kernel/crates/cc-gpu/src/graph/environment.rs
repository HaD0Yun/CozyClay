//! Slot `environment` of the pass graph. Owner: lane bind-surface (PORT-BIND.md).
//!
//! stage-sky.jsx `environmentMap` / `prefiltered`: the stage's environment (an equirectangular float picture,
//! `Extras::environment_source`, which a producer makes with `pmrem::stage_environment`; or an RGBA8 picture named by
//! `Look::environment`) prefiltered by `pmrem::from_equirect` (three's PMREMGenerator.fromEquirectangular) into the
//! cube-UV atlas, uploaded as half floats (filterable) where `env_light::WGSL` reads it, into `f.res.env` with
//! `LightInfo.environment` (the scene's environmentIntensity, present, the face size of level 0). The atlas of the
//! last source is kept by the renderer (`GpuRenderer::environment`), so a video's frames prefilter once.
//! No source: nothing (the lit programs see no environment, as three without `scene.environment`), unless some
//! material reflects the studio room while the scene is bare (material-look.js `reflectWhenBare`,
//! `Extras::reflect_when_bare`): then the room's PMREM (`pmrem::room_environment`) with `LightInfo.environment.w` 1,
//! which tells the lit program to weigh the image light by each material's own strength (p2.z) and to read it
//! unrotated (a material's own envMapRotation is the identity).
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::{FloatTexture, GpuError};

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(source) = source_of(f.list) else {
		// material-look.js reflectWhenBare: no scene environment, so the looks that reflect (`Extras::reflect_when_bare`)
		// take the studio room (fromScene of RoomEnvironment), each at its own strength
		if !f.list.ext.reflect_when_bare.is_empty() {
			let (env, made) = r.room_environment();
			f.log.push(("environment", format!("studio room, atlas face {} ({})", env.info[2], if made { "prefiltered" } else { "kept" })));
			f.res.env = Some(env);
		}
		return Ok(());
	};
	let (env, made) = r.environment(&source, f.list.look.environment_intensity);
	f.log.push(("environment", format!("{} x {} source, atlas face {} ({})", source.width, source.height, env.info[2], if made { "prefiltered" } else { "kept" })));
	f.res.env = Some(env);
	Ok(())
}

/// The list's environment source: `Extras::environment_source`, else the texture `Look::environment` names (its bytes
/// decoded to linear floats when they are sRGB, rows top first as the list holds them).
pub fn source_of(list: &crate::frame::DrawList) -> Option<std::borrow::Cow<'_, FloatTexture>> {
	if let Some(s) = list.ext.environment_source.as_ref().filter(|s| s.width > 0 && s.height > 0 && s.rgba.len() >= (s.width * s.height * 4) as usize) {
		return Some(std::borrow::Cow::Borrowed(s));
	}
	let t = list.look.environment.and_then(|id| list.textures.get(id.0 as usize)).filter(|t| t.width > 0 && t.height > 0)?;
	let decode = |b: u8, colour: bool| {
		let c = b as f32 / 255.0;
		if colour && t.srgb {
			crate::material_look::srgb_to_linear(c as f64) as f32
		} else {
			c
		}
	};
	let rgba = t.rgba.chunks_exact(4).flat_map(|p| [decode(p[0], true), decode(p[1], true), decode(p[2], true), decode(p[3], false)]).collect();
	Some(std::borrow::Cow::Owned(FloatTexture { width: t.width, height: t.height, rgba }))
}
