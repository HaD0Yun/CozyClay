//! Port of `native/kernel/crates/cc-motion/rigs/index.js` (55 lines at 7ce50923), lane pose-rig: the bind skeletons of the bodies a take
//! can be compiled for, and rigs registered at run time. The shipped rig files are cc-view's (`X_BOT_JSON`,
//! `Y_BOT_JSON`, the same `native/kernel/crates/cc-motion/rigs/*.json` the JS imports).
use super::motion3_compiler_skeleton::{create_skeleton_typed, tval_of_json, Skeleton};
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;
use std::sync::{Arc, Mutex, OnceLock};

const SHIPPED: [&str; 2] = ["x-bot-tpose", "y-bot-tpose"];

struct Rigs {
	/// RIGS: id -> rig JSON, in insertion order.
	rigs: Vec<(String, TVal)>,
	/// cache: id -> skeleton.
	cache: Vec<(String, Arc<Skeleton>)>,
}

fn rigs() -> &'static Mutex<Rigs> {
	static RIGS: OnceLock<Mutex<Rigs>> = OnceLock::new();
	RIGS.get_or_init(|| {
		let read = |text: &str| tval_of_json(&cc_doc::json::parse(text).expect("rig json"));
		Mutex::new(Rigs {
			rigs: vec![("x-bot-tpose".to_string(), read(cc_view::scene::rig_model::X_BOT_JSON)), ("y-bot-tpose".to_string(), read(cc_view::scene::rig_model::Y_BOT_JSON))],
			cache: Vec::new(),
		})
	})
}

/// `skeletonFor(model)`: the skeleton of a character model id, or None for a body motion3 cannot drive. Built once
/// per id (the JS cache).
pub fn skeleton_for_typed(model: &str) -> Option<Arc<Skeleton>> {
	let mut r = rigs().lock().unwrap();
	let rig = r.rigs.iter().find(|(id, _)| id == model).map(|(_, v)| v.clone())?;
	if let Some((_, sk)) = r.cache.iter().find(|(id, _)| id == model) {
		return Some(sk.clone());
	}
	let sk = Arc::new(create_skeleton_typed(&rig));
	r.cache.push((model.to_string(), sk.clone()));
	Some(sk)
}

/// The rig JSON of a model id as the JS holds it (RIGS[model]).
pub fn rig_json(model: &str) -> Option<TVal> {
	rigs().lock().unwrap().rigs.iter().find(|(id, _)| id == model).map(|(_, v)| v.clone())
}

fn map_nums(v: &TVal, s: f64) -> TVal {
	match v {
		TVal::Arr(a) => TVal::Arr(a.iter().map(|x| TVal::Num(x.num() * s)).collect()),
		_ => TVal::Undef,
	}
}
fn set(fields: &mut Vec<(String, TVal)>, key: &str, value: TVal) {
	match fields.iter_mut().find(|(k, _)| k == key) {
		Some(e) => e.1 = value,
		None => fields.push((key.to_string(), value)),
	}
}
fn fields_of(v: &TVal) -> Vec<(String, TVal)> {
	match v {
		TVal::Obj(f) => f.clone(),
		_ => Vec::new(),
	}
}

/// `sizedRig(model, size)`: the rig of `model` as a body `size` times its own, as (id, rig JSON), or None. Every
/// length is times `size`: the bones, the landmarks, the sole, and the proportions to the X Bot.
pub fn sized_rig_typed(model: &str, size: f64) -> Option<(String, TVal)> {
	let rig = rig_json(model)?;
	let id = format!("{model}@{}", cc_doc::json::fmt_number(math::round(size * 1e6) / 1e6));
	let l = rig.get("landmarks");
	let was = l.get("scale");
	let bones = match rig.get("bones") {
		TVal::Arr(b) => TVal::Arr(
			b.iter()
				.map(|b| {
					let mut f = fields_of(b);
					set(&mut f, "localPos", map_nums(b.get("localPos"), size));
					set(&mut f, "worldPos", map_nums(b.get("worldPos"), size));
					TVal::Obj(f)
				})
				.collect(),
		),
		_ => TVal::Arr(Vec::new()),
	};
	let mut lf = fields_of(l);
	set(&mut lf, "mouth", map_nums(l.get("mouth"), size));
	set(&mut lf, "headJoint", map_nums(l.get("headJoint"), size));
	set(&mut lf, "headTop", map_nums(l.get("headTop"), size));
	set(&mut lf, "headEllipsoid", TVal::Obj(vec![("centre".to_string(), map_nums(l.get("headEllipsoid").get("centre"), size)), ("radii".to_string(), map_nums(l.get("headEllipsoid").get("radii"), size))]));
	let sole = l.get("sole");
	let mut sf = fields_of(sole);
	let or0 = |v: &TVal| if v.is_nullish() { 0.0 } else { v.num() };
	set(&mut sf, "ball", TVal::Num(or0(sole.get("ball")) * size));
	set(&mut sf, "tip", TVal::Num(or0(sole.get("tip")) * size));
	if sole.get("heel").truthy() {
		set(&mut sf, "heel", map_nums(sole.get("heel"), size));
	}
	set(&mut lf, "sole", TVal::Obj(sf));
	// the proportions to the X Bot (rigs/adapt-measure.js): the five parts it names
	let scale = ["foot", "hand", "arm", "hips", "girth"].iter().map(|p| (p.to_string(), TVal::Num(if was.get(p).is_nullish() { 1.0 } else { was.get(p).num() } * size))).collect();
	set(&mut lf, "scale", TVal::Obj(scale));
	let mut rf = fields_of(&rig);
	set(&mut rf, "model", TVal::Str(id.clone()));
	set(&mut rf, "bones", bones);
	set(&mut rf, "landmarks", TVal::Obj(lf));
	if rig.get("tips").truthy() {
		let tips = fields_of(rig.get("tips")).into_iter().map(|(k, v)| (k, if matches!(v, TVal::Arr(_)) { map_nums(&v, size) } else { v })).collect();
		set(&mut rf, "tips", TVal::Obj(tips));
	}
	Some((id, TVal::Obj(rf)))
}

