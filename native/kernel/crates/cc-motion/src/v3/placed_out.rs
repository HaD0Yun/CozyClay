//! `placedOut(out, placement, character, of)` of `src/motion3/shot-framing.js` as a compile result: the JS answers
//! `{ ...out, frames }` with every frame's joints moved where the stage draws them (shot_framing.rs `placed_move`), the
//! rest of `out` (its skeleton, spec, scene and per-frame obstacle boxes) the compile's own. Here that is `PlacedOut`, a
//! `CompiledOut` over the compile that answers the moved states and passes every other read through.
use super::edit_lanes::{Body, CompiledOut};
use super::shot_framing::placed_move;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

/// The moved states of `out` (`placedOut`'s frames), or None when nothing moved (the JS answers `out` itself).
/// placement: the take's { position, yaw }; character: { x, y, z, rot (deg), scale }; of: the body scale the compile
/// is in; body_scale: figure.js bodyScale(character).
pub fn placed_states<O: CompiledOut + ?Sized>(out: &O, placement: &Value, character: &Value, of: f64, body_scale: f64) -> Option<Vec<Option<State>>> {
	let mv = placed_move(placement, character, of, body_scale)?;
	Some((0..out.frames_len()).map(|i| out.state(i).map(|s| State { p: s.p.iter().map(|p| p.map(&mv)).collect(), r: s.r.clone() })).collect())
}

/// `out` with the moved states `states` (placed_states).
pub struct PlacedOut<'a, O: CompiledOut + ?Sized> {
	pub inner: &'a O,
	pub states: &'a [Option<State>],
}

impl<O: CompiledOut + ?Sized> CompiledOut for PlacedOut<'_, O> {
	fn f0(&self) -> i64 {
		self.inner.f0()
	}
	fn frames_len(&self) -> usize {
		self.inner.frames_len()
	}
	fn frame_count(&self) -> usize {
		self.inner.frame_count()
	}
	fn fps(&self) -> f64 {
		self.inner.fps()
	}
	fn state(&self, i: usize) -> Option<&State> {
		self.states.get(i)?.as_ref()
	}
	fn channels(&self, i: usize) -> Vec<(String, f64)> {
		self.inner.channels(i)
	}
	fn prop_point(&self, i: usize, prop: &str, point: &str) -> Option<V> {
		self.inner.prop_point(i, prop, point)
	}
	fn sk(&self) -> &Skeleton {
		self.inner.sk()
	}
	fn spec(&self) -> &Value {
		self.inner.spec()
	}
	fn scene(&self) -> &Value {
		self.inner.scene()
	}
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>> {
		self.inner.objects_at(f)
	}
	fn time_map(&self, f: f64) -> Option<f64> {
		self.inner.time_map(f)
	}
	fn has_time_map(&self) -> bool {
		self.inner.has_time_map()
	}
	fn baked(&self, ch: &str) -> Option<Vec<f64>> {
		self.inner.baked(ch)
	}
	fn baked_channels(&self) -> Vec<String> {
		self.inner.baked_channels()
	}
	fn baked_value(&self) -> Option<Value> {
		self.inner.baked_value()
	}
	fn fixed(&self) -> Value {
		self.inner.fixed()
	}
	/// The JS object is a copy: a fixed written on it is not the compile's. Nothing reads it back here.
	fn set_fixed(&mut self, _fixed: Value) {}
	fn keys(&self) -> Value {
		self.inner.keys()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	struct One(Vec<Option<State>>, Skeleton);
	impl CompiledOut for One {
		fn f0(&self) -> i64 {
			0
		}
		fn frames_len(&self) -> usize {
			self.0.len()
		}
		fn frame_count(&self) -> usize {
			self.0.len()
		}
		fn fps(&self) -> f64 {
			24.0
		}
		fn state(&self, i: usize) -> Option<&State> {
			self.0.get(i)?.as_ref()
		}
		fn channels(&self, _: usize) -> Vec<(String, f64)> {
			Vec::new()
		}
		fn prop_point(&self, _: usize, _: &str, _: &str) -> Option<V> {
			None
		}
		fn sk(&self) -> &Skeleton {
			&self.1
		}
		fn spec(&self) -> &Value {
			&Value::Null
		}
		fn scene(&self) -> &Value {
			&Value::Null
		}
		fn objects_at(&self, _: i64) -> Option<Vec<(String, Body)>> {
			None
		}
		fn time_map(&self, _: f64) -> Option<f64> {
			None
		}
		fn has_time_map(&self) -> bool {
			false
		}
		fn baked(&self, _: &str) -> Option<Vec<f64>> {
			None
		}
		fn baked_channels(&self) -> Vec<String> {
			Vec::new()
		}
		fn baked_value(&self) -> Option<Value> {
			None
		}
		fn fixed(&self) -> Value {
			Value::Null
		}
		fn set_fixed(&mut self, _: Value) {}
		fn keys(&self) -> Value {
			Value::Null
		}
	}

	#[test]
	fn the_joints_follow_the_character_and_the_rest_stays() {
		let s = State { p: vec![Some([1.0, 1.0, 0.0]), None], r: vec![None, None] };
		let sk = crate::v3::bound::conv::pose_skeleton(&crate::v3::compiler::skeleton::create_skeleton_text(crate::v3::compiler::skeleton::shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let out = One(vec![Some(s), None], sk);
		let placement = parse(r#"{"position":[0,0,0],"yaw":0}"#).unwrap();
		// unmoved: none (the JS answers out itself)
		assert!(placed_states(&out, &placement, &parse(r#"{"x":0,"y":0,"z":0,"rot":0}"#).unwrap(), 1.0, 1.0).is_none());
		// turned 90 degrees about y, moved to x 2 and twice the size: x*c + z*n + 2 = 2*0 + 0 + 2, y = 2, z = -x*n = -2
		let states = placed_states(&out, &placement, &parse(r#"{"x":2,"y":0,"z":0,"rot":90}"#).unwrap(), 1.0, 2.0).unwrap();
		let placed = PlacedOut { inner: &out, states: &states };
		let p = placed.state(0).unwrap().p[0].unwrap();
		assert!((p[0] - 2.0).abs() < 1e-12 && (p[1] - 2.0).abs() < 1e-12 && (p[2] + 2.0).abs() < 1e-12, "{p:?}");
		assert_eq!(placed.state(0).unwrap().p[1], None);
		assert!(placed.state(1).is_none());
		assert_eq!(placed.frames_len(), 2);
	}
}
