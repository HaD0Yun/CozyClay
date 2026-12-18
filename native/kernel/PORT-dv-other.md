# Lane dv-other: the picture device's remaining causes, and the physics overlay in exports and captures

The JS is the reference (src/props.jsx, src/stage-finish.js, src/stage-finish-surface.js, src/scene-objects.js,
src/object-glow.js, src/effects/effect-meshes.js, and the physics overlay of src/physics-overlay.jsx /
src/physics-overlay.js as they stood before their deletion, `ef6f19b7^` and `c840880f^`).

## What is ported

1. **A glass primitive's shadow under a flat look** (cc-gpu `frame.rs` `Extras::cast_with_pane`, `shadow.rs`
   `panes_cast` / `casts`, `graph/shadow_maps.rs`; cc-viewport `list.rs`, `capture.rs`, `tool_picture.rs`).
   props.jsx `Primitive` sets `castShadow={!(look.transmission > 0)}` at each render. Under the bands or the plain
   look, stage-finish-surface.js `applySurfaceLook` sets the look's own `transmission` to 0 (the glass pane), so the
   primitive's next render casts. The binding marks the materials of a transmitting primitive that is not a plane
   (a plane never casts) and whose record does not glow (object-glow.js turns a glowing mesh's shadow off every
   frame). The shadow pass and the shadow fit count those items as casters while the list's finish makes panes.
   A sculpt part keeps `castShadow` as buildSculptGroup set it once (sculpt-geometry.js): no change there.
2. **The record transform the Studio holds after it opens a file** (cc-viewport `picture.rs` `view_doc`,
   `transform_limits`). scene-objects.js `normalizeSceneObject` puts every record through `TRANSFORM_LIMITS` when the
   page opens a project: x and z within the room, y from 0 up, turns wrapped to [-180, 180), scales 0.01 to 100.
   A record carried on a bone keeps local numbers, and the clamp applies to them too (a hat at y -0.2 under the head
   is drawn at y 0). The picture chain now reads each record so.
3. **The scene under a finish look at half-float precision** (cc-gpu `device.rs` `draw_scene_mode`). stage-finish.js
   draws the scene into its `drawn` target with `type: THREE.HalfFloatType`. The kernel drew into RGBA8. The many faint
   layers of a smoke, steam or dust effect then blended with 8-bit rounding at each layer, which left a mottled
   pattern that the JS does not have. A list with the stage-finish pass now draws its scene, and the effects pass over
   it, into `Rgba16Float`. Without the finish the target stays the canvas-like RGBA8.
4. **An effect's tone under a finish look** (cc-gpu `graph/effects.rs` `finish_tone`). stage-finish.js sets
   `renderer.toneMapping = look.tone` and `renderer.toneMappingExposure = before.exposure * look.exposure` before it
   draws the scene. The particle and ribbon programs tone map themselves (`#include <tonemapping_fragment>` in
   effect-meshes.js `effectOut`), so in the Studio smoke, steam, dust and fire take the look's curve (Neutral) and
   exposure (the stage's times 1.3). The kernel's effects pass took the list's own (ACES, the stage's exposure). A
   kernel list whose finish pass says it holds the stage's own tone (`beauty` false, `finish::stage_pass`) now gives
   the effects pass the look's tone and exposure. A traced list holds the finish's tone already and is left as it is.
5. **The physics overlay in page exports and captures** (cc-view `page/overlays.rs` `physics_at`, `active_in`;
   cc-viewport `export.rs` `PageOverlays`, `export_overlays`, `Report::physics_overlay`; src/kernel/bind/export.js
   `sendOverlays`, src/kernel/capture-kernel.js). physics-overlay.jsx drew the overlay on SHOT_LAYER, so the export's
   capture camera and the framing capture drew it, posed for the recorded frame (App.jsx `applyExportFrame` ran
   `syncPhysicsOverlays(frame)`), never in the top view. The page now hands its overlay setting
   (physics-overlay-settings.js) and its active character (cast.js `activeChar`) to the viewport module before each
   export frame and each capture. The export list adds the overlay that the viewport session draws at that frame,
   on both layers. The kernel arm has no such setting and draws none, as the Studio draws none by default.

## Measures

`examples/export-overlays.rs`: each recorded physics show of the page-overlays corpus, opened in the viewport
session with every part on. The export list at the session's frame must hold the session's overlay items, one for
one (mesh, matrix, materials, order, layer). It prints `"sign":"export-physics-overlay"` when it adds any.
The picture measure is the box's stills measure against the JS reference (024d picture corpus).

## Not ported

- The JS reference of document 67767de3 (3 frames) has a box drawn tilted. That tilt is not in its document: it is
  the rotation the same record id had at the last frame of the document the reference run opened before it
  (63258e1e, a routed box). react-three-fiber leaves an imperatively set quaternion in place when the next project's
  props do not change. This is state carried from one project to the next, not a rule of the document, so it is not
  ported.

## Measured (box, 2026-12-10)

690 stills against the JS: 616 pass (base 600), mean of means 0.542 (base 0.974), 559 frames closer, 3 farther (all
still passing), 0 base passes lost. Of the 16 other-device frames, 15 pass; 67767de3 toon-f119 does not (above).
Export overlays: 152 of 152 physics shows draw the session's overlay in the export list (3,748 items).

## Review

No code changed. The 3 farther frames (5e442376 toon f0, f239, f479; mean 0.31 to 0.56, all passing) come from the
half-float scene target, not from the effects' tone (the document has no effect): with that one line taken out they
return to 0.31 to 0.34. The blue channel is 1 higher than the JS on 17 % of the pixels. Kept, as the same target
brings 559 frames closer. The contact sheets drawn by the hidden three.js rig (`ports.renderFrameBuffer`) still draw
no physics overlay; they get it once they draw through the kernel capture, which hands the overlay setting over.
