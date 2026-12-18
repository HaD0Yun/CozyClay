//! load `LoadOut` for `Compiled` (group seam-lanes).
use std::ops::Deref;

use super::super::compiler::compile::Out;
use super::super::load::LoadOut;
use super::Compiled;

impl<O: Deref<Target = Out>> LoadOut for Compiled<O> {
	/// out.baked?.[ch]?.[f] (compile.js ctx.weightAt reads the same)
	fn baked(&self, ch: &str, f: f64) -> Option<f64> {
		self.out.weight_at(ch, f)
	}
}

#[cfg(test)]
mod tests {
	use super::super::compiled_out::tests::keyed;
	use super::*;

	#[test]
	fn reads_the_baked_weights() {
		let c = Compiled::new(keyed(0));
		assert_eq!(LoadOut::baked(&c, "w_cup_l", 6.0), Some(1.0));
		assert_eq!(LoadOut::baked(&c, "yaw", 11.0), Some(90.0));
		assert_eq!(LoadOut::baked(&c, "nope", 6.0), None);
		assert_eq!(LoadOut::baked(&c, "yaw", 12.0), None);
		assert_eq!(LoadOut::baked(&c, "yaw", 2.5), None);
	}
}
