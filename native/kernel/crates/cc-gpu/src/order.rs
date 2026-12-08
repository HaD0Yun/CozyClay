//! Which items are drawn and in what order (three's render lists).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLRenderLists.js 257 (painterSortStable, reversePainterSortStable, opaque / transmissive / transparent)`
//! - `node_modules/three/src/renderers/WebGLRenderer.js (projectObject: frustum culling, layers, sortObjects, z from the view matrix)`
//!
//! Measured by: pictures (draw order shows in the transparent and coplanar cases).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::{DrawList, Layer};

/// One entry of a render list: the item, the material group it draws (index into `Item::materials` and the mesh's
/// group range), and the sort keys three uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
	pub item: usize,
	pub group: Option<usize>,
	pub render_order: i32,
	pub material_id: u32,
	pub z: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Lists {
	pub opaque: Vec<Entry>,
	pub transmissive: Vec<Entry>,
	pub transparent: Vec<Entry>,
}

/// The lists three builds for `list` drawn for `layer` (frustum culled, sorted as three sorts them).
pub fn lists(list: &DrawList, layer: Layer) -> Lists {
	let _ = (list, layer);
	unimplemented!("picture-core: order::lists")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("order ({} captures)", inputs.captures().len()), "not ported")]
}