/// `registerRig(id, rig)`: makes rig JSON `rig` character model `id`; skeletonFor(id) answers its skeleton from now on.
/// A shipped id is refused with the JS's words. The collision body the JS registers with it (body.js registerBody,
/// rigs/adapt-body.js refitBody) is cc-motion's side and not this lane's: listed in the handoff.
pub fn register_rig_typed(id: &str, rig: &TVal) -> Result<Arc<Skeleton>, String> {
	if id.is_empty() {
		return Err("registerRig: id must be a non-empty string".to_string());
	}
	if SHIPPED.contains(&id) {
		return Err(format!("registerRig: \"{id}\" is a shipped rig ({}); register the adapted rig under an id of its own", SHIPPED.join(", ")));
	}
	if !matches!(rig.get("bones"), TVal::Arr(_)) || !rig.get("landmarks").truthy() {
		return Err(format!("registerRig: rig \"{id}\" needs bones and landmarks (x-bot-tpose.json's shape)"));
	}
	let mut f = fields_of(rig);
	set(&mut f, "model", TVal::Str(id.to_string()));
	let entry = TVal::Obj(f);
	let sk = Arc::new(create_skeleton_typed(&entry));
	let mut r = rigs().lock().unwrap();
	match r.rigs.iter_mut().find(|(k, _)| k == id) {
		Some(e) => e.1 = entry,
		None => r.rigs.push((id.to_string(), entry)),
	}
	match r.cache.iter_mut().find(|(k, _)| k == id) {
		Some(e) => e.1 = sk.clone(),
		None => r.cache.push((id.to_string(), sk.clone())),
	}
	Ok(sk)
}

/// `skeletonFor` (motion3/rigs/index.js): the skeleton as the JS value, or null.
pub fn skeleton_for(model: &str) -> TVal {
	skeleton_for_typed(model).map(|sk| sk.to_tval()).unwrap_or(TVal::Null)
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("skeletonFor", |c: &mut Call| -> Res<TVal> { Ok(skeleton_for(trace::string(c.arg(0)))) }),
	("sizedRig", |c: &mut Call| -> Res<TVal> {
		Ok(sized_rig_typed(trace::string(c.arg(0)), trace::num(c.arg(1))).map(|(id, rig)| TVal::Obj(vec![("id".to_string(), TVal::Str(id)), ("rig".to_string(), rig)])).unwrap_or(TVal::Null))
	}),
];

#[cfg(test)]
mod tests {
	use super::*;

	/// sizedRig and registerRig (no run reached them), from the JS.
	#[test]
	fn unreached_from_the_js() {
		let (id, rig) = sized_rig_typed("x-bot-tpose", 0.943).unwrap();
		assert_eq!(id, "x-bot-tpose@0.943");
		assert_eq!(rig.get("model").str(), "x-bot-tpose@0.943");
		let base = rig_json("x-bot-tpose").unwrap();
		let y0 = base.get("bones").at(0).get("localPos").at(1).num();
		assert_eq!(rig.get("bones").at(0).get("localPos").at(1).num(), y0 * 0.943);
		assert_eq!(rig.get("landmarks").get("scale").get("girth").num(), 0.943);
		assert_eq!(rig.get("landmarks").get("sole").get("tip").num(), -0.7 * 0.943);
		assert!(sized_rig_typed("nope", 1.0).is_none());
		assert!(register_rig_typed("x-bot-tpose", &rig).unwrap_err().contains("is a shipped rig (x-bot-tpose, y-bot-tpose)"));
		assert!(register_rig_typed("", &rig).is_err());
		let sk = register_rig_typed(&id, &rig).unwrap();
		assert_eq!(sk.model, id);
		assert_eq!(skeleton_for_typed(&id).unwrap().model, id);
		assert!(skeleton_for_typed("nope").is_none());
	}
}
