# The model-facing fact and measure modules on the kernel view (lane "page-facts")

Twelve page modules answer what the Studio agent and the motion tool read about the scene: placement and framing
evidence, relations, shot geometry, the lighting check, box person facts, object tops and parts, contact gaps,
motion verification and the local frame of a parented object. They read three.js in two ways: as arithmetic
(vectors, rotations, the projection of a camera) and as the drawn scene (meshes, the mounted shot camera, rigs,
the rendered frame). With the kernel view on (`COZYCLAY_KERNEL_VIEW=1`) three.js mounts nothing, so every read of
the second kind answers null.

## What this lane changed

| file | change |
|---|---|
| `src/kernel/facts-kernel.js` (new) | 1. the three.js r187 arithmetic the modules call, written again operation for operation (Vector3, Quaternion, Euler, Matrix4, PerspectiveCamera, Raycaster: only the members called). 2. `withSessionCamera(state)`: a state without a shot camera takes the kernel viewport session's shot camera at the playhead, read as App.jsx `readStudioCamera` reads the mounted one |
| `studio-local-frame.js`, `studio-agent-commands.js`, `studio-geometry-facts.js`, `studio-relations.js`, `studio-lighting-check.js`, `stage-light-facts.js`, `box-person-probe.js` | import the arithmetic from `facts-kernel.js` instead of `three` (one line each) |
| `studio-agent-commands.js` (`arrangement`, `framingChecks`, `frameDraft`), `studio-geometry-facts.js` (`shotGeometryFacts`), `studio-relations.js` (`inViewIds`, `studioRelations`), `studio-lighting-check.js` (`lightingChecks`) | first line `state = withSessionCamera(state)` |
| `lowvis/studio/clip-load.js` | `clipBounds` and `clipUsable` of `lowvis/viewer/scene.js` written into it without three.js (its Box3 as min and max vectors) |

Mixed objects are read through the same fields: a three.js camera or matrix handed to a ported module, or a ported
vector handed to a three.js mesh's own `raycast`, gives the same numbers. A drawn mesh is still tested by its own
`raycast` (the mesh's code, from three.js, which the mounted scene loaded): the Raycaster here only hands the ray over
and sorts the hits, as three.js's does.

## Not ported here (what the kernel would have to answer)

| module | reads | on the kernel view now | kernel entry it needs |
|---|---|---|---|
| App.jsx `studioBounds` (the `bounds` port every module reads) | the mounted rig, posed: `Box3.setFromObject(rig, true)` and its bones' world points | a rig character's bounds are null (`TARGET_NOT_READY`, caught): its relations rows, framing, placement and occluders are left out | the session's posed body at a frame: `{ min, max, points, bones }` from cc-view `stage_characters::posed_rig` and `skin` |
| `lowvis/studio/tops.js`, `first-hit.js` | the drawn meshes of each object | `tops: []`, `parts: []` | cc-told `studio::tops` over cc-shape's meshes (ported for the motion answers, not bound to the page session) |
| `lowvis/studio/gaps.js` | the drawn meshes (three-mesh-bvh) | `drawn: false` | cc-told `studio::gaps` |
| `box-person-probe.js` | the drawn meshes (columns, rays along, fronts) | no set: `restHeight` `{ y: 0, on: null }`, no box person facts | the set over the drawn meshes, or cc-measure's set (it reads declared boxes and leaves other parts out: `kernel-probe.js`) |
| `stage-light-facts.js`, `studio-lighting-check.js` | the drawn lights, shadow casters and the rendered shot frame (`renderFrameBuffer`) | `TARGET_NOT_READY` "The shot frame could not be rendered" | the shot frame drawn by cc-gpu with its lights and casters |
| `studio-agent-motion.js` | the mounted rig, IK and physics (`verifyInstalledTake`) | `TARGET_NOT_READY` (no rig) | cc-pose bound in the page (lane page-pose) |

Text a model reads on the kernel view where these answer null: `tops: []` reads as "no flat top", `drawn: false` as
"the stage draws nothing of the object now" and `restHeight` 0 as "rests on the floor"; none of the three is true
while the kernel draws the object. They are the base's answers for an unmounted scene and are listed here, not
changed (rule 7, OPEN).

## Measure

```
COZYCLAY_FIGURE=cube COZYCLAY_LIVE_PORT=<p> [COZYCLAY_KERNEL_VIEW=1] node node_modules/vite/bin/vite.js --port <v> --strictPort --host 127.0.0.1
node page-facts.mjs <tree> <out.json> <projects>... --port <v> --cdp <c>     # what the modules answer per project, 2 frames
node compare.mjs <a.json> <b.json> --examples 3                               # per module: same, bit-equal, kinds of difference
node math-widen.mjs <tree> 20000                                              # facts-kernel.js against three.js, bit for bit
```

The tools are kept with the lane's notes (not in the repository): they read saved projects, which carry no request text.
