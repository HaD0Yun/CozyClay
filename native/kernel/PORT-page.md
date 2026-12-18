# The Studio page behind one switch: the viewport drawn by the kernel (last lane "page")

The last lane of PORT-FULL.md that binds the groups into the page: cc-view's viewport session (screen group), cc-shape's
meshes (shape group) and cc-gpu's renderer (picture group) drawing the Studio's main pane on the browser's WebGPU
device, behind the page switch `COZYCLAY_KERNEL_VIEW=1`. Nothing is ported here: the lane binds what the groups ported.
The React panels, text input and layout do not change; three.js stays in the tree and keeps running under the switch.

## What is where

| path | what |
|---|---|
| `crates/cc-viewport/src/list.rs` | cc-view's draw as cc-gpu's draw list: each `Material::Program` cc-view hands over becomes the cc-gpu kind of its three.js class with the same numbers (as `cc_gpu::from_trace` reads a recorded material); a sculpt part's look is `cc_gpu::material_look` (`lookMaterial`) over the part's own fields; a sculpt part's mesh is `cc_shape` (`buildSculptGroup`), matched by the placed part id; a scatter part becomes one item per instance; the stage rig's casting lights take the shadow `cc_gpu::lights::stage_lights` gives them. `fill_shapes` and `bind()` give cc-view the same meshes for its pickers (`cc_view::scene::set_shape_meshes`) |
| `crates/cc-viewport/src/paint.rs` | the session's picture: `session_list` (with three's camera view offset, which `frame.rs` has no field for, drawn as a wider frustum and cut), `finish` (rows flipped, overlays), `paint_native`; `SIGN` |
| `crates/cc-viewport/src/web.rs` | the page's module (wasm32): `call` (the `view.*` JSON envelope of cc-view's surface), `start_gpu` (WebGPU device), `paint(view)` (draw, read back with the browser's asynchronous map, RGBA rows), `last_paint` |
| `crates/cc-viewport/examples/viewport-picture.rs` | the same code path natively (Metal, Vulkan): `kernel.png` per captured frame |
| `crates/cc-viewport/tools/viewport-sheet.mjs` | capture the three.js viewport and the switched page's kernel canvas on the picture group's 24 sheet frames; measure (PORT-FULL.md line 4) and side by side sheets |
| `crates/cc-viewport/tools/open-check.mjs` | saved projects opened in the page (seeded, then the page's own Open): errors, project form, what the kernel viewport did |
| `src/kernel/viewport/` | the built module (`cc_viewport_bg.wasm`, `cc_viewport.js`, generated) |
| `src/kernel/view-wasm.js` | loads the module: `{ call, view, startGpu, paint }` (`viewModule(bytes)` still reads a plain C-ABI module for the screen tools) |
| `src/kernel/view-canvas.js` | the kernel canvas over the main pane (no pointer events), repainted on request |
| `src/kernel/view-page.js` | the page's setup and state read as the screen oracle reads them, so the session opens by itself |
| `src/kernel/view-shadow.js` | the session beside the three.js viewport (screen-page) plus: WebGPU start, the painter, auto open, a loaded document taken by the session |
| `src/App.jsx`, `vite.config.js` | the one place that chooses: the switch's two effects (human projects on the kernel bridge, the viewport session), as screen-page's patch, with `appContext` handed to the viewport |

Small changes outside the lane's folders, each named: `cc-gpu/src/device.rs` (`draw` split into `draw_target` and
the read-back, and `color_texture` for the page; no behaviour change), `cc-view/src/page/surface.rs` (`with_view`),
`cc-view/src/scene/mod.rs` (`set_shape_meshes`: a draw's sculpt stand-ins filled by a binder; nothing changes when none
is set), `cc-shape/src/run.rs` (the oracle runner compiled again after shapes-recipe and shapes-cut met: `ViewPolygon`
rows written whole, the compare functions' `Result`s mapped), `src/kernel/kernel-wasm.js` (screen-page's import stub
patch, the stub kept in the file so a box project does not load the viewport's glue).

## Build

```
cd native/kernel
cargo build -j 2 --release --target wasm32-unknown-unknown -p cc-viewport --lib
wasm-bindgen --target web --no-typescript --out-dir ../../src/kernel/viewport target/wasm32-unknown-unknown/release/cc_viewport.wasm
```

`wasm-bindgen` is the command-line generator of wasm-bindgen 0.2.130 (MIT OR Apache-2.0), the same version the GPU
layer already pulls in (PORT-FULL.md); it is a build tool, not a dependency of the module. The crate's direct
dependencies are workspace crates, `wgpu`, and on wasm32 `wasm-bindgen` and `wasm-bindgen-futures` (both named in
PORT-FULL.md).

## Measure

```
COZYCLAY_KERNEL_VIEW=1 COZYCLAY_FIGURE=cube COZYCLAY_LIVE_PORT=5675 node node_modules/vite/bin/vite.js --port 5671 --strictPort --host 127.0.0.1
# replay-switch.mjs (deleted) recorded the three.js viewport beside the kernel session before the three.js viewport was deleted; readable at commit 6926e9952f099847046a7478b5f5ad2ea05e84b1
node native/kernel/tools/oracle/screen/compare.mjs <js-a> <out>/kernel --part all|camera|selection|doc
node native/kernel/crates/cc-viewport/tools/viewport-sheet.mjs capture <picture corpus> <frames> [--finish off]
cargo run -j 2 --release -p cc-viewport --example viewport-picture -- <frames>
node native/kernel/crates/cc-viewport/tools/viewport-sheet.mjs sheet <frames> <sheets> [--right kernel]
node native/kernel/crates/cc-viewport/tools/open-check.mjs <out.json> <project>...
```

Switch off: the same vite command without `COZYCLAY_KERNEL_VIEW`, then `oracle.mjs replay` against `js-a`.

## Interface needs (for whoever extends frame.rs)

- A camera view offset (or the projection matrix itself): the page's editor camera has one (dualview); cc-viewport
  draws a wider frustum and cuts the window out of it.
- The editor's finish (toon look): the viewport draws through `stage-finish.js` (beauty, prepasses, marks, finish
  quad, composite) by default; cc-gpu has the finish pass but no draw loop composes the passes from a draw list, and
  its read-back blocks (no browser path). Not bound: the kernel canvas shows the stock lit draw.
- The environment light of the stage (`look.environment` is None in cc-view's list), the deck's grid lines
  (`room.jsx makeDeckMaterial`, a program the device does not draw), per-instance colours of scatter parts.

## Rules touched (RULES.md)

1, 2: nothing made for one object, motion or scene; the binding reads three.js class names and the stage rig as the JS
does (props.jsx draws a plane primitive double sided: kept, named). 3: nothing removed. 7: every number in the lane's
handoff is measured; what is not bound is listed above. 10: with the switch off the page gives the base's states on
the 87 recorded cases (all parts).

## Review: picks on three's world matrix

- `cc-view/src/handles/raycast.rs` `raycast_item` cast a mesh item through its draw transform, which `frame.rs` holds
  as f32; three.js `Mesh.raycast` uses `matrixWorld` in doubles. Where two surfaces lie in one plane (a row of boxes on
  a wall, both 0.4 deep at the same z) the f32 rounding picked the other object, which moved the orbit pivot and the
  handles, and then the document after Delete or Ctrl+D. The item's double world (`ItemInfo.world`, the same matrix
  before the cast to f32) is used now. Screen corpus (87 cases, 1,392 steps), kernel session with cc-shape meshes
  bound against `js-a`: camera 85 -> 87, selection 84 -> 87, doc 85 -> 87 of 87, natively and through the page's
  built module in Node.
- `crates/cc-viewport/examples/session-replay.rs`: the screen cases replayed natively through the bound session
  (the steps of `tools/oracle/screen/page-switch/wasm-replay.mjs`), about 10 s for the 87 cases:

```
cargo run -j 2 --release -p cc-viewport --example session-replay -- <cases> <js-a> <out> [<only prefix>]
node tools/oracle/screen/compare.mjs <js-a> <out> --part camera|selection|doc
```

## Lane tr-assets: the page's small readers in the viewport module

`crates/cc-viewport/src/tr_assets.rs` answers, through the module's `call`:

- `studio.sculptPartTree` {recipe}: Sculpt mode's part list (was `src/sculpt-pick.js`; `cc-view handles/sculpt_pick.rs`).
- `studio.draftGhost` {draft, now}: the draft ghost's state and constants (was `src/draft-ghost.js`;
  `cc-view page/draft_ghost.rs`). The viewer's switch is in `src/view-ghosts.js`, the label in `src/qa-label.js`.
