//! `src/view-ghosts.jsx` (51 lines at 251d40bb), lane screen-page: the React component `ViewGhosts`.
//!
//! Ported as its choices: which frames get a ghost and how each looks are `view_ghosts.rs`; what each slot shows is `ghost_set::update_slots`. Not ported: the meshes it draws. A ghost is a clone of the live rig posed from a take
//! v3 (character-playback.js `playTakeFrame` over motion3 playback) and the physics overlay's numbers come from
//! motion3/physics-view.js; motion3 is not in the kernel (PORT-screen.md: pose and IK editing and motion3 are an
//! owner decision), and the corpus has none of them on (each is off by default or needs an agent's draft).
