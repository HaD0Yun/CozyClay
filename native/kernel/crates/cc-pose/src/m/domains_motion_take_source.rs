//! Port of `src/domains/motion/take-source.js` (62 lines at 7ce50923), lane pose-take: what a saved take v3 is (the
//! motion spec, the character placement and the scene as the compiler saw it, never the baked arrays), a saved source
//! checked, the source a scene saves for a motion layer's take, and the compile of a source back into the installed
//! take.
//!
//! Not ported: compileTakeSource's `compileSpec` branch (a take saved without a raw track: motion3/pipeline.js; 0 of
//! 1,985 saved takes, PORT-pose.md "Not ported"): `compile_take_source` answers None for it. takeSource's
//! `motionScene(sceneObjects)` (motion3/scene.js, not reached by any run) is the caller's: `take_source` takes the
//! scene it made.
pub use super::motion3_take_edit::render_take_edit;
use super::motion3_take_baked::normalize_baked;
use super::motion3_take_edit::{js, normalize_take_edit};
use crate::trace::{self, Call, Res, TVal};
use std::sync::Arc as Rc;

const TAKE_SCHEMA: &str = "cozyclay.take.v3";
const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";

fn finite3(v: &TVal) -> bool {
	matches!(v, TVal::Arr(a) if a.len() == 3 && a.iter().all(js::finite))
}
/// rigs/posted.js `ownSize(size)`.
fn own_size(size: f64) -> bool {
	!(size > 0.0) || (size - 1.0).abs() <= 1e-6
}
/// `sizeOf({ scale, spec })`: { scale } of a source whose compiled take was made for another size than its rig's own.
fn size_of(v: &TVal) -> Option<TVal> {
	let scale = v.get("scale");
	(!v.get("spec").get("raw").truthy() && js::finite(scale) && !own_size(scale.num())).then(|| scale.clone())
}

/// `takeSource(take, sceneObjects)`: the JSON source of an installed take v3 (Null for any other motion). Its
/// `motionScene(sceneObjects)` (motion3/scene.js) is not ported: the recorded answer under a trace check, else the
/// stub's refusal; the kernel calls `take_source_with_scene` with the scene it made.
pub fn take_source(take: &TVal, scene_objects: &TVal) -> TVal {
	if take.get("schema") != &TVal::Str(TAKE_SCHEMA.into()) || !js::plain(take.get("spec")) {
		return TVal::Null;
	}
	let scene = trace::answer("motion3/scene.js#motionScene").unwrap_or_else(|| todo!("motion3/scene.js motionScene (not ported; scene objects {})", js::arr(scene_objects).len()));
	take_source_with_scene(take, &scene)
}

/// `takeSource` with the scene `motionScene(sceneObjects)` made.
pub fn take_source_with_scene(take: &TVal, motion_scene: &TVal) -> TVal {
	if take.get("schema") != &TVal::Str(TAKE_SCHEMA.into()) || !js::plain(take.get("spec")) {
		return TVal::Null;
	}
	let mut out = js::obj(vec![("schema", TVal::Str(TAKE_SCHEMA.into())), ("rig", take.get("rig").clone()), ("spec", take.get("spec").clone())]);
	if let Some(s) = size_of(take) {
		js::set(&mut out, "scale", s);
	}
	let placement = take.get("placement");
	let position = if placement.get("position").is_nullish() { TVal::Arr(vec![TVal::Num(0.0); 3]) } else { placement.get("position").clone() };
	let yaw = if placement.get("yaw").is_nullish() { TVal::Num(0.0) } else { placement.get("yaw").clone() };
	js::set(&mut out, "placement", js::obj(vec![("position", position), ("yaw", yaw)]));
	let mut scene = js::copy(motion_scene);
	if js::plain(take.get("people")) {
		js::set(&mut scene, "people", take.get("people").clone());
	}
	js::set(&mut out, "scene", scene);
	out
}

