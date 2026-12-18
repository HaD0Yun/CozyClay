//! Sculpt mode's part pick and part gizmo on the kernel (lane sm-parts): the pure parts the viewport module's
//! `sculptParts.*` methods drive (cc-viewport `sm_parts.rs`).
//!
//! - `edit`: src/sculpt-part-edit.js, the gizmo's arithmetic (the part's frame, the edit a drag writes, the preview).
//! - `controls`: three.js TransformControls, which sculpt-part-gizmo.jsx drives.
//! - `view`: the camera the main pane is picked through (fitVisiblePane, then DualRender's visible view offset).
//!
//! The pick itself is `handles::sculpt_pick::pick_sculpt_part` over the hits of `handles::raycast`.
pub mod controls;
pub mod edit;
pub mod view;
