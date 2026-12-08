//! Port of `src/scene-objects.js` (1281 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Part ported here: kinds, sizes, defaults and the draw of a record; the gizmo patches (translatePatch, rotatePatch, scalePatch, screenRotatePatch, wrapAngle) are screen-handles' handles/object_patch.rs.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `isEmptyObject`.
pub fn is_empty_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js isEmptyObject")
}

/// JS `supportHeightForObject`.
pub fn support_height_for_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js supportHeightForObject")
}

/// JS `cutoutFootprint`.
pub fn cutout_footprint(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js cutoutFootprint")
}

/// JS `sceneObjectHierarchyId`.
pub fn scene_object_hierarchy_id(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js sceneObjectHierarchyId")
}

/// JS `sceneObjectIdFromHierarchy`.
pub fn scene_object_id_from_hierarchy(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js sceneObjectIdFromHierarchy")
}

/// JS `createSceneObject`.
pub fn create_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createSceneObject")
}

/// JS `createCutoutObject`.
pub fn create_cutout_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createCutoutObject")
}

/// JS `duplicateCutoutOptions`.
pub fn duplicate_cutout_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateCutoutOptions")
}

/// JS `createMeshObject`.
pub fn create_mesh_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createMeshObject")
}

/// JS `duplicateMeshOptions`.
pub fn duplicate_mesh_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateMeshOptions")
}

/// JS `createSculptObject`.
pub fn create_sculpt_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createSculptObject")
}

/// JS `duplicateSculptOptions`.
pub fn duplicate_sculpt_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateSculptOptions")
}

/// JS `objectPatchFields`.
pub fn object_patch_fields(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js objectPatchFields")
}

/// JS `descendantsOf`.
pub fn descendants_of(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js descendantsOf")
}

/// JS `rigidMotionBetween`.
pub fn rigid_motion_between(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js rigidMotionBetween")
}

/// JS `carryPointByMotion`.
pub fn carry_point_by_motion(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js carryPointByMotion")
}

/// JS `updateSceneObject`.
pub fn update_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js updateSceneObject")
}

/// JS `setSceneObjectParent`.
pub fn set_scene_object_parent(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js setSceneObjectParent")
}

/// JS `setSceneObjectAttach`.
pub fn set_scene_object_attach(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js setSceneObjectAttach")
}

/// JS `removeSceneObject`.
pub fn remove_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js removeSceneObject")
}

/// JS `groupUnderNewEmpty`.
pub fn group_under_new_empty(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js groupUnderNewEmpty")
}

/// JS `normalizeSceneObject`.
pub fn normalize_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js normalizeSceneObject")
}

/// JS `serializeScene`.
pub fn serialize_scene(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js serializeScene")
}

/// JS `loadScene`.
pub fn load_scene(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js loadScene")
}

/// JS `translatePatch`.
pub fn translate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js translatePatch")
}

/// JS `rotatePatch`.
pub fn rotate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js rotatePatch")
}

/// JS `scalePatch`.
pub fn scale_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js scalePatch")
}

/// JS `screenRotatePatch`.
pub fn screen_rotate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js screenRotatePatch")
}

/// JS `objectFootprintBounds`.
pub fn object_footprint_bounds(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js objectFootprintBounds")
}

/// JS `dropToSurfacePatch`.
pub fn drop_to_surface_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js dropToSurfacePatch")
}

/// JS `placementInFront`.
pub fn placement_in_front(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js placementInFront")
}

/// JS `DEFAULT_SCENE_OBJECTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn default_scene_objects() -> Value {
	todo!("screen-scene: src/scene-objects.js DEFAULT_SCENE_OBJECTS")
}

/// JS `SCENE_STORAGE_KEY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn scene_storage_key() -> Value {
	todo!("screen-scene: src/scene-objects.js SCENE_STORAGE_KEY")
}

/// JS `SCENE_QUARANTINE_KEY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn scene_quarantine_key() -> Value {
	todo!("screen-scene: src/scene-objects.js SCENE_QUARANTINE_KEY")
}

/// JS `SCENE_VERSION`.
pub const SCENE_VERSION: f64 = 1.0;

/// JS `wrapAngle`.
pub fn wrap_angle(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js wrapAngle")
}

/// JS `OBJECT_LIBRARY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_library() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_LIBRARY")
}

/// JS `CUTOUT_KIND` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn cutout_kind() -> Value {
	todo!("screen-scene: src/scene-objects.js CUTOUT_KIND")
}

/// JS `CUTOUT_THICKNESS`.
pub const CUTOUT_THICKNESS: f64 = 0.02;

/// JS `CUTOUT_DEFAULT_HEIGHT`.
pub const CUTOUT_DEFAULT_HEIGHT: f64 = 1.8;

/// JS `MESH_KIND` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn mesh_kind() -> Value {
	todo!("screen-scene: src/scene-objects.js MESH_KIND")
}

/// JS `SCULPT_KIND` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn sculpt_kind() -> Value {
	todo!("screen-scene: src/scene-objects.js SCULPT_KIND")
}

/// JS `EMPTY_KIND` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn empty_kind() -> Value {
	todo!("screen-scene: src/scene-objects.js EMPTY_KIND")
}

/// JS `EMPTY_MARKER_SIZE`.
pub const EMPTY_MARKER_SIZE: f64 = 0.3;

/// JS `OBJECT_MENU_ENTRIES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_menu_entries() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_MENU_ENTRIES")
}

/// JS `SCENE_ATTACH_BONES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn scene_attach_bones() -> Value {
	todo!("screen-scene: src/scene-objects.js SCENE_ATTACH_BONES")
}

/// JS `tidyAngle`.
pub fn tidy_angle(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js tidyAngle")
}

/// JS `OBJECT_COLORS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_colors() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_COLORS")
}

/// JS `normalizeObjectColor`.
pub fn normalize_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js normalizeObjectColor")
}

/// JS `rememberObjectColor`.
pub fn remember_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js rememberObjectColor")
}

/// JS `readStoredObjectColors`.
pub fn read_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js readStoredObjectColors")
}

/// JS `writeStoredObjectColors`.
pub fn write_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js writeStoredObjectColors")
}

/// JS `isEffectivelyHidden`.
pub fn is_effectively_hidden(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js isEffectivelyHidden")
}

/// JS `objectSize`.
pub fn object_size(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js objectSize")
}
