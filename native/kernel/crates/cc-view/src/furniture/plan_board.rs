//! Furniture slot `plan_board` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: planview.jsx 985, plan-cast-ring.jsx 55, plan-diagram.js. To bind: the meshes and overlays it draws for the session's state, the same as the
//! JS draws them (the screen corpus and the bind corpus of PORT-BIND.md record its nodes, with owner marks), its pick
//! proxies answered by the handles' pickers. Answers nothing until bound.
use super::{Ctx, Furniture};

pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
