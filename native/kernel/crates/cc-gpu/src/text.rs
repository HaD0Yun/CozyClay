//! Text objects: flat lettering on a card, or solid letters from the bundled typeface.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/text/text-object.jsx 106` (flat lettering: a canvas texture; solid letters: TextGeometry)
//! - `src/text/text-record.js 122` (textIsSolid, textLayout: the measured box)
//! - `src/auto-flat.js 10`
//! - `node_modules/three/examples/jsm/geometries/TextGeometry.js 102`, `src/geometries/ExtrudeGeometry.js 910`, `src/extras/ShapeUtils.js 114` and its earcut, `examples/jsm/loaders/FontLoader.js 262` (glyph outlines of `src/text/fonts/helvetiker-bold.typeface.json`)
//!
//! Measured by: the text objects' nodes of the dumps (solid letters: vertices; flat lettering: the card and its
//! texture, see PORT-PICTURE.md "Not ported" for the browser's own lettering).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;
use cc_doc::json::Value;

/// `textLayout(text)`: the measured box (width, height) and lines.
pub fn text_layout(text: &Value) -> Value {
	unimplemented!("picture-figure: text::text_layout")
}

/// A text record as drawn: the card with its lettering, or the solid letters.
pub fn text_object(object: &Value) -> Fragment {
	unimplemented!("picture-figure: text::text_object")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("text ({} captures)", inputs.captures().len()), "not ported")]
}
