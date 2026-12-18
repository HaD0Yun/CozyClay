# The page's camera, travel and placement modules on the kernel (lane tr-camera)

The JS modules below were read and written again in Rust; the page calls the Rust through `view.camera` of the
viewport module (one synchronous JSON call per function), and the JS files are deleted.

## Where each one went

| JS (deleted) | Rust | Page glue |
| --- | --- | --- |
| `src/fly-speed.js` | `cc-view/src/camera/fly_speed.rs` | `src/kernel/camera-kernel.js` `clampFlySpeed`, `stepFlySpeed` |
| `src/dolly-spring.js` | `camera/dolly_spring.rs` | `substeppedSpringStep`, `pullReach`, `joinedStep` |
| `src/controls.jsx` | `camera/controls.rs` (FlyControls is the kernel view's own) | `forwardFrom`, `aimAt` |
| `src/editor-view-frame.js` | `controls.rs` `aim_at` | `frameEditorView` (the angles from the kernel, written on the caller's camera) |
| `src/plan-navigation.js` | `handles/plan_navigation.rs` | `planZoomLabel`, `applyPlanView`, `planContentBounds`, `openingPlanView`, `pannedPlanView`, `zoomedPlanView` |
| `src/route-owner.js` | `handles/route_owner.rs` | `routeOwnerFor` (the caller's own record) |
| `src/root-path.js` | `scene/root_path.rs` | `sampleRootPath`, `resolveCharacterPlacement`, `placementAt` |
| `src/object-travel.js` | `scene/object_travel_page.rs` (new: the whole file over the page's take, with `lvl`, `hold`, `world` and the take's `fps`) | `travelPose`, `trackShown`, `trackLevel`, `sceneObjectTravelMatrixAt`, `sceneObjectCarryMatrixAt`, `carriedPointAt`, `sceneObjectsAt` |
| `src/cuts.js` | `camera/cuts.rs` (bound before by bind-camera) | the editors of `src/kernel/bind/camera.js`, `createShot`, `initialShots`, `cameraAtFrame` |
| `src/camera-move.js` | `camera/camera_move.rs` | `CAMERA_PRESETS`, `EASES`, `cameraPresetFraming`, `captureFraming`, `classifyMove`, `moveSlate`, `cameraMoveAt`, `interpolateFraming`, `moveSequenceSlate`, `moveSequencePhrase`, `shortestArc`, `easeInOut` |
| `src/closeup-framing.js` | `camera/closeup_framing.rs` (new) | `closeupTargets`, `figureSpot`, `closeupCameras`, `CLOSEUP_PANE` |
| `src/camera-direction.js` `buildShotCameraTracks`, `cameraKeyStops`, `cameraKeyWarnings` | `camera/camera_direction.rs` | same names; `camera-direction.js` keeps the cast readers and re-exports these |

The ops are `camera/tr_camera.rs` (`OPS`), reached from `page/slots/camera_modules.rs` after bind-camera's and
page-camera's ops. `object_path.rs` gained `object_transform_at_fps` (the take's own rate, as the JS reads it).

## How values travel

- A take's object tracks (a Map of typed arrays) go once per Map (`keepTracks`, kept by a key, at most 16 at once);
  an op names the key. A key the kernel let go of is answered with an error the glue meets by keeping it again.
- What the JS answered as the caller's own object (a placement that is the character, a point not carried, a record
  that does not move, the list when nothing moves, the route owner) comes back as null or an index, and the glue
  hands back the caller's object.
- A matrix comes back as `elements` and is written into the caller's Matrix4 (`fromArray`) when one is given.
- `buildShotCameraTracks` takes its callbacks as their answers: `yawDegOf` per shot, `aimAt` per `id|frame` of the
  cast a rail aims at, `bodyAt` per frame of every shot that follows or rails. With `reuse`, those answers are kept,
  so a camera edit reads no posed body again; the kernel builds the samples each time.
- `cameraMoveAt` with `subject` a function of the frame sends the function's answer at each key (`cameraMoveAtKeyed`).
- A closeup refusal comes back as `$<CODE> <message>`; the glue throws an Error with `refusal` set to the code and
  studio-closeup.js throws it as the StudioProtocolError.

## Behaviours that changed (they hang on JSON)

- A `-0` comes back as `0`; a key holding `undefined` is no key.
- `interpolateFraming` takes one of `EASES` (by name); another function is refused.
- `plan-navigation.js` `travelPoints` and `usePlanNavigation`, and `controls.jsx` `FlyControls`, had no caller and
  are not ported again (the kernel view's navigation is `controls.rs`, `nav_lock.rs`).

## Measure

Unit tests beside the Rust (`tr_camera.rs`, `object_travel_page.rs`, `closeup_framing.rs`), with expected values
from the JS run once in Node (object travel of a tracked parent and a route at two rates, the closeup cameras).
The page's tests of these modules run on the glue.
