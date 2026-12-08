//! Furniture slot `shot_inset` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: dualview.jsx's inset of the shot camera.
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use cc_doc::json::Value;

pub fn record(_studio: &Studio) -> Value {
	Value::Null
}

pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
