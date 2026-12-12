//! Compile a saved spec the same way for editing, drawing and export.
//! The page stores the source, so this also runs on a project reopened without a live editor.
use crate::v3::{self, bound::Ports, edit_vals::get};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_view::scene::character_playback::{ObjectTrack, Take};

mod imported;

/// The original, placed take and the size at which the compiler worked.
pub fn bake(source: &Value) -> KernelResult<Option<(v3::take::TakeV3, f64)>> {
	let invalid = |message: String, path: &str| KernelError::new(ErrorCode::InvalidArgument, message).at_path(path);
	v3::compiler::seam::install(std::rc::Rc::new(Ports));
	let spec = get(source, "spec");
	let rig = get(source, "rig").as_str().unwrap_or("");
	// sizeOf: a source made for another size than its rig's own keeps that size
	let size = match source.get("scale").and_then(Value::as_f64) {
		Some(s) if s.is_finite() && get(spec, "raw").is_null() && !v3::rigs::posted::own_size(s) => s,
		_ => 1.0,
	};
	let sk = v3::rigs::posted::skeleton_at(rig, size).map_err(|e| invalid(e, "$.params.source.rig"))?;
	let (Some(sk), Value::Obj(_)) = (sk, spec) else { return Ok(None) };
	let mut sent = Value::obj(vec![("fps", Value::Num(24.0))]);
	for (k, v) in spec.as_obj().unwrap_or(&[]) {
		sent.set(k, v.clone());
	}
	let empty = Value::obj(vec![("objects", Value::Obj(Vec::new()))]);
	let scene = source.get("scene").filter(|s| !s.is_null()).unwrap_or(&empty);
	let r = v3::pipeline::compile_spec(&Ports, &sent, &sk, scene, &v3::pipeline::CompileOpts { lenient: true, ..Default::default() }).map_err(|e| invalid(e, "$.params.source.spec"))?;
	let prompt = match get(spec, "label") {
		Value::Null => Value::str(""),
		l => l.clone(),
	};
	let placement = source.get("placement").filter(|p| !p.is_null());
	let take = v3::take::bake_take(&Ports, &sk, &r.out, placement, vec![("spec".into(), spec.clone()), ("prompt".into(), prompt)]);
	Ok(Some((take, size)))
}

fn for_view(source: &Value) -> Option<Take> {
	let (mut take, size) = bake(source).ok()??;
	// posted::unit_take on the native arrays. The figure group supplies the body scale at draw time.
	if size != 1.0 {
		for v in &mut take.hips { *v = (*v as f64 / size) as f32; }
	}
	let objects = take.objects.into_iter().map(|(id, t)| {
		(id, ObjectTrack { pos: t.pos, quat: t.quat, vis: t.vis, hold: t.hold, world: t.world, lvl: t.lvl })
	}).collect();
	Some(Take {
		frame_count: take.frame_count, rig: source.get("rig")?.as_str()?.to_string(), bones: take.bones,
		rot: take.rot, hips: take.hips, objects, scale: (size != 1.0).then_some(size),
	})
}

/// The compiler depends on the viewport's rig geometry. Bind this direction on the drawing thread.
pub fn bind() {
	cc_view::scene::character_playback::bind_compiler(for_view);
	cc_view::scene::character_rig::bind(imported::prepare, |model| {
		Some(v3::rigs::posted::skeleton_at(model, 1.0).ok()??.names.clone())
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_stored_spec_animates_the_same_bones_after_reload() {
		bind();
		let source = cc_doc::json::parse(r#"{"rig":"x-bot-tpose","spec":{"schema":"cozyclay.motion-spec.v1","frames":12,"keys":[{"f":0,"set":{"root":[0,1,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0}},{"f":11,"set":{"yaw":20,"spine_pitch":10}}]}}"#).unwrap();
		let read = cc_view::scene::character_playback::shared_take;
		let take = read(&source).unwrap();
		assert!(std::rc::Rc::ptr_eq(&take, &read(&source).unwrap()));
		assert_eq!(take.frame_count, 12);
		let stride = take.bones.len() * 4;
		assert_ne!(take.rot[..stride], take.rot[11 * stride..]);
		let (compiled, _) = bake(&source).unwrap().unwrap();
		assert_eq!(take.hips, compiled.hips);
		assert_eq!(take.rot, compiled.rot);
		let mut other = source.clone();
		other.set("scale", Value::Num(0.9));
		let scaled = read(&other).unwrap();
		assert!(!std::rc::Rc::ptr_eq(&take, &scaled));
		assert_eq!(scaled.scale, Some(0.9));
	}
}