/// `normalizeTakeSource(value)`: a saved source (with the Studio take id it carried), checked; Null when it is not one.
pub fn normalize_take_source(value: &TVal) -> TVal {
	let str_is = |v: &TVal, s: &str| v == &TVal::Str(s.into());
	if !js::plain(value) || !str_is(value.get("schema"), TAKE_SCHEMA) || !js::is_str(value.get("rig")) {
		return TVal::Null;
	}
	let spec = value.get("spec");
	if !js::plain(spec) || !str_is(spec.get("schema"), SPEC_SCHEMA) || !js::finite(spec.get("frames")) {
		return TVal::Null;
	}
	let placement = value.get("placement");
	if !js::plain(placement) || !finite3(placement.get("position")) || !js::finite(placement.get("yaw")) {
		return TVal::Null;
	}
	let scene = value.get("scene");
	let objects = if js::plain(scene.get("objects")) { scene.get("objects").clone() } else { TVal::Obj(Vec::new()) };
	let mut out_scene = js::obj(vec![("objects", objects)]);
	if js::plain(scene.get("others")) {
		js::set(&mut out_scene, "others", scene.get("others").clone());
	}
	// the joints a person anchor named when it was compiled (people.js keptPeople)
	let people = scene.get("people");
	let people_ok = js::plain(people)
		&& match people {
			TVal::Obj(f) => f.iter().all(|(_, p)| {
				js::plain(p) && matches!(p.get("names"), TVal::Arr(_)) && matches!(p.get("P"), TVal::Arr(_)) && (js::arr(p.get("P")).len() as f64) == p.get("frames").num() * js::arr(p.get("names")).len() as f64 * 3.0
			}),
			_ => true,
		};
	if people_ok {
		js::set(&mut out_scene, "people", people.clone());
	}
	let mut out = js::obj(vec![("schema", TVal::Str(TAKE_SCHEMA.into())), ("rig", value.get("rig").clone()), ("spec", spec.clone())]);
	if let Some(s) = size_of(value) {
		js::set(&mut out, "scale", s);
	}
	js::set(&mut out, "placement", js::obj(vec![("position", placement.get("position").clone()), ("yaw", placement.get("yaw").clone())]));
	js::set(&mut out, "scene", out_scene);
	if matches!(value.get("takeId"), TVal::Str(s) if !s.is_empty()) {
		js::set(&mut out, "takeId", value.get("takeId").clone());
	}
	let edit = normalize_take_edit(value.get("edit"), spec.get("frames").num());
	if edit.truthy() {
		js::set(&mut out, "edit", edit);
	}
	// hand fixes merged into the take (take-baked.js)
	let baked = normalize_baked(value.get("baked"));
	if baked.truthy() {
		js::set(&mut out, "baked", baked);
	}
	out
}

/// `savedTakeSource(descriptor)`: what a scene saves for a motion layer's take descriptor: its source, take id and
/// timing edit, or Null.
pub fn saved_take_source(descriptor: &TVal) -> TVal {
	let source = descriptor.get("source");
	if !source.truthy() {
		return TVal::Null;
	}
	// `{ ...source }`: a string spreads its characters and an array its items by index (a saved source is an object)
	let mut out = match source {
		TVal::Str(text) => TVal::Obj(text.encode_utf16().enumerate().map(|(i, u)| (i.to_string(), TVal::Str(String::from_utf16_lossy(&[u])))).collect()),
		TVal::Arr(items) => TVal::Obj(items.iter().enumerate().map(|(i, x)| (i.to_string(), x.clone())).collect()),
		_ => js::copy(source),
	};
	js::set(&mut out, "takeId", descriptor.get("studioTakeId").clone());
	if descriptor.get("edit").truthy() {
		js::set(&mut out, "edit", descriptor.get("edit").clone());
	}
	if descriptor.get("baked").truthy() {
		js::set(&mut out, "baked", descriptor.get("baked").clone());
	}
	out
}

/// `compileTakeSource(source)`: the installed take with `frames`, Null where it cannot be compiled here (see
/// `compile_raw_take_source` for the narrower raw-track protocol).
pub fn compile_take_source(source: &TVal) -> TVal {
	installed(source).unwrap_or(TVal::Null)
}

/// compileTakeSource for a source whose spec carries `raw` (motion-v4/track/literal.js compileRawSource, through
/// cc-view's port). Some(Null) where the JS answers null or throws (an unknown rig, a track that does not decode); None
/// for a source without a raw track, so the caller can use the spec compiler.
pub fn compile_raw_take_source(source: &TVal) -> Option<TVal> {
	let spec = source.get("spec");
	if !spec.get("raw").truthy() {
		return None;
	}
	installed(source)
}

