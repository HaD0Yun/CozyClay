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

Measured 2026-12-09 on the Mac (headless Chrome, Metal), 87 saved projects (33 box, 54 human), two frames each (the
opening frame and the middle of the timeline): 174 pairs, ten answers each (entity bounds, relations, in-view ids,
shot geometry, placement, framing, lighting, box person facts, tops and parts, contact gaps), against the three.js
page of the base (switch off):

| page | same of 1,740 | bit-equal |
|---|---|---|
| this lane, switch off | 1,740 | 1,740 |
| base, switch on | 305 | 305 |
| this lane, switch on | 509 | 459 |

Switch on, by form: box projects 396 of 660 (bounds, relations, in-view, geometry, placement and framing 66 of 66
each; lighting, box person facts, tops and gaps 0 of 66: no drawn scene); human projects 113 of 1,080 (a rig
character's bounds are null, above). The session's shot camera against the mounted one: position bit-equal on 174 of
174 pairs, focal length on 173, lookAt on 99 (the rest within 4.5e-16 relative: the view direction is turned from the
camera's quaternion, the page turns it from its yaw and pitch). `facts-kernel.js` against three.js r187 on generated
inputs (`math-widen.mjs`): 350,000 of 350,000 bit-equal, ray casts on boxes, spheres, cylinders, an instanced and a
skinned mesh included (2,934 rays with a hit).

## Review

Measured again on the same 87 projects with the kernel view on: 509 of 1,740 the same as the base page (459
bit-equal), per answer as above; 87 of 87 projects took the session's shot camera. With it off, 1,740 of 1,740
bit-equal. One change: the Raycaster hands
`origin` and `direction` to its ray by reference, as three.js r187 does (the lane had copied them; no module passes
them, so no answer changes). The arithmetic was also compared at the ends of its ranges (gimbal lock in every Euler
order, singular and zero-scale matrices, lookAt with the target on the eye or straight above or below it, zero
vectors, points on the camera's eye, quaternions with negative w): 72,000 of 72,000 bit-equal. `Euler`'s reading of a
rotation matrix is ported for order XYZ only, the one order these modules read; another order throws.

Before the kernel view becomes the default, three answers must be bound or their readers told "not measured": on the
kernel view `tops: []` reads "no flat top", contact gaps `drawn: false` reads "not drawn now", and a box person's
`restHeight` 0 reads "rests on the floor", while the kernel draws the objects.

## Lane facts: the arithmetic moved into the kernel

`src/kernel/facts-kernel.js` is gone. Every fact the page made with its own vector, turn, camera, ray or pixel
arithmetic is one call of the viewport module, session-free unless it reads the drawn set:

| JS (base) | kernel | page glue left |
|---|---|---|
| sightline.js `entry`, `hiddenBy`; studio-geometry-facts.js `segmentIntersectsAabb`, `sideOfAxis`, `axisSubjects` order, `bodyPoints`, `occlusionOf`, `outlinePoints`, `subjectView`, `shotCamera`, `screenOf`, `axisConsistency`, `shotGeometryFacts` | cc-measure `page_facts.rs`: `measure.segmentAabb`, `.sideOfAxis`, `.axisOrder`, `.bodyPoints`, `.occlusion`, `.outlinePoints`, `.subjectView`, `.shotCamera`, `.shotGeometry` | studio-geometry-facts.js: gathers the shot's subjects (shot-subjects.js), each record as drawn (solid-contact.js `drawnOf`), world boxes and posed points |
| solid-contact.js `contactBody`, `interpenetration`, `topIn` | `measure.contactBox`, `.interpenetration`, `.topIn` (the solids: `page_solid.rs`) | solid-contact.js: `drawnOf`, the solid handle (solid-kernel.js) |
| studio-relations.js `studioRelations`, `inViewIds` | `measure.relations`, `.inView` | the rows and their names |
| studio-local-frame.js `localToWorld`, `worldToLocal`, `localTransformReadback` | `measure.localToWorld`, `.worldToLocal`, `.localReadback` | the parent lookup; the space "parent" refusals |
| studio-agent-commands.js `projectSubject`, `geometry` corners, `basisAxis` | `measure.projectSubject`, `.boxCorners`, `.basisAxis` | placement solver (plain arithmetic, see the lane's handoff) |
| studio-export-framing.js `bodyPoints`, `landing` | `measure.exportOutline`, `.exportLanding` | joints from the rig (rig-kernel.js), spans |
| studio-lighting-check.js `frameLighting`, `pixelBox`, `underFloor`; stage-light-facts.js `stageLightFacts` | cc-viewport `light_facts.rs`: `light_frame` (bytes), `light_scene_facts` (bytes, over r_light.rs's held scene); `measure.lightingBoxes`, `.underFloor` | the look (stage-lighting.js), the frame request (r-light.js) |
| box-person-path.js `restHeight`, `figureFacts`, `boxPersonFacts`, `pinRest`; box-person-probe.js `setView` | `measure.restHeight`, `.personFacts` (person.rs over the drawn set, placementAt for each frame), `.pinRest` | `changedFacts` (a JSON compare); `kernelSetView` |
| facts-kernel.js `sessionShotCamera` | `measure.sessionCamera` | `withSessionCamera` (src/kernel/facts-call.js) |

Checked once against the base JS on saved projects (the lane's notes): 2,326 answers of the geometry, relation, frame,
contact, lighting and pin functions, 13 light-fact stills (8 subjects with a pixel mask), 5 scenes of box person facts
(499 rows) and 270 rest heights: no answer differs. A number that is not finite now reads null in an answer (the
module writes JSON).
