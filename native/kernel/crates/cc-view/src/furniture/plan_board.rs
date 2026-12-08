//! Furniture slot `plan_board` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: planview.jsx 985, plan-cast-ring.jsx 55, plan-diagram.js (the Top-View board on PLAN_LAYER).
use super::shot_ghost::stage_graph::Stage;
use super::{Ctx, Furniture};
use crate::page::session::Studio;

pub fn stages(_studio: &Studio) -> Vec<Stage> {
	Vec::new()
}

pub fn draw(ctx: &Ctx) -> Furniture {
	super::crane_marks::join(stages(ctx.studio).iter().map(|s| s.finish().0).collect())
}
