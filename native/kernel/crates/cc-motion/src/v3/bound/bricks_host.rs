//! bricks/host `Host` for `BrickHost`: the fill's compile runs here; the network's answers still come from the page
//! (`Replay`) (group seam-env).
#![allow(unused_variables, unused_imports)]

pub struct BrickHost<'a> {
	pub replay: crate::v3::bricks::host::Replay<'a>,
}

use std::rc::Rc;
use crate::v3::bricks::model_io::Feed;
use crate::v3::bricks::{mat3, num, numf, vec3, Compiled, Group, State};
use cc_doc::Value;
use crate::v3::bricks::host::*;

impl crate::v3::bricks::host::Host for BrickHost<'_> {
	fn compile(&mut self, spec: &Value) -> R<Rc<Compiled>> {
		unimplemented!("seam-env: Host::compile")
	}
	fn run(&mut self, feed: &Feed) -> R<RunOut> {
		unimplemented!("seam-env: Host::run")
	}
}
