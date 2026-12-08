//! Furniture slot `sculpt_part_gizmo` (furniture/mod.rs). Owner: lane bind-furniture-edit (PORT-BIND.md).
//!
//! The JS original: sculpt-part-gizmo.jsx 159, sculpt-part-outline.jsx 72. To bind: the meshes and overlays it draws for the session's state, the same as the
//! JS draws them (the screen corpus and the bind corpus of PORT-BIND.md record its nodes, with owner marks), its pick
//! proxies answered by the handles' pickers. Answers nothing until bound.
use super::{Ctx, Furniture};

pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
