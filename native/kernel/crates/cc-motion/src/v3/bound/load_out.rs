//! load `LoadOut` for `Compiled` (group seam-lanes).
#![allow(unused_variables, unused_imports)]

use std::rc::Rc;
use crate::v3::carried::is_carried;
use crate::v3::compiler::anchors::arm_reach;
use crate::v3::compiler::math::{add, apply, len, norm, scale, sub, t, V3};
use crate::v3::compiler::pose::side_name;
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::v3::edit_vals::{arr, entries, get, truthy, v3_of};
use crate::v3::free_motion::rest_of;
use crate::v3::mass::mass_of;
use crate::v3::object_pose::{hand_of, object_pose_at, parts_of, span_of, PoseOut};
use crate::v3::qa::seam_b::{Fix, Group, Hint, Issue, JsVal, Ops};
use crate::v3::seat::SETTLE;
use crate::math as jm;
use cc_doc::json::Value;
use crate::v3::load::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::load::LoadOut for crate::v3::bound::Compiled<O> {
	fn baked(&self, ch: &str, f: f64) -> Option<f64> {
		unimplemented!("seam-lanes: LoadOut::baked")
	}
}
