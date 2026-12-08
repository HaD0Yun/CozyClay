//! Furniture slot `rail_handles` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: CameraRailScenePreview, ShotPathPreview (stage-editor-gizmos.jsx), rail-dot-drag.js 23. To bind: the meshes and overlays it draws for the session's state, the same as the
//! JS draws them (the screen corpus and the bind corpus of PORT-BIND.md record its nodes, with owner marks), its pick
//! proxies answered by the handles' pickers. Answers nothing until bound.
use super::{Ctx, Furniture};

pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
