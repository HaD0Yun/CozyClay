//! The motion3 port (src/motion3): one Rust module per JS module, by the JS's tree. The compiler (src/motion3/compiler)
//! is `compiler`; it meets the other motion3 modules through `compiler::seam`.
pub mod compiler;
pub mod qa;
pub mod fix;
pub mod schema;
pub mod rigs;
pub mod skills;
pub mod val;
