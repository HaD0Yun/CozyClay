//! edit_lanes `CompiledOut` for `Compiled`: compile.js out as the edit modules read it (group seam-lanes).
#![allow(unused_variables, unused_imports)]

use crate::v3::edit_vals::{get, m3_of, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use crate::v3::edit_lanes::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::edit_lanes::CompiledOut for crate::v3::bound::Compiled<O> {
	fn f0(&self) -> i64 {
		unimplemented!("seam-lanes: CompiledOut::f0")
	}
	fn frames_len(&self) -> usize {
		unimplemented!("seam-lanes: CompiledOut::frames_len")
	}
	fn frame_count(&self) -> usize {
		unimplemented!("seam-lanes: CompiledOut::frame_count")
	}
	fn fps(&self) -> f64 {
		unimplemented!("seam-lanes: CompiledOut::fps")
	}
	fn state(&self, i: usize) -> Option<&State> {
		unimplemented!("seam-lanes: CompiledOut::state")
	}
	fn channels(&self, i: usize) -> Vec<(String, f64)> {
		unimplemented!("seam-lanes: CompiledOut::channels")
	}
	fn prop_point(&self, i: usize, prop: &str, point: &str) -> Option<V> {
		unimplemented!("seam-lanes: CompiledOut::prop_point")
	}
	fn sk(&self) -> &Skeleton {
		unimplemented!("seam-lanes: CompiledOut::sk")
	}
	fn spec(&self) -> &Value {
		unimplemented!("seam-lanes: CompiledOut::spec")
	}
	fn scene(&self) -> &Value {
		unimplemented!("seam-lanes: CompiledOut::scene")
	}
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>> {
		unimplemented!("seam-lanes: CompiledOut::objects_at")
	}
	fn time_map(&self, f: f64) -> Option<f64> {
		unimplemented!("seam-lanes: CompiledOut::time_map")
	}
	fn has_time_map(&self) -> bool {
		unimplemented!("seam-lanes: CompiledOut::has_time_map")
	}
	fn baked(&self, ch: &str) -> Option<Vec<f64>> {
		unimplemented!("seam-lanes: CompiledOut::baked")
	}
	fn baked_channels(&self) -> Vec<String> {
		unimplemented!("seam-lanes: CompiledOut::baked_channels")
	}
	fn baked_value(&self) -> Option<Value> {
		unimplemented!("seam-lanes: CompiledOut::baked_value")
	}
	fn fixed(&self) -> Value {
		unimplemented!("seam-lanes: CompiledOut::fixed")
	}
	fn set_fixed(&mut self, fixed: Value) {
		unimplemented!("seam-lanes: CompiledOut::set_fixed")
	}
	fn keys(&self) -> Value {
		unimplemented!("seam-lanes: CompiledOut::keys")
	}
}
