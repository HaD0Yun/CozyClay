//! compiler/seam `HoldHook` for `HeldKeys`: object_keys::HoldHook (holdHook) on the running compile (group seam-env).
#![allow(unused_variables, unused_imports)]

/// The hold hook a compile keeps in out.ctx.hold. Its fields are the group's to choose.
pub struct HeldKeys;

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use crate::v3::compiler::channels::Baked;
use crate::v3::compiler::compile::{Engine, Out, Solved};
use crate::v3::compiler::hold::Held;
use crate::v3::compiler::math::{M3, V3};
use crate::v3::compiler::pose::{Chans, Diag, Res};
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::js::JsVal;
use crate::v3::compiler::seam::*;

impl crate::v3::compiler::seam::HoldHook for HeldKeys {
	fn lead(&self, out: &Out, k: &str, f: f64, s: &State, c: &Chans) -> Res<Option<Held>> {
		unimplemented!("seam-env: HoldHook::lead")
	}
	fn attaching(&self, id: &str) -> bool {
		unimplemented!("seam-env: HoldHook::attaching")
	}
	fn span(&self, out: &Out, key: &str) -> Res<(f64, f64)> {
		unimplemented!("seam-env: HoldHook::span")
	}
	fn first_key(&self, out: &Out, key: &str) -> Res<f64> {
		unimplemented!("seam-env: HoldHook::first_key")
	}
	fn plain_frame(&self, out: &Out, g: f64) -> Res<Option<Rc<Solved>>> {
		unimplemented!("seam-env: HoldHook::plain_frame")
	}
}