- `studio.cubeCorners` {objects} and `studio.screenRect` {world, projection, pane, points}: the tour's marks
  (`src/tour-object-cue.jsx`, `src/tour-screen.js`; `cc-view page/tour_screen.rs`).

and two byte doors: `trace_rgba(request)` (verify_result's trace plot, `cc-view page/trace_plot.rs`) and
`mux_mp4(meta, data, description)` (the export's MP4 file, `cc-gpu mp4.rs`, was `src/mp4-muxer.js` over an outside
package). The page reaches them through `src/kernel/studio-kernel.js`. `src/solid-shape.js` (already a binding of
`measure.solid*`) is `src/kernel/solid-kernel.js`; the asset store's record reads and writes the panels make are
`src/kernel/sh-assets.js` (`assetRecord`, `rememberAsset`, `forgetAsset`), whose feeder also hands a model file to the
solid measures.

Tests: `cargo test -p cc-gpu --lib mp4`, `-p cc-view --lib page::tour_screen page::trace_plot`, `-p cc-viewport --lib
tr_assets`.

## Lane cast-fix: the cast readers over the session's takes, and Send fixes

- `castDir.*` (`cc-viewport src/cast_direction.rs`, the port of `src/camera-direction.js`, deleted): `castAimPoint`,
  `castBodyPoints`, `createShotSubjectSampler`, `createShotSubjectBodies`, `shotSubjectTrack`, `followSubjectTrack`
  over the takes the page plays (`clipOf`), which no document holds. The page keeps each take (`castDir.take`) and each
  cast (`castDir.open`) by key; a key the module let go of answers `$take <key>` / `$cast <key>` and is kept again.
  Bodies are posed on the rigs the page registered too (cc-pose `skeletonFor`, `rig.rs` `points`). The page's glue is
  `src/kernel/camera-cast.js`. cc-view's `camera/stage_canvas_rigs.rs` keeps the saved-scene readers of the kernel arm.
- `fix.read`, `fix.hold` and the byte door `fix_side_by_side` (`cc-viewport src/fix_read.rs`, over cc-pose
  `bind::session::fix_read`): Send fixes' before and after pose of a fix island (`readAt` of the deleted
  `src/fix-send.js`: Pose mode on the session's document, the island's frame posed in the "original" and "fixed" views,
  `capturePose` and the rig's bones), its anchor, and its before | after picture (the page's document drawn by the
  capture with the character's bones held; the two laid side by side with labels in the bundled typeface). The page's
  glue is `src/kernel/fix-kernel.js`; `src/shell/FixTools.jsx` puts the chips in the composer again.

Tests: `cargo test -p cc-viewport --lib cast_direction fix_read`, `-p cc-pose --lib fix_read`.

## Page motion math (lane page-math)

`route.*`, `timing.*`, `rail.*`, `waypoint.*` and `pageMath.constants` (`cc-viewport src/page_math.rs`): the panels'
route, speed-curve, rail and pin math, over cc-view's ports of the deleted `src/object-path.js`
(`scene/object_path.rs`), `src/speed-envelope.js` (`camera/speed_envelope.rs`, now with `flatTiming`, `envelopeDrag`,
`insertCut`, `removeCut`), `src/camera-follow.js` and `src/camera-follow-bounds.js` (`camera/camera_follow.rs`, now
with `followFramingFromCamera`), and `src/motion/waypoints.js` (`scene/waypoints.rs`). One synchronous JSON call per
function; the page's glue is `src/kernel/page-math.js`, whose exports keep the JS names and answers. A route call
carries the page's world scale (`world`), whose bounds clamp the route's points as the JS's `WORLD` did. A pin's
verdict carries each message's kind and its numbers as text; the glue puts them in the page's words.

The stage carries a character grouped under a scene object (`parent`) in that object's `ObjectCarrier`
(`scene/stage_characters.rs` `carriers_at`, `pose_cast_carried`, `add_cast_carried`; `measure.attach` through
cc-measure `page_rig::attach_frame_in`), as the JS's carrier group did; before, every carrier was the identity.

Tests: `cargo test -p cc-view --lib object_path speed_envelope camera_follow waypoints carrier`,
`-p cc-viewport --lib page_math`.

## Lane shots: the shot words, the route sketch and the Top View

- `crates/cc-viewport/src/shots.rs`: `shot.derive`, `shot.slate`, `shot.prompt` (cc-view camera/shot.rs, the port of
  src/shot.js: deriveShot, slateLine, composePrompt), `sketch.route`, `sketch.walk`, `sketch.simplify`
  (route_sketch.rs, the port of the deleted src/route-sketch.js), and two plain exports of web.rs: `shot_lens` (the
  lens arithmetic of src/shot.js, numbers in and out so NaN and Infinity pass) and `plan_picture` (the Top View of
  App.jsx capturePlanPng, tool_picture/plan_diagram.rs drawn on the CPU; the deleted src/plan-diagram.js drew it on
  the browser's canvas).
- Page glue: `src/shot.js` (the word tables stay data; every function is a kernel call), `src/kernel/page-math.js`
  (`routeFromStroke`, `walkWaypoints`, `simplifySketchStroke`), `src/kernel/plan-picture.js`.
- `crates/cc-viewport/tools/viewport-sheet.mjs` keeps only its `sheet` mode over saved outputs: the `capture` mode and
  `tools/oracle/screen/page.js` (its readers of the three.js viewport) are deleted with the three.js viewport.

## Top View texts (lane plan-text)

`plan_picture` draws the plan without its texts and keeps them for `plan_texts` (JSON `{ font, legend, labels }`,
plan_diagram.rs `Label`: text, pen point, alignment, colour, halo, the cast row a name belongs to, legend row). The page
(`src/kernel/plan-picture.js` `writePlanTexts`) writes them with the browser's font, a character's name through
`characterName` in the page's language, the legend rows last and the others clipped out of the legend box. The kernel
arm (`draw_plan_diagram`, `document_plan`) still writes every text with the bundled typeface. Changed from the JS: the
texts are written after all shapes instead of between them, so a shape drawn later no longer covers a label.
