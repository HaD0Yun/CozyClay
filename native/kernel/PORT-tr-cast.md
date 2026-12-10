# The cast's reads, pose tiles and the lowvis viewer on the kernel (lane tr-cast)

Method: read the JS, write or bind the Rust, switch the callers, delete the JS. Checked by unit tests beside the Rust
(expected values from the JS run once in Node) and the Node tests of the touched files; no picture run.

## Rust

| Rust | JS it ports | how the page asks |
|---|---|---|
| cc-pose `m/prompt_cast.rs` | `prompt-cast.js`, character-name.js `promptDescription` | `cast.promptSubjects` |
| cc-pose `m/commands_elements_take_read.rs` | `commands/elements/take-read.js`, `domains/motion/spec-id.js` | `cast.readTake`, `cast.readCastTakes`, `cast.readStage`, `cast.withLiveTakes` |
| cc-pose `m/domains_cast_placement.rs` | `domains/cast-placement.js` (`redirect`) | `cast.redirect` |
| cc-pose `m/commands_motion_timing.rs` (existing) | `commands/motion-timing.js` | `motion.timing`, `motion.timingDeclarations` |
| cc-gpu `part_colours.rs` (existing) | `part-colours.js` `PART_COLOURS` | `cast.partColours` |
| cc-told `studio/take.rs`, `studio/attach.rs` (existing) | `lowvis/studio/take.js`, `attach.js` | `lowvis.clipTrack`, `lowvis.middleBind`, `lowvis.attachOf`, `lowvis.eulerXYZ`, `lowvis.turnOnBone`, `lowvis.attachTable` |
| cc-viewport `pose_thumb.rs` | `pose-thumbs.js` (over cc-pose `rig_model`, `poses`) | card picture kind `pose` (`thumb_png`) |
| cc-viewport `lowvis_viewer.rs` | `lowvis/viewer/scene.js`, the scene side of `viewer/main.js`, `lowvis/grip.js` | `viewer.load`, `viewer.layout`, `viewer_paint` |

All methods are in the viewport module (`cc-viewport/src/cast.rs`, `lowvis_viewer.rs`, `web.rs`); the page's glue is
`src/kernel/cast-kernel.js`, `src/kernel/lowvis-kernel.js` and `src/kernel/bind/export.js` `renderPoseThumb`.
cc-viewport now names cc-told and cc-motion as dependencies (they were already linked through cc-measure's page
feature); the viewer cuts a clip's lines with cc-told's `line_segments`.

## Behaviours that changed

- A value sent to these reads goes through JSON: undefined fields are left out, -0 is 0, a typed array in a document
  read comes back as the object JSON makes of it. The lowvis reads send a clip's typed tracks as number arrays.
- `attachOf` asks `poseAt` for every frame before the kernel decides (the JS stopped early for a prop it refuses).
- Pose tiles: the rig's skin is skinned on the CPU and its normals are computed from the posed triangles (the JS's
  skinned the look's own normals); the rig is built per tile (the JS kept one per model). No warm-up at startup.
- The /lowvis/ page draws each panel with the WebGPU device into a 2D canvas (the JS: one WebGL canvas, scissored).

Per-look and per-rig code ported as it is (rules 1, 2): the looks (cc-gpu, unchanged), the X Bot's MIDDLE_BIND and
finger curls (cc-told), PART_COLOURS' Mixamo bone names, ATTACH_BONE_OF.
