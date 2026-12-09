//! The Studio viewport ported one to one: a document at a frame becomes a cc-gpu draw list; orbit, selection, gizmos
//! and drags. The JS original is the specification (PORT-FULL.md, PORT-screen.md).
//!
//! `types` and `oracle` are the map's; each lane writes only its own folder: `camera` (screen-camera), `scene`
//! (screen-scene), `handles` (screen-handles), `page` (screen-page).

pub mod oracle;
pub mod types;

pub mod camera;
pub mod handles;
pub mod page;
pub mod scene;
// PORT-BIND.md: the editor furniture, a slot file per kind
pub mod furniture;
// Sculpt mode: part pick and part gizmo (lane sm-parts)
pub mod sm_parts;
