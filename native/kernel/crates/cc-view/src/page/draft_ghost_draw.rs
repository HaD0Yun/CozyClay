//! `src/draft-ghost.jsx` (129 lines at 251d40bb), lane screen-page: the React component `DraftGhost`.
//!
//! Ported as its choices: whether the draft shows, its opacity and frame are `draft_ghost.rs`; its slot's choices are `ghost_set::update_slots`. Not ported: the meshes it draws. A ghost is a clone of the live rig posed from a take
//! v3 (character-playback.js `playTakeFrame` over motion3 playback) and the physics overlay's numbers come from
//! motion3/physics-view.js; motion3 is not in the kernel (PORT-screen.md: pose and IK editing and motion3 are an
//! owner decision), and the corpus has none of them on (each is off by default or needs an agent's draft).
