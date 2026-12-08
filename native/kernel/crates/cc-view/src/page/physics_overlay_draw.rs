//! `src/physics-overlay.jsx` (54 lines at 251d40bb), lane screen-page: the React component `PhysicsOverlayLayer`.
//!
//! Ported as its choices: the overlay's parts for a frame are `physics_overlay::overlay_update`. Not ported: the meshes it draws. A ghost is a clone of the live rig posed from a take
//! v3 (character-playback.js `playTakeFrame` over motion3 playback) and the physics overlay's numbers come from
//! motion3/physics-view.js; motion3 is not in the kernel (PORT-screen.md: pose and IK editing and motion3 are an
//! owner decision), and the corpus has none of them on (each is off by default or needs an agent's draft).
