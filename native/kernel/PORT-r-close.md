# verify_result's closeup on the kernel

The closeup (verify_result `visual: "closeup"`, `src/studio-closeup.js`) was one of the four page paths that drew from
the hidden three.js picture rig through App.jsx `renderFrameBuffer` with a `within` view (stage-capture.jsx
`renderView`). It now draws on the kernel's renderer, on the export's WebGPU device, and never calls the rig.

## What moved where

| JS original | Kernel |
| --- | --- |
| `drawnBox(scene, ids)`: the world box of the visible drawn nodes on layer 0 owned by the records | `crates/cc-viewport/src/r_close.rs` `drawn_box` (cc-view's draw of the document at the frame; each item's geometry box turned by its world matrix as `Box3.applyMatrix4`) |
| `ownerOf` and the hiding of every other record's and every figure's drawn node | `tool_picture.rs` `stage` with `only` (the given camera's staging), reached through `close_still` |
| `standIn(height)`: five capsules and a sphere, one grey standard material, scaled to the height, no shadows | `r_close.rs` `add_stand_in` (cc-view's three geometry: `capsule_geometry`, `sphere_geometry`) |
| `shoot(cam)`: one read-back per camera, rows bottom first | `close_draw` (the export device's colour picture, read back in GL's row order) |
| `drawnAsAuthored`: refuse while a re-sculpt is not drawn yet | none: the kernel draws each sculpt from the recipe in the document |

The page's side is `src/kernel/r-close.js` (`renderCloseupFrame`): App.jsx `renderFrameBuffer` hands it a view with
`within`; it holds the page's document for the pass (the request's document while an export is in flight) and calls
`within(stage)` with `stage.box(ids)` and `stage.shoot(cam, { only, standIn })`. The closeup's cameras, its tiling,
labels, JPEG and visualRef are the JS's (`closeup-framing.js`, `tileRgba`, `encode`), unchanged.

## Synchronous to awaited

The rig's pass was synchronous; a GPU read-back is not. The closeup now awaits its panes: `studioCloseup` answers a
promise, `studioVisual` answers it for a closeup, and the binding's verify_result puts it with the motion checks it
already waits for (`pending`), so the answer is sent once the image is kept. A model sees the same answer (visualRefs
in the same order, the same refusals as receipts); a user sees the same progress card.

## Module entry points (cc-viewport, wasm)

- `close_draw(handle, request)`: RGBA bytes, rows bottom first. `request`: `{ frame, width, height, toon, camera: {
  position, quaternion, fov, near, far }, only: [ids], standIn: { height, at, shown } }`.
- `close_box(handle, request)`: `{ min, max }` or null for `{ frame, ids }`.
- `close_last()`: the last pane's record; its `sign` is `kernel-closeup-cc-gpu`.

QA hook: `globalThis.__cozyclayKernelClose` (`counts.draws`, `counts.boxes`, `counts.redrawn`, `last`).
