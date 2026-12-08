//! The types both told lanes code against (map's file, read only for the lanes; PORT-told.md "Shared types").
//!
//! Values cross between modules as the JS's do: `cc_motion::js::JsVal` (a JS value: objects keep their key order,
//! typed arrays their type), results as `cc_motion::types::Res` (a refusal's words are text a model reads). A lane may
//! give a function only its own modules call a Rust type; a function the other lane calls keeps its stub's signature.
//!
//! What the told group reads from other groups, as traits, so neither lane waits for them:
use cc_motion::js::JsVal;
use cc_motion::types::Res;

/// The shape maker's meshes of what the Studio draws (crate cc-shape, group shape). Until it lands, a lane answers it
/// from the told oracle's records (oracle-answer.mjs: `parts` and `meshes/<sha256>.json`).
pub trait Drawn {
	/// The drawn parts of a scene object row, as the page's describe { parts: true } tells them (tops.js objectParts on
	/// the meshes the Studio builds of the row, human-kernel-install.mjs drawnParts); None where the JS gives null.
	fn parts(&self, row: &JsVal) -> Option<JsVal>;
	/// The triangle soups of every shown object of the rows, in each object's own frame with its scale applied (gaps.js
	/// partsOf over human-kernel-install.mjs drawnGroups): (object id, soups; a soup is the 9 numbers of each triangle).
	fn soups(&self, objects: &JsVal) -> Vec<(String, Vec<Vec<f32>>)>;
}

/// The motion writer: the model session the host runs (src/lowvis/pi/harness.mjs runScene, not ported). The answer lane
/// hands it what runScene is given (the request text, the writer's scene, variant, off, bodies, shapes, kept) and gets
/// back what runScene answers (final scene, spec and clip, report, missing, compiles, ...); the compile lane's tool
/// (pi/compile_tool.rs) is what the writer calls meanwhile.
pub trait Writer {
	fn run(&mut self, args: &JsVal) -> Res<JsVal>;
}
