//! Port of `src/stable-items.js` (83 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `createStableItemId`.
pub fn create_stable_item_id(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js createStableItemId")
}

/// JS `normalizeStableItems`.
pub fn normalize_stable_items(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js normalizeStableItems")
}

/// JS `requireStableItem`.
pub fn require_stable_item(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js requireStableItem")
}

/// JS `updateStableItem`.
pub fn update_stable_item(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js updateStableItem")
}

/// JS `removeStableItem`.
pub fn remove_stable_item(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js removeStableItem")
}

/// JS `insertStableItemBefore`.
pub fn insert_stable_item_before(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stable-items.js insertStableItemBefore")
}
