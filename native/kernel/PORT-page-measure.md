# The page's measures of what the stage draws, on the kernel view (lane "page-measure")

Four page measures a model reads were taken from the three.js picture rig: describe's `tops` and `parts`
(`src/lowvis/studio/tops.js`, `first-hit.js`), `contact_gaps` (`src/lowvis/studio/gaps.js`), the drawn set of the box
person probe (`src/box-person-probe.js` setView) and a rig character's bounds (`src/App.jsx` `studioBounds`, the
`bounds` port every fact module reads). They now read the scene the page's viewport session draws: crate cc-view's
scene graph of the session's document at its playhead (the same graph the viewport and its pickers draw), the sculpt
parts' meshes from crate cc-shape, the rig's skin from crate cc-pose. No three.js object is read.

## What is where

| path | what |
|---|---|
| `crates/cc-measure/src/page.rs` | the methods (`measure.tops`, `measure.gaps`, `measure.set`, `measure.column`, `measure.along`, `measure.front`, `measure.bounds`, `measure.attach`) on the session named `view` (cc-view `page::surface::with_view`) |
| `crates/cc-measure/src/page_scene.rs` | `Drawn`: the graph with the sculpt stand-ins filled (as cc-viewport `fill_shapes` fills the draw); tops and parts through cc-told `studio::tops` over the group as a three.js tree; gaps through cc-told `studio::gaps` `contact_gaps_with` over the group's soups (gaps.js `partsOf`); `SetView`: box-person-probe.js `setView` ported one to one (`Mesh.raycast` with the face normal, `column`, `along`, `front`) |
| `crates/cc-measure/src/page_rig.rs` | App.jsx `studioBounds` of a rig character: cc-view `posed_rig` (the take at the asked frame, else the pose at the playhead; placed at the playhead), cc-pose `build_rig_model_rig` (the skin), `Box3.setFromObject(rig, true)` over the skinned vertices (`SkinnedMesh.applyBoneTransform`, attached bind), the bones' world points and pairs, moved by `delta` |
| `crates/cc-measure/Cargo.toml` | feature `page` (optional cc-view, cc-shape, cc-pose, cc-told, cc-motion); off for every other user of the crate |
| `crates/cc-viewport/src/web.rs`, `Cargo.toml` | the route of `measure.*` to cc-measure (one branch, one dependency line with the feature) |
| `src/kernel/measure-kernel.js` | the page's glue: `measureKernel(method, params)` on the open session (`globalThis.__cozyclayKernelView`, which now carries its `name`); null before a session is open; counts on `globalThis.__cozyclayMeasureKernel` (the sign) |
| `src/lowvis/studio/tops.js`, `gaps.js` | `withTops(describe)`, `contactGaps()`: the same queries over `measureKernel`; no three.js |
| `src/box-person-probe.js` | `kernelSetView(records)` for the page's probe; `setView(scene, records)` stays for the native tools that compute the JS reference over a three.js scene (cc-lang corpus, cc-measure tools, fixtures) |
| `src/App.jsx` | `studioBounds`' rig branch asks `measure.bounds`, a carried prop's frame `measure.attach` (stage-attach-frames.js attachFrameMatrix of the rig posed at the playhead, cc-view `attach_frame_matrix`); the probe and the queries take no scene |

Deleted: `src/lowvis/studio/first-hit.js` (no importer left), the three.js bodies of tops.js (objectTops,
objectParts, meshesOf) and gaps.js (meshesOf, partsOf, inside, signed, under, spreadOver, solidGap; cc-told's
`studio::gaps` is their port), App.jsx's rig clone (SkeletonUtils clone, take frame, IK resolve, Box3).

## Build

```
cargo build -j 2 --release --target wasm32-unknown-unknown -p cc-viewport --lib     # cargo 1.96
wasm-bindgen --target web --no-typescript --out-dir ../../src/kernel/viewport target/wasm32-unknown-unknown/release/cc_viewport.wasm
```

## Measure

The page-facts measure (`PORT-page-facts.md`) with the picture rig refused (`--no-rig`: the page's request for
`src/viewport-three-mount.js` fails, so nothing three.js draws exists): 87 saved projects, two frames each, ten
answers per frame, against the three.js page of the tree this lane started from (the picture rig mounted). Counts
in the Review section below.

## Not ported, and behaviour kept as the JS has it

- The IK correction layer of a rig's bounds (`ikEvaluate` over `target.ikState`): no project of the corpus has IK
  edits; cc-view's posing has no reader of it either.
- A rig character with no take is measured in the pose it holds at the playhead, whatever frame is asked (the JS
  clones the mounted rig as it stands): ported as it is.
- `tops` and `parts` walk the group's children with no test of the group's own visibility (tops.js meshesOf): ported
  as it is.

## Review

Measured against the base tree's page with its three.js picture rig mounted (the JS original), numbers within
1e-5 relative, text exact:

- The page-facts measure with the rig refused on the lane's page: the kinds this lane measures (bounds, placement,
  boxPerson, tops, gaps) the same on all 174 (project, frame) pairs. The kinds that also read the shot camera
  (relations, inView, geometry, framing) are the same on all 174 against the page-facts reference (the camera taken
  from the kernel session, PORT-page-facts.md); against the base with its rig mounted they differ by where that
  camera comes from, not by a measure of this lane. Lighting differs on all 174 (the lighting check's shot frame is
  still drawn by three.js; another lane's).
- With the rig mounted (as the page loads today) the lane's page answers all 1,740 the same as the base (rule 10).
- A widened probe (every visible object: 64 points over its own box, 27 columns at three heights, three closed solids
  on the first six; tops with `topsOf`; a missing object; restHeight of sit, lie and stand over a grid and at four
  headings; rig bounds at four frames and moved, turned and scaled; a carried box on six attach bones and none):
  1,044 of 1,044 answers the same, 134,144 point distances, 56,592 columns, 2,910 solid gaps, 39,696 rests, 1,590
  rig bounds, 1,908 attach frames among them.

The tests that drew their own three.js stage and measured it with the deleted functions now measure it with a
test-only copy of them (`test/lowvis/drawn-measures.mjs`: objectTops, contactGaps) or, for the App binding, a
stand-in of `measureKernel` over the fixture's rigs; the two tests of the deleted functions themselves
(`verify-first-hit.mjs`, `verify-object-tops.mjs`) are deleted. `shareContactMeasurements` (motion/ik.js), whose only
caller was the deleted rig clone, is deleted.
