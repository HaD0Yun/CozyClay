# cc-view scene: the document at a frame as a draw list (lane screen-scene)

This lane's part of PORT-screen.md, kept beside its code because the lane writes only this folder; the join moves
it under PORT-screen.md's "Ported as it is" and "Interface needs".

## Entry points

- `draw_at(doc, frame, cams, setup, show) -> SceneDraw`: the App.jsx Canvas children this lane owns, in mount order:
  StageLights, GridFloor or Room, SetProps, one LowvisSkin per rig character, the characters' group. Each
  `ItemInfo` carries kind, name, layers mask, owner marks, the f64 world matrix, the geometry summary, the three.js
  material types and `part` (`floor`, `props`, `skin`, `cast`) so the page lane can put the other lanes' items
  (key-light puck before `floor`; ghosts, gizmos, editor handles, plan board, camera marks after `cast`) where the
  page mounts them.
- `summary(draw)`: page.js DRAW's `items`, `lights`, `background`, `fog`.
- `object_size(record)`; `scene_objects::{update_scene_object, set_scene_object_parent, set_scene_object_attach,
  remove_scene_object, descendants_of, rigid_motion_between, carry_point_by_motion, object_footprint_bounds,
  drop_to_surface_patch, placement_in_front, wrap_angle, tidy_angle, transform_limit}` for the editing lanes;
  `object_path::*` (routes), `object_travel::*` (travel, take tracks), `held_object_pose::*`,
  `stage_attach_frames::attach_frame_matrix`, `sample_at::sample_at` (the camera branch handed in by screen-camera).
- `EditorShow::default()` is the oracle's page: light UI theme, grid view off.

## Measured (2026-12-08, Mac)

| check | inputs | same |
|---|---|---|
| this lane's items of every recorded draw (`oracle_scene.rs`) | 368 draws, 16,706 items | 368 of 368 draws; every item; lights 368; background and fog 368 |
| the cube look against three.js itself (`looks.rs`) | 54 pieces | 54, bit for bit (positions and indices) |
| take playback (`stage_characters.rs`), seeded raw tracks | 48 posed draws | 48 |
| routes (`object_path.rs`), seeded records | 300 routes x 6 frames | 300 |
| light records (`scene_lights.rs`), seeded | 120 | 120 |
| updateSceneObject on the corpus documents (`scene_objects.rs`) | 348 patches | 348 |

## Ported as it is

- The fill and rim lights' targets stand at the lights themselves (stage-finish-surface.js moves them under the toon
  finish), so their direction is zero; the draw carries those targets as the JS page has them.
- The scene's background reads as the flat sky colour even with a sky gradient (stage-sky.jsx swaps it per camera in
  onBeforeRender); the draw records the flat colour as the page does.
- A record with no `rot` gets a NaN turn (props.jsx `object.rot * DEG` has no default), as in the JS.
- `poseMemberAtFrame(rig, clip, state, frame, blend, pose)` applies `pose` as a POSE_BONES map, but the App passes the
  whole pose record (`{ id, bones, ... }`), so it turns no bone (App.jsx 352, domains/motion.js 681); the
  RiggedCharacter effect's own applyPose is what poses the rig. The port poses through the latter only.
- updateSceneObject moves a record whose stored x, y or z is missing by NaN (`TRANSFORM_LIMITS[axis](value) -
  target[axis]`), as in the JS.

## Not ported (and why)

- A sculpt's clay parts (shared-sculpt.js and src/sculpt*: the shape group); its group and selection cage are drawn.
- Imported meshes and characters (no reader: interface need 6); part colours (off in the page); the IK layer
  (motion/ik.js, PORT-screen.md: no); a take source with no `raw` (motion3 compile); a held track's `hold` channel.
- Materials beyond their type and JS parameters (the picture group's): coplanar-depth.js ranks, primitive-look.js,
  auto-flat.js, object-glow.js, object-colors.js. The effects' particles (EffectsLayer, picture group).
- sculpt-part-outline.jsx (sculpt mode's turntable layer), stable-items.js, character-rig.js, the remaining
  scene-objects.js record makers (create*, normalize*, serialize, load: they normalize through the shape group's
  sculpt-recipe.js and other groups' record modules).

## Interface needs (frame.rs)

1. `Item.layers: u32`: the masks 1, 4, 32 are carried in `ItemInfo.layers`; `Item.layer` gets Both for mask 1.
2. `Item.transform` is f32: the f64 world matrix is in `ItemInfo.world`.
3. Material type names: `ItemInfo.material_types`; every material is a `Material::Program` named `<js file>#<export>`
   with the JS parameters.
4. Pick: owner marks are in `ItemInfo.owner`; `Item.pick` is the item's number in the draw.
5. A directional light whose target is its own position (the fill lights) has no direction in `Light::Directional`.

## Rules (RULES.md)

- 1, 2: no code for one object, scene or motion was added; the JS's per-kind code (Primitive per kind, the cube look's
  one figure, the light kinds) is ported as it is.
- 7: what the corpus does not reach (takes: its documents carry their tracks stripped; routes; light kinds) is
  checked on seeded inputs built from the JS modules' own vocabulary, named above.
- 0: no picture is judged here: this lane gives the draw list; the pictures are the page and picture lanes'.
