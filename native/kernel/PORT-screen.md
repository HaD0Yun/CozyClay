# Porting the Studio screen to Rust: cc-view (group screen)

The Studio viewport under the React panels moves into `crates/cc-view`: the document at a frame as the draw list
the viewport, the final picture and the video all draw (`cc_gpu::frame::DrawList`), the editor and shot cameras and
their navigation, picking and selection, the gizmos and editor handles and the edits their drags make, the plan
board, and every project kind (human projects too) running on the kernel in the page. The React panels (chat,
storyboard, timeline, settings, text input) and the layout do not change. Everything sits behind ONE page switch;
the three.js viewport stays the default until the owner decides.

This is a PARITY PORT (PORT-FULL.md): the JS of this tree (`251d40bb`) is the specification. For the same input each
part gives the same output; nothing is improved, simplified or redesigned; a behaviour that looks wrong is ported as
it is and listed under "Ported as it is". The JS stays in the tree.

## What is ported, what is not

Call graph: `tools/oracle/screen/callgraph.mjs <repo root>` walks the imports from the viewport's entry modules
(the Canvas children of App.jsx, the kernel bridge, the stores' mirrors) and stops at panels and other groups' files.
It reaches 435 modules, 55,557 lines owned by no other group (measured 2026-12-08). Most of that is not the screen:

| reached by the walk | lines | ported here? | why |
|---|---|---|---|
| the four lanes' modules (table below) | 15,746 | yes | the viewport, its cameras, handles, the draw at a frame, the kernel bridge |
| App.jsx functions the lanes name (framing, export camera, keys, selection) | part of 5,216 | yes, by function | App.jsx holds them inline; the panels' part of App.jsx stays |
| `domains/objects.js`, `domains/cast.js`, by function (edits.rs) | about 600 of 1,715 | yes, by function | a gizmo drag or a key edits the document through them |
| pose and IK editing: `posestudio.jsx` 1,364, `poser/` 2,880, `pose-overlays.jsx`, `finger-handles.jsx`, `pose-gizmo.js`, `pose-key-ghosts.jsx`, `fix-original-ghost.jsx`, range pins, and the motion3 solver they call (`motion3/` 19,266) | about 24,000 | **no** | the human pose editor (workflow mode 2) and its solver, the poser network (Auto Pose runs a model in the page) and motion3 are not in the kernel and no cc-motion module ports them; under the switch, pose mode shows the three.js viewport. **Owner decision needed** ("all of it" includes this) |
| imported meshes and rigs: `scene-mesh.js`, `imported-mesh.jsx`, `imported-character.jsx`, `scene-fbx.js`, `character-import.js` | about 900 | since, yes | glTF and OBJ are read by cc-shape `model_import`, FBX by cc-shape `fbx.rs` (interface need 6 met); the kernel view draws them; `imported-mesh.jsx`, `imported-character.jsx` and `scene-fbx.js` are deleted, `scene-mesh.js` and `character-import.js` call the module |
| telemetry and hints: `analytics*`, `*-friction.js`, `nav-signal.js`, `command-bus-telemetry.js` | about 2,400 | no | page reporting; the session reports gestures, the page JS keeps sending them |
| annotate pen and notes (`annotate-*`, `context-chip-tools.jsx`, `viewport-sketch.js`), WebGL loss recovery (`gl-context-recovery.jsx`) | about 600 | no | a DOM overlay canvas over the viewport and a WebGL-only concern |
| labels and locales (`stage-labels-ko.js`, `locale-zh/`) | about 1,500 | no | panel text |
| WASD walking during a right-drag fly (`controls.jsx` useFrame) | in controls.jsx | ported, not in the oracle | moves by the frame's clock (`delta`); a unit test with a fixed `dt` checks it |
| other groups: shape (`src/sculpt*` but sculpt-pick, sculpt-part-gizmo, sculpt-part-outline, sculpt-stage), picture (materials, lights, look, export), told, cc-motion | - | theirs | PORT-FULL.md |

## The oracle

Files: `native/kernel/tools/oracle/screen/` (Node 24, no dependency; Chrome). The page is this tree's Studio served
by its own dev server, in an owned headless Chrome. Ports on the Mac: vite 5675, CDP 5676 to 5678 (5679 is the dev
server's live-hub port, which nothing serves).

| command | what |
|---|---|
| `COZYCLAY_FIGURE=cube COZYCLAY_LIVE_PORT=5679 node node_modules/vite/bin/vite.js --port 5675 --strictPort --host 127.0.0.1` (repo root) | the page (the measure's figure, cube) |
| `node extract.mjs <earlier corpus root> <corpus>` | the projects: 32 from the render corpus (page arm and kernel arm), the last document of each of the 55 view sessions; identical documents once |
| `node oracle.mjs record <projects> <cases> [--cdp 5676] [--shard i/n]` | per project a seeded list of 16 gestures from one vocabulary (orbit = Alt+left drag, pan = middle drag, look = right drag, dolly = wheel, pick = click on an object, pick empty = click on the floor, handle = drag a gizmo handle, keys W E R Home F Escape End Delete Ctrl+Z Ctrl+Shift+Z Ctrl+D, frame = put the playhead on a frame), each made concrete against the page as it stands (where the page's own picker finds objects, where `__gizmoHandles` puts handles, only pixels where the canvas is on top) |
| `node oracle.mjs replay <projects> <cases> <out> [--cdp 5676] [--shard i/n]` | sends each case's concrete events to a fresh page; writes `<out>/<id>.json`: `setup`, `start` state, `draws` at the first, middle and last frame, and per step the `state` after it, the editor camera after each move inside a drag (`moves`) and, for a frame step, the `draw` |
| `node compare.mjs <out a> <out b> [--part camera\|selection\|doc\|draw\|materials\|all] [--report f]` | case by case by the rule below; exit 0 when all are the same |
| `node callgraph.mjs <repo root>`, `node stubs.mjs <repo root>` | the call graph; the stub files of `lanes.mjs` (an existing file is left alone) |

A state (page.js `STATE`) is: the editor, active, shot and plan cameras (position, quaternion, world and projection
matrices, lens, view offset), which camera the pane shows, the frame, the selection (hierarchy ids shown selected),
the gizmo and character-gizmo handles on screen (key and window pixel), the path point, the undo depths, the canvas
cursor and the active scene of the document (written out only when it changed). A draw (page.js `DRAW`) is every
visible three.js drawable with its kind, name, layers mask, owner marks (the first ancestor's `sceneObjectId`,
`characterPick`, `shotCameraPick`, `keyLightPick`, `pathIndex`, `gizmoHandleProxy`, ...), world matrix, geometry
summary (type, vertex and index counts, local box, position sum), materials; the lights; background and fog; the
cameras and the export camera at that frame (`sampleStateAt`).

"The same": numbers within `|a - b| <= 1e-5 * max(1, |a|, |b|)`, NaN only with NaN, infinities exactly; strings,
booleans and null exactly; objects the same set of keys (key order free), arrays the same length item by item
(PORT-FULL.md pass lines 1, 2, 6). Left out, because the JS does not repeat them on two runs of one case (measured,
below): the hidden shot camera's `aspect` and `projection` while the editor view is shown (the render loop sets them
for whichever pane it drew last), and `pointerLocked` (the JS page's own).

### Corpus and proof (measured 2026-12-08, Mac, Chrome headless with Metal)

Corpus (`<corpus>`, kept outside the repository): 87 projects (54 human, 33 box; 32 from the render
corpus, 55 from the view sessions), 1,058 objects (950 sculpts, 88 cubes, 7 planes, 6 empties, 3 texts, 2 effects,
1 cylinder, 1 light), 159 cast rows (81 x-bot, 78 proxy figure), 189 shots. Cases: 87 x 16 gestures = 1,392 steps:
pick 246, handle drag 201, orbit 192, dolly 183, frame 107, pan 89, look 87, pick empty 86, keys 201 (Ctrl+Z and
Ctrl+Shift+Z 40, F 27, Escape 22, E 20, R 20, Home 17, Ctrl+D 17, Delete 14, End 13, W 11). JS output (`js-a`, 68 MB):
1,479 states, 3,414 in-drag camera reads, 368 draws, 203 steps that changed the document. Record 10 min, one replay
7.5 min, 3 shards side by side.

Proof, the JS against itself: two replays of the 87 cases (`js-a`, `js-b`, fresh browser per
case): `cases 87: same 87, different 0, missing 0` on every part (all, camera, selection, doc, draw, materials). Before
the in-drag read waited two drawn frames after each move, 16 of 87 cases differed in in-drag camera quaternions (the
read raced the frame that turns the camera); that is why `moves` are read after two frames. The Rust reader reads
every JS state back to the same values (`oracle_states_read_back`: 1,479 of 1,479). The stubs give `part camera (mode
Step): 0 of 87 cases the same, 0 of 1392 steps the same` (every step reaches a `todo!`). Not measured yet: the same JS
on the box (the floor across machines), for screen-page.

Coverage limits of the corpus: 0 objects with a route (`path`), 0 imported meshes, 1 light object, 2 rail shots of
189 shots, 81 x-bot and 78 proxy-figure cast rows; 950 of 1,058 objects are sculpts (drawn from the shape group's
meshes). A module the corpus does not reach (routes, follow and rail cameras, light objects) is checked by its lane on
cases it adds through the same vocabulary on projects it builds with the page's own actions, named in its handoff.

## Crate layout and who writes what

| path | what | written by |
|---|---|---|
| `src/types.rs` | Setup, CamState, Input, Handle, History, ViewState, StepOut, ViewCams | map, read only |
| `src/oracle.rs` | the oracle's files into the types, states back to the oracle's JSON, the rule (`diff`), the parts (`state_part`, `draw_part`) | map, read only |
| `tests/oracle.rs` | `screen_oracle` (a part over the corpus) and `oracle_states_read_back` (the reader against the JS states: 1,479 of 1,479 the same) | map, read only |
| `src/camera/**` | lane screen-camera | screen-camera |
| `src/scene/**` | lane screen-scene | screen-scene |
| `src/handles/**` | lane screen-handles | screen-handles |
| `src/page/**` (incl. `session.rs`, `replay.rs`: the map's first versions) | lane screen-page | screen-page |

Each lane folder has `mod.rs` (the lane's entry points, typed; keep their signatures) and one file per JS module
(`tools/oracle/screen/modules-<lane>.txt`): a header naming the JS file and its line count, and a stub per export
over JS values (`cc_doc::json::Value`) that the lane retypes as it ports (a function only its own lane calls). Rules:
- Write only your folder. A shared type that is missing goes into your folder and into your handoff; the join adds it.
- Math through `cc_doc::math` (the workspace's libm); no new dependency.
- three.js classes the port needs (Vector3, Quaternion, Matrix4, Euler, Spherical, Plane, Ray, Raycaster, the
  geometry generators) are ported by the lane that first needs them, inside its folder, in three.js's order of
  operations; another lane that needs one copies nothing and calls it (`crate::<lane>::three_*`), named in both
  handoffs. Expected: screen-camera `camera/three_math.rs` (vectors, quaternions, matrices, Euler, Spherical, the
  perspective and orthographic projections); screen-scene `scene/three_geometry.rs` (the geometry classes of the
  draw); screen-handles `handles/raycast.rs` (Raycaster).

## The pass line

1. Each lane, step by step (each step starts from the JS state before it, so lanes do not wait for each other):
   `cd native/kernel && CC_VIEW_CASES=<corpus>/cases CC_VIEW_ORACLE=<corpus>/js-a CC_VIEW_PART=<part> cargo test -j 2
   -p cc-view --test oracle -- --nocapture` prints `part P (mode Step): C of N cases the same, S of T steps the same`
   and passes when every case is the same. A press the JS picker answered is answered the same in step mode until the
   scene lane draws (`recorded_pick`); a step that reaches another lane's `todo!` counts as different with that cause.
2. The whole (screen-page, all lanes in): `CC_VIEW_PART=all CC_VIEW_MODE=whole`: every case the same, or each case that
   differs shown with its cause and its first differing step. The JS floor beside it: the same cases replayed by the JS
   on the Mac and on the box (`compare.mjs`), and the two JS runs on one machine (above).
3. Pictures (screen-page, after the picture group lands): the viewport frame the switch draws against the three.js
   page's frame of the same state, by PORT-FULL.md pass line 4 (99 % of pixels within 8/255, mean at most 2/255, pick
   map 99.5 %), the floor beside it, and side by side sheets for the owner (rule 0).
4. In the page with the switch on (screen-page): `oracle.mjs replay` of the same cases against the page with the switch
   gives the same states as the three.js page (part all), for box and human projects.

## Lanes

| node | title | JS (lines at 251d40bb) | write scope | measure | the same | depends on |
|---|---|---|---|---|---|---|
| screen-camera | Cameras: editor navigation, the shot camera at a frame, panes and the camera frame overlay, plan and turntable cameras | controls.jsx 384, fly-speed.js 17, editor-view-frame.js 15, viewport-visible-rect.js 37, dualview.jsx 499, stage-canvas-rigs.jsx 375, camera-move.js 324, camera-follow.js 576, camera-follow-bounds.js 87, camera-block.js 170, camera-rail-schedule.js 182, camera-rail-head.js 115, camera-hold-body.js 147, camera-direction.js 211, camera-travel.js 203, camera-optics.js 40, dolly-spring.js 55, rail-aim-feel.js 46, shot.js 297, shot-frame.js 26, shot-lens.js 17, cuts.js 235, camera-readout.js 30, use-rail-recording.jsx 210, sculpt-stage.jsx 258 = 4,556; App.jsx frameWorldTarget, wholeSceneFrame, frameAll (1483-1518), frameSelection (domains/objects.js:594), sampleStudioStateAt (4054) | `native/kernel/crates/cc-view/src/camera/**` | part `camera` (states' cameras, in-drag moves, draws' cameras and export camera) | rule above | none (framing calls `scene::object_size`: answered once screen-scene ports it first) |
| screen-scene | The document at a frame as a draw list: objects, cast figures, lights, floor, routes | props.jsx 465, scene-objects.js 1,281 (not its gizmo patches), stage-characters.jsx 144, lowvis/studio/skin.jsx 38, proxy-figure.jsx 45, proxy-figure-parts.js 44, proxy-figure-shape.js 28, character-playback.js 71, character-rig.js 92, rig-model.js 160, sample-at.js 158, root-path.js 100, stage-attach-frames.js 169, object-travel.js 292, object-path.js 468, held-object-pose.js 175, scene-lights.jsx 156, scene-light-place.js 121, room.jsx 191, grid-floor.jsx 96, part-colours.js 115, object-colors.js 98, object-glow.js 139, coplanar-depth.js 247, world-scale.js 71, stable-items.js 83, sculpt-part-outline.jsx 72 = 5,119 | `native/kernel/crates/cc-view/src/scene/**` | part `draw` (items: kind, name, layers, owner, world, geometry summary; lights; background; fog); part `materials` once the picture group's materials land | rule above | none (sculpt meshes from cc-shape: until shape lands, a sculpt's items are checked by owner, kind, world and the JS geometry summary it records) |
| screen-handles | Picking, selection, gizmos and drags, editor handles, the plan board, keys and the edits they make | object-gizmo.jsx 964, object-gizmo-parts.js 115, gizmo-claim.js 51, stage-gizmo.js 70, floor-raycast.js 21, line2-raycast-guard.js 22, sculpt-pick.js 53, sculpt-part-gizmo.jsx 159, held-object-edit.jsx 113, crane-turn-rings.jsx 185, stage-editor-gizmos.jsx 1,227, planview.jsx 985, plan-navigation.js 275, plan-cast-ring.jsx 55, rail-dot-drag.js 23, viewport-measurement.jsx 62, viewport-tools.js 25, route-owner.js 52 = 4,457; scene-objects.js patches; App.jsx selectHierarchy (1370), onKeyDown (1555-1650), the two ObjectGizmo instances' onChange, onSelect and onGroundClick callbacks (4605, 4829); domains/objects.js and domains/cast.js edit paths (about 600) | `native/kernel/crates/cc-view/src/handles/**` | parts `selection` and `doc` | rule above | none (picks answered from the record until screen-scene draws; framing keys call screen-camera's `frame_to`) |
| screen-page | The Studio session in Rust, the page switch, every project kind on the kernel in the page, the picture bound in | kernel/scene-kernel.js 377, kernel/page-adapter.js 63, kernel/kernel-doc.js 129, kernel/box-kernel.js 50, kernel/kernel-link.js 148, document-mirrors.js 54, view-ghosts.js 97, view-ghosts.jsx 51, draft-ghost.js 52, draft-ghost.jsx 129, physics-overlay.js 152, physics-overlay.jsx 54, ghost-set.js 258 = 1,614; the session (listener order), replay, the WASM surface, the page JS | `native/kernel/crates/cc-view/src/page/**`, new files `src/kernel/view-*.js` and `src/kernel/human-*.js`, `native/kernel/tools/oracle/screen/page-switch/**`, notes patches for shared files | part `all`, mode `whole`; the page with the switch on against the three.js page (pass line 4); pictures (pass line 3) | rule above; pictures by PORT-FULL.md line 4 | screen-camera, screen-scene, screen-handles (its ghosts and the kernel bridge first, without them) |

## Shared types and entry points

`src/types.rs` (read only). Entry points (keep these signatures; generated stubs elsewhere may be retyped):
- screen-camera gives: `EditorEye` (`from_cam`), `CameraCtx`, `Claim`, `pointer` (FlyControls' listeners for one
  input), `tick` (useFrame), `frame_to` (framing moves at their end), `shot_camera_at`, `export_camera_at`,
  `pane_camera`, `frame_overlay`.
- screen-scene gives: `ItemInfo`, `SceneDraw`, `EditorShow`, `draw_at`, `summary`, `object_size`.
- screen-handles gives: `Handles` (`from_state`), `HandleCtx`, `pointer` (window capture listeners), `key` (App.jsx
  onKeyDown), `on_screen` (`__gizmoHandles`), `pick` (`__objectPick`).
- screen-page gives: `session::Studio` (`seeded`, `input`, `settle`, `state`, `draw`), `replay::{run_case, Mode,
  Report}`, and the surface the page calls.

## Interface needs (frame.rs, for the last lanes)

1. Layers: three.js masks, not three values. The page draws on layer 0 (both), PLAN_LAYER 2 (the plan view only),
   SHOT_LAYER 3, POSER_LAYER 4, GIZMO_LAYER 5 (editor only), SCULPT_LAYER 6 (`src/dualview.jsx:22-30`,
   `src/sculpt-mode.js:8`); measured masks in the corpus' draws: 1, 4 and 32. Need: `Item.layers: u32` and a camera
   mask per draw (`DrawList.layers` or `Camera.layers`).
2. Fat lines: 212 of the first draws' items are `LineMaterial` (three-stdlib `Line2`, `LineSegments2`: width in
   pixels, world or screen units); `Material::Line` says every line is 1 px. Need a width that is drawn.
3. Instanced meshes: `InstancedBufferGeometry` items (271 in the first draws); `Item` has one transform. Need
   per-instance transforms (and colours) or the producer expands them.
4. Material type names beside the kinds: the oracle compares three.js material types (`MeshStandardMaterial`,
   `MeshBasicMaterial`, `LineBasicMaterial`, `LineMaterial`, `MeshPhysicalMaterial`); `ItemInfo.material_types` carries
   them outside frame.rs until then.
5. Pick: an item's owner marks are several (`sceneObjectId` with `emptyPick`, `pathIndex`, `craneRing`...); `Item.pick`
   and `pick_sub` carry one id and a number. cc-view keeps the marks in `ItemInfo.owner` and numbers its own pick ids.
6. Imported meshes and rigs (GLB, FBX): met since without a reader crate: cc-shape reads glTF binary and OBJ
   (`model_import`) and FBX (`fbx.rs`, with `miniz_oxide` for its compressed arrays, named in PORT-FULL.md).

## Ported as it is

(Lanes add rows: JS behaviour that looks wrong, kept, with file:line.)

## Rules touched (RULES.md)

- 0: the switch's pictures are judged by the owner on side by side sheets; numbers are not the judgement.
- 1, 2: a parity port adds no code for one object or scene; per-case JS met on the way (for example a clamp made for
  one kind) is ported as it is and named here by the lane, with the rule.
- 3: nothing is removed this round; the JS stays behind the switch until the owner decides.
- 7: the oracle's numbers are measured; what the corpus does not reach is named above as not measured.
- 10: the three.js viewport stays the default; with the switch off nothing changes.

## screen-page: the session, the surface and the switch (lane notes)

- Session (`src/page/session.rs`): the DOM order (window capture press first, then the canvas, then the App's keys),
  the orbit pivot from the selection the page rendered last, the shot camera the page holds (MoveRig and FollowCamRig
  at the playhead, the cast placed by root-path.js `placementAt`), the canvas cursor as the last listener's write.
- Replay (`src/page/replay.rs`): in the whole modes the start draws scrub the session itself (first, middle, last
  frame, back to 0) as oracle.mjs `draws` does; `WholePicks` is a lane reading (the JS picker's answers for pick
  steps), not the pass line. `src/page/check.rs` sorts a run's differences by gesture and path.
- Surface (`src/page/surface.rs`): `view.open`, `view.input`, `view.doc`, `view.state`, `view.draw`, `view.close` over
  the oracle's JSON shapes. cc-wasm routes them (patch in the lane's notes); the module then links the GPU layer's
  generated imports, which the page stubs (`src/kernel/view-wasm.js` `stubImports`; kernel-wasm.js needs the same).
- The switch `COZYCLAY_KERNEL_VIEW=1` (vite define, App.jsx effects: patches in the lane's notes): human projects on
  the scene kernel bridge (`src/kernel/human-kernel.js`), the viewport's Rust session beside the three.js viewport
  taking the page's DOM events (`src/kernel/view-shadow.js`, `view-events.js`; hook `window.__cozyclayKernelView`).
  The canvas is still drawn by three.js: the picture group's renderer is not in this tree.
- Tools: `tools/oracle/screen/page-switch/wasm-replay.mjs` (the cases through the WASM build in Node) and
  `replay-switch.mjs` (the cases on the switched page, the three.js viewport and the kernel session read after every
  step). Not ported, stays JS: scene-kernel.js, page-adapter.js, kernel-link.js, box-kernel.js, document-mirrors.js
  (page glue over the stores, storage and hub).

## Rail schedule, rail head and screen box on the kernel (lane camera-rest)
`src/camera-rail-schedule.js`, `src/camera-rail-head.js`, `src/camera-hold-body.js` and `src/monotone-cubic.js` are
deleted with their tests (verify-camera-rail-schedule, verify-camera-rail-head, verify-camera-hold-body-jitter). Their
callers (sample-at.js, use-rail-recording.jsx, ai-reference-scene.js, camera-block.js, shot-authoring.js,
domains/shots.js, commands/shot.js, commands/shot-travel.js, shell/BottomDock.jsx, panels/CameraRailControls.jsx,
motion/timeline.jsx) import `src/kernel/page-camera.js`, which calls the viewport module's `railSchedule.*`,
`railHead.*` and `holdBody.screenBox` (cc-viewport `page_camera.rs`). Added to cc-view for them: `default_rail_range`,
`clamp_rail_range`, `rail_follow_for_new_geometry` and the JSON forms (camera_rail_schedule.rs); `head_from_look`,
`rail_hand_turn`, `rail_shown_pitch_deg`, `toggle_rail_head_follow`, `rail_turn_at_value`, `crane_mark_turn_value`
(camera_rail_head.rs); `screen_box_of` (camera_hold_body.rs). Not ported, no caller: `moveRailRange`,
`resizeRailRange`, `railViewAt`. `resolve_rail_schedule` now reads a legacy payload only where the JS's
`!railFollow` does (a falsy value); a truthy non-object reads as off, as in the JS.