fn installed(source: &TVal) -> Option<TVal> {
	let spec = source.get("spec");
	let Some(take) = cc_view::scene::character_playback::shared_take(&js::to_value(source)) else { return Some(TVal::Null) };
	let f32a = |v: &[f32]| TVal::Typed("Float32Array".into(), Rc::new(v.iter().map(|x| *x as f64).collect()));
	let u8a = |v: Vec<f64>| TVal::Typed("Uint8Array".into(), Rc::new(v));
	let n = take.frame_count;
	let objects = TVal::Obj(
		take.objects
			.iter()
			.map(|(id, t)| {
				let mut o = TVal::Obj(Vec::new());
				if let Some(pos) = &t.pos {
					js::set(&mut o, "pos", f32a(pos));
					js::set(&mut o, "quat", f32a(t.quat.as_deref().unwrap_or(&[])));
				}
				for (key, bits) in [("hold", &t.hold), ("world", &t.world)] {
					if let Some(bits) = bits { js::set(&mut o, key, u8a(bits.iter().map(|x| *x as f64).collect())); }
				}
				if let Some(level) = &t.lvl {
					js::set(&mut o, "lvl", f32a(level));
				}
				if let Some(vis) = &t.vis {
					js::set(&mut o, "vis", u8a(vis.iter().map(|x| *x as f64).collect()));
				}
				(id.clone(), o)
			})
			.collect(),
	);
	let placement = source.get("placement");
	let at = placement.get("position");
	let coord = |k: usize| if at.at(k).is_nullish() { TVal::Num(0.0) } else { at.at(k).clone() };
	let yaw = if placement.get("yaw").is_nullish() { TVal::Num(0.0) } else { placement.get("yaw").clone() };
	let mut out = js::obj(vec![
		("schema", TVal::Str(TAKE_SCHEMA.into())),
		("fps", TVal::Num(24.0)),
		("frameCount", TVal::Num(n as f64)),
		("rig", TVal::Str(take.rig.clone())),
		("bones", TVal::Arr(take.bones.iter().map(|b| TVal::Str(b.clone())).collect())),
		("rot", f32a(&take.rot)),
		("hips", f32a(&take.hips)),
		("objects", objects),
		("placement", js::obj(vec![("position", TVal::Arr(vec![coord(0), coord(1), coord(2)])), ("yaw", yaw)])),
	]);
	if let Some(s) = take.scale.filter(|s| *s != 1.0) {
		js::set(&mut out, "scale", TVal::Num(s));
	}
	js::set(&mut out, "spec", spec.clone());
	js::set(&mut out, "prompt", if spec.get("label").is_nullish() { TVal::Str(String::new()) } else { spec.get("label").clone() });
	js::set(&mut out, "frames", TVal::Num(n as f64));
	Some(out)
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeTakeSource", |c: &mut Call| -> Res<TVal> { Ok(normalize_take_source(c.arg(0))) }),
	("compileTakeSource", |c: &mut Call| -> Res<TVal> {
		let out = compile_raw_take_source(c.arg(0));
		c.not_ported = out.is_none();
		Ok(out.unwrap_or(TVal::Null))
	}),
	("savedTakeSource", |c: &mut Call| -> Res<TVal> { Ok(saved_take_source(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	/// normalizeTakeSource, savedTakeSource and takeSource (with motionScene's answer) on a valid source and
	/// descriptor mutated field by field, against the JS's answers (made by the review's source-cases.mjs):
	///   CC_POSE_SOURCE_CASES=<source-cases.json> cargo test -j 2 -p cc-pose --lib source_cases -- --nocapture
	#[test]
	fn source_cases() {
		let Some(path) = std::env::var_os("CC_POSE_SOURCE_CASES") else { return };
		let cases = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut same, mut differ) = (0, Vec::new());
		for (i, c) in cases.as_arr().unwrap().iter().enumerate() {
			let g = |k: &str| js::from_case(c.get(k).unwrap());
			let mut got = vec![("normalize", normalize_take_source(&g("v"))), ("saved", saved_take_source(&g("descriptor")))];
			if g("source").get("thrown").is_nullish() {
				got.push(("source", take_source_with_scene(&g("take"), &g("scene"))));
			}
			for (k, v) in got {
				let want = g(k);
				if !want.get("thrown").is_nullish() {
					differ.push(format!("case {i} {k}: the JS threw"));
				} else if let Some(d) = crate::trace::same(want.get("ret"), &v) {
					differ.push(format!("case {i} {k}: {d:?}"));
				} else {
					same += 1;
				}
			}
		}
		println!("source cases: {same} same, {} differ", differ.len());
		for d in differ.iter().take(10) {
			println!("  {d}");
		}
		assert!(differ.is_empty());
	}
}
