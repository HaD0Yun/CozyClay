# Auto Pose

What is left in JS of the Auto Pose tool (module `src/poser/`): the network loader (onnxruntime-web, the model
download and its cache) and the Pose Details panel. The handle set, the sends of a drag, the effector encoding and the
handle state are the kernel's (`native/kernel/crates/cc-pose`, `src/poser.rs`; the panel reads the handle table through
the viewport module's `poser.handles`); the hand-over to the rig is `src/m/poser_ui_rig_bridge.rs`. No page code builds
a solve's input yet: the kernel view draws no Auto Pose handles.

## Network

```js
import { createWebNetwork } from "./ort-web.js";

const network = await createWebNetwork();          // lazy onnxruntime-web, hashed + Cache Storage model
```

- `createWebNetwork({ model, wasmPaths, threads, onProgress })` loads the model once.
  Keep the returned network for the session.
  It throws `PoserModelError` with `code` set to `offline`, `http`, `checksum` or `no-crypto`.
  `network.info` holds `source` (`cache` or `network`), `threads`, `downloadMs` and `sessionMs`.
- The model URL, SHA-256 and byte size are set in `config.js` and nowhere else.
  The default URL is `/models/cozy-poser-v1.onnx`, same origin. The file is not in git (it is ignored); copy it to `public/models/` for
  local runs and before a release build. A build copies it into `dist`, so the npm package (`npx cozyclay`) ships it, and
  `tools/verify-package-tarball.mjs` refuses to publish a package without it or with other bytes. A build without the file
  (CI, the hosted site, a fresh clone) sets `POSER_MODEL.bundled` to false (`build-plugin.js`): pressing E then says Auto
  Pose comes with the installed app, with no request and no retry.

## Handle sends (input)

A send is what one handle contributes to this solve: `{ id, position?, rotation?, lookAt?, tol?, rotTol? }`.
The kernel builds them (cc-pose `poser.rs` `drag_sends`).

| id | joint | can send | on at start | held by default |
|---|---|---|---|---|
| `body` | hips | nothing (rigid move, UI only) | always | |
| `hips` | hips | position, rotation | yes | |
| `spineLow`, `spineMid` | spine, spine_mid | rotation | | |
| `chest`, `neck`, `head` | chest, neck, head | position, rotation | | |
| `lookAt` | head | lookAt, rotation | yes | |
| `leftShoulder`, `rightShoulder` | shoulders | rotation | | |
| `leftHand`, `rightHand` | hands | position, rotation | yes | |
| `leftElbow`, `rightElbow` | forearms | position, rotation | | |
| `leftFoot`, `rightFoot` | ankles | position, rotation | yes | yes |
| `leftKnee`, `rightKnee` | shins | position, rotation | | |
| `leftToes`, `rightToes` | balls | position, rotation | | yes |

- Positions and look-at points use the poser world frame: metres, Y up, the character faces +Z, its left is +X.
  The floor is y = 0 plus the character's `floorHeight`; `floor_shift` (cc-pose `poser.rs`) moves the targets down by it before encoding.
- `rotation` is the joint's global rotation relative to its rest orientation, in the skeleton frame.
  Give it as 6D (columns 0 and 1) or as a flat row-major 3x3.
- `tol` is the position tolerance in metres and `rotTol` the turn tolerance. Both default to 0.005. The Auto Pose panel keeps them between 0.001 and 0.5; the core does not clamp.
  A dragged handle uses `min(tolerance, 0.02)`.

## The Auto Pose tool (`ui/`)

Pose mode's E tool on the X Bot and the Y Bot. Its three.js viewport handles, their drag controller and the rig bridge
were deleted with the three.js viewport; the kernel view draws no Auto Pose handles yet. The Pose Details section reads
`ui/poser-store.js`.

| file | role |
|---|---|
| `ui/PoserPanel.jsx`, `ui/poser.css` | Pose Details section: model state, hint, per-handle switches |
| `ui/model-host.js`, `ui/network-worker.js` | lazy, shared model load in a worker |
| `ui/poser-store.js` | model and tool state for the panel |

- A download that sends nothing for 30 s stops as `stalled`; a dropped one is `offline`. Both show Try again. A worker that dies after loading is replaced (the model comes from Cache Storage).

## Files

`network.js`, `ort-web.js`, `model-source.js` and `config.js` (the network), `build-plugin.js` (model-present build flag).
`test/poser/verify-poser-model-source.mjs` tests the model loading; the sends, the encoding and the handle state are
tested beside their Rust (cc-pose `poser.rs`).
