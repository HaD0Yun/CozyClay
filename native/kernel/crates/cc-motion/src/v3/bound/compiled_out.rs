//! edit_lanes `CompiledOut` for `Compiled`: compile.js out as the edit modules read it (group seam-lanes).
use std::ops::Deref;

use super::super::compiler::compile::Out;
use super::super::edit_lanes::{Body, CompiledOut};
use super::super::fix::take::TimeMap;
use super::conv::{js_of, value_of};
use super::lanes::baked_value;
use super::Compiled;
use crate::js::JsVal;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

/// out.timeMap?.(f): the fixes' retime (fix::take::TimeMap) the compile holds; None without one.
pub(super) fn time_map_at(out: &Out, f: f64) -> Option<f64> {
	let tm = out.time_map.borrow();
	Some(tm.as_ref()?.downcast_ref::<TimeMap>()?.at(f))
}

impl<O: Deref<Target = Out>> CompiledOut for Compiled<O> {
	fn f0(&self) -> i64 {
		self.out.f0 as i64
	}
	fn frames_len(&self) -> usize {
		self.out.frames.borrow().len()
	}
	fn frame_count(&self) -> usize {
		self.out.frame_count
	}
	fn fps(&self) -> f64 {
		self.out.fps
	}
	fn state(&self, i: usize) -> Option<&State> {
		self.pose_state(i)
	}
	fn channels(&self, i: usize) -> Vec<(String, f64)> {
		let frames = self.out.frames.borrow();
		let Some(Some(fr)) = frames.get(i) else { return Vec::new() };
		fr.c.0.iter().map(|(k, c)| (k.clone(), c.as_num().unwrap_or(f64::NAN))).collect()
	}
	fn prop_point(&self, i: usize, prop: &str, point: &str) -> Option<V> {
		let frames = self.out.frames.borrow();
		frames.get(i)?.as_ref()?.diag.prop(prop, point)
	}
	fn sk(&self) -> &Skeleton {
		self.pose_sk()
	}
	fn spec(&self) -> &Value {
		self.spec_value()
	}
	fn scene(&self) -> &Value {
		self.scene_value()
	}
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>> {
		let all = self.out.objects_at(f as f64).ok().flatten()?;
		let JsVal::Obj(fields) = &*all else { return Some(Vec::new()) };
		Some(fields.iter().map(|(id, b)| (id.clone(), Body::from_value(&value_of(b)))).collect())
	}
	fn time_map(&self, f: f64) -> Option<f64> {
		time_map_at(&self.out, f)
	}
	fn has_time_map(&self) -> bool {
		self.out.time_map.borrow().is_some()
	}
	fn baked(&self, ch: &str) -> Option<Vec<f64>> {
		self.out.baked.borrow().nums(ch)
	}
	fn baked_channels(&self) -> Vec<String> {
		self.out.baked.borrow().names().to_vec()
	}
	fn baked_value(&self) -> Option<Value> {
		Some(baked_value(&self.out.baked.borrow()))
	}
	fn fixed(&self) -> Value {
		value_of(&self.out.fixed.borrow())
	}
	fn set_fixed(&mut self, fixed: Value) {
		*self.out.fixed.borrow_mut() = js_of(&fixed);
	}
	fn keys(&self) -> Value {
		Value::Arr(self.keys_value().to_vec())
	}
}

#[cfg(test)]
pub(super) mod tests {
	use super::*;
	use crate::v3::compiler::channels::{bake_channels, Baked, Key};
	use crate::v3::compiler::compile::{Ctx, Solved};
	use crate::v3::compiler::pose::Diag;
	use crate::v3::compiler::skeleton::{create_skeleton_text, rest_state, shipped_rig};
	use crate::v3::fix::take::Piece;
	use cc_doc::json::parse;
	use std::cell::{Cell, RefCell};
	use std::collections::HashMap;
	use std::rc::Rc;

