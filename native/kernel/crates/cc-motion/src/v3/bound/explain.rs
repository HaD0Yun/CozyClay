//! qa/seam_b `Explain` for `Explained`: the explain context (qa/explain.rs Ctx) as the second half reads it (group
//! seam-qb).
#![allow(unused_variables, unused_imports)]

use std::rc::Rc;
use crate::math as jm;
use crate::v3::qa::seam_b::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::qa::seam_b::Explain for crate::v3::bound::Explained<'_, O> {
	fn sk(&self) -> &dyn Sk {
		unimplemented!("seam-qb: Explain::sk")
	}
	fn out(&self) -> &dyn Out {
		unimplemented!("seam-qb: Explain::out")
	}
	fn spec(&self) -> &JsVal {
		unimplemented!("seam-qb: Explain::spec")
	}
	fn fr(&self, f: i64) -> &Frame {
		unimplemented!("seam-qb: Explain::fr")
	}
	fn rel(&self, f: i64) -> i64 {
		unimplemented!("seam-qb: Explain::rel")
	}
	fn keys(&self, ch: &str) -> Vec<KeyRef> {
		unimplemented!("seam-qb: Explain::keys")
	}
	fn bracket(&self, ch: &str, f: f64) -> (Option<KeyRef>, Option<KeyRef>) {
		unimplemented!("seam-qb: Explain::bracket")
	}
	fn cause(&self, ch: &str, f: i64) -> String {
		unimplemented!("seam-qb: Explain::cause")
	}
	fn hand(&self, k: &str, f: i64) -> HandDrive {
		unimplemented!("seam-qb: Explain::hand")
	}
}
