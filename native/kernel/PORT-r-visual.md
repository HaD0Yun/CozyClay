# verify_result's contact sheets and views on the kernel (lane r-visual)

The JS original: `src/studio-motion-visual.js` drew every tile of a contact sheet through App.jsx `renderFrameBuffer`,
which read the tile synchronously from the page's hidden three.js picture rig:

| tile | rig path | kernel path |
|---|---|---|
| shot camera (`visual: "contact_sheet"`, no views) | `withExportFrame(frame)`: the export plate at the shot output | `exportFrameRequest(frame, shotOutput)` (the shot that owns the frame, else the session's shot camera) |
| a view of its own (`views`) | `renderView({ eye, quaternion, fovDeg, output, fade })` | capture still with that camera (near 0.1, far `WORLD.cameraFar`), the blocking bodies faded |
| ghosts (`ghosts: true`) | `ghost-set.js renderWithGhosts`: rig clones posed from the take around the frame, added to the rig's scene for the draw | `r_visual.rs add_ghosts`: cc-view's ghost set (`view_ghost_slots`, `draw_slots`) added to the still's list |

| file | what |
|---|---|
| `crates/cc-viewport/src/r_visual.rs` | `visual_list` (capture.rs `still_of` + `still_list` + `add_ghosts`), the page entries `visual_draw` / `visual_last` (read back in GL row order), the record signed `kernel-visual-cc-gpu` |
| `src/kernel/r-visual.js` | `renderVisualTile(request, { ghosts, document })`; keeps the last document open across a sheet's tiles; QA hook `globalThis.__cozyclayKernelVisual` |
| `src/App.jsx` | `renderFrameBuffer`: a call with no `inspect` and no `within` (only the sheet tiles) answers the kernel's tile as a promise |
| `src/studio-motion-visual.js` | awaits every tile in order, then lays the sheet out with the unchanged `buildContactSheet`; refusals stay synchronous |
| `src/studio-app-binding.js` | verify_result waits for a visual that answers a promise, as for its motion checks |

## Await, not draw ahead

The caller now awaits. A tile drawn ahead would be a picture of an earlier document (a stale frame); awaiting draws
the document as it is when the sheet is asked for, as the rig did. verify_result already answered a promise whenever it
had motion checks, so the agent's protocol does not change: the answer comes when the sheet is drawn, with the same
fields. A request the sheet refuses (views without a compiled take, an unknown focus or trail ref, ghosts without a
loaded rig) is still refused at once with the same text.

## Build

`cargo build --release -p cc-viewport --lib --target wasm32-unknown-unknown`, then
`wasm-bindgen --target web --no-typescript --out-dir ../../src/kernel/viewport target/wasm32-unknown-unknown/release/cc_viewport.wasm`
(PORT-page.md). The committed module of this lane was built with the light profile; the join rebuilds it with the
committed one.