	/// A compile result built by hand (no fixes, no seam): the X Bot, one keyed spec, every frame at rest with its
	/// baked channels; frames solved from `f0`.
	pub fn keyed(f0: usize) -> Out {
		let sk = Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let spec = crate::js::parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":12,"keys":[{"f":0,"set":{"yaw":0}},{"f":6,"set":{"yaw":90,"w_cup_l":1}},{"f":11,"set":{"yaw":90}}],"objects":{"cup":{"prop":"p","grab":4,"release":8}},"props":{"p":{"hand":"l","origin":["LeftHand"]}}}"#).unwrap();
		let scene = crate::js::parse(r#"{"objects":{"cup":{"pos":[0.3,0.9,0.2],"half":[0.04,0.06,0.04]},"table":{"pos":[0,0,0.4],"half":[0.5,0.4,0.3]}}}"#).unwrap();
		let keys: Vec<Key> = spec.get("keys").arr().unwrap().iter().map(Key::from_js).collect();
		let baked: Baked = bake_channels(&keys, 12, &Default::default());
		let frames = (f0..12)
			.map(|f| Some(Rc::new(Solved { s: rest_state(&sk), diag: Diag::default(), c: crate::v3::compiler::channels::channels_at(&baked, f) })))
			.collect::<Vec<_>>();
		Out {
			ctx: Ctx {
				sk,
				spec,
				scene,
				grasp: false,
				soft_reach: false,
				push: RefCell::new([HashMap::new(), HashMap::new()]),
				swivel: RefCell::new([HashMap::new(), HashMap::new()]),
				skin_push: RefCell::new([HashMap::new(), HashMap::new()]),
				fk_arm: RefCell::new([HashMap::new(), HashMap::new()]),
				keep_out: None,
				frame_count: 12,
				sockets: RefCell::new(HashMap::new()),
				supports: RefCell::new(HashMap::new()),
				rims: RefCell::new(Vec::new()),
				grasp_plans: RefCell::new(HashMap::new()),
				socket_turns: RefCell::new(HashMap::new()),
				nest: Cell::new(0),
				busy: RefCell::new([None, None]),
				idle: RefCell::new(None),
				tracks: RefCell::new(None),
				hold: RefCell::new(None),
			},
			fps: 24.0,
			frame_count: 12,
			f0,
			frames: RefCell::new(frames),
			keys: RefCell::new(Rc::new(keys)),
			baked: RefCell::new(Rc::new(baked)),
			auto: RefCell::new(None),
			time_map: RefCell::new(None),
			fixed: RefCell::new(JsVal::object(vec![])),
		}
	}

	#[test]
	fn reads_the_compile_result() {
		let mut c = Compiled::new(keyed(2));
		assert_eq!(CompiledOut::f0(&c), 2);
		assert_eq!(CompiledOut::frames_len(&c), 10);
		assert_eq!(CompiledOut::frame_count(&c), 12);
		assert_eq!(CompiledOut::fps(&c), 24.0);
		assert!(c.state(0).is_some() && c.state(10).is_none());
		assert_eq!(CompiledOut::sk(&c).names.len(), c.out.ctx.sk.names.len());
		let yaw = CompiledOut::baked(&c, "yaw").unwrap();
		assert_eq!((yaw.len(), yaw[6], yaw[11]), (12, 90.0, 90.0));
		assert!(c.baked_channels().contains(&"w_cup_l".to_string()));
		// frame index 4 is absolute frame 6, the key
		assert!(c.channels(4).contains(&("yaw".to_string(), 90.0)));
		assert_eq!(arr_len(&CompiledOut::keys(&c)), 3);
		assert_eq!(get_f(&CompiledOut::spec(&c), "frames"), Some(12.0));
		assert!(CompiledOut::objects_at(&c, 0).is_none(), "no tracks before a bake");
		assert!(!c.has_time_map() && CompiledOut::time_map(&c, 5.0).is_none());
		c.set_fixed(parse(r#"{"retime":{"stretch":1.5}}"#).unwrap());
		assert_eq!(c.fixed().to_json(), r#"{"retime":{"stretch":1.5}}"#);
		*c.out.time_map.borrow_mut() = Some(Rc::new(TimeMap { passes: vec![vec![Piece { cuts: vec![0.0, 10.0], t: vec![0.0, 20.0], stretch: 2.0 }]] }));
		assert!(c.has_time_map());
		assert_eq!(CompiledOut::time_map(&c, 5.0), Some(10.0));
		assert_eq!(CompiledOut::time_map(&c, 11.0), Some(11.0));
	}

	fn arr_len(v: &Value) -> usize {
		v.as_arr().map_or(0, |a| a.len())
	}
	fn get_f(v: &Value, k: &str) -> Option<f64> {
		v.get(k).and_then(Value::as_f64)
	}
}
