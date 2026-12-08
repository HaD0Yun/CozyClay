//! Port of `src/character-rig.js` (92 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `importedModelId`.
pub fn imported_model_id(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js importedModelId")
}

/// JS `importedRigOf`.
pub fn imported_rig_of(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js importedRigOf")
}

/// JS `registerCastRigs`.
pub fn register_cast_rigs(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js registerCastRigs")
}

/// JS `RIG_TEMPLATE_IDS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rig_template_ids() -> Value {
	todo!("screen-scene: src/character-rig.js RIG_TEMPLATE_IDS")
}

/// JS `isImportedModel`.
pub fn is_imported_model(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js isImportedModel")
}

/// JS `isImportedCharacter`.
pub fn is_imported_character(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js isImportedCharacter")
}

/// JS `importedRigData`.
pub fn imported_rig_data(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-rig.js importedRigData")
}
