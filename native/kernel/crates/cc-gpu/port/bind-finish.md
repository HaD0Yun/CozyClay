# Lane bind-finish: the toon finish, outline and composite on the GPU

The JS original is the specification: `src/stage-finish.js` (createFinish `render`: beauty, normal prepass, mark pass,
the finish quad), `src/stage-finish-view.jsx` (FinishSetting's choice, createViewFinish's composite),
`src/stage-occlusion.js`. Files: `src/graph/{prepass,marks,toon,occlusion_pass,composite_pass}.rs`, `src/finish.rs`,
`cc-view/src/scene/finish_look.rs`, `tests/bind-finish.rs`.

## What is bound

```
list.look.passes = [stage-finish.js {look, tone, exposure, beauty, outlines}]     finish::stage_pass / pass_look
  scene      (device)  the beauty; for a viewport list (beauty false) prepass draws it again in the finish's tone
  prepass    normal prepass (MeshNormalMaterial, 4 samples, resolved) + depth (sample 0, R32Float)   Frame.normal / prepass_depth
  marks      own lines in white over the solid set's depth (viewport lists)                         Frame.marks
  toon       finish::finish_textures: the quad on GPU textures, no read-back                         Frame.out (RGBA8, sRGB bytes)
  occlusion  not bound (see below)
  composite  editor layers (Layer::ViewOnly) over the finished picture with the prepass depth (viewport lists)
```

- `finish::finish_pass` (CPU buffers, the module check) now uploads and calls `finish::finish_textures` (the same quad);
  the FullScreenQuad uv triangle and GL row order are kept; the pipeline is made once per device.
- `cc-view scene/finish_look.rs`: `passes_for(form, toon_on)` answers stage-finish-view.jsx's choice through
  `composite::look_for`; `passes(stage, show)` (what `build.rs` calls) answers the setting's default for a human project
  (toon), because neither the stage nor `EditorShow` holds the project's form or the view setting.
- Two kinds of list: a traced beauty draw (from_trace: params `tone`, `exposure` only) is the finish's beauty already;
  a viewport list (`beauty: false`, `outlines: false`) keeps the stage's tone and own lines, so the graph draws the
  beauty itself (tone and exposure of the look, own lines and editor layers out) and runs the effects slot again on it.

## Measure

```
cd native/kernel; P=<picture corpus>; N=<notes>
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact finish|composite|occlusion --nocapture
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b cargo test -j 2 --release -p cc-gpu --test bind-finish -- --nocapture --test-threads 1
cargo run -j 2 --release -p cc-gpu --example picture-oracle -- $P/js-mac-b $N/on toon-     (and plain-; the filter is a substring)
CC_GPU_PASSES_OFF=prepass,marks,toon,occlusion,composite  (the same, into $N/off)
node tools/oracle/picture/compare.mjs $P/js-mac-b $N/on --only 'toon-|plain-' --out $N/on.json
cargo run -j 2 --release -p cc-viewport --example viewport-picture -- <copy of the 24 sheet frames>
```

| check | base | this lane |
|---|---|---|
| finish module (recorded read-backs) | 50/50, 49 byte for byte | 50/50, 49 byte for byte |
| composite module / occlusion module | 924 / 678 | 924 / 678 |
| prepass normals vs the JS prepass read-back, 50 traced captures (line 4) | not drawn | 50/50 |
| prepass depth vs the JS depth read-back (99 % of pixels within 1e-6) | not drawn | 47/50 (0.977, 0.973, 0.670) |
| finish quad on the JS beauty with the port's prepass (line 4) | - | 50/50 (5 byte for byte) |
| toon and plain frames drawn through the graph | 0 of 594 (refused) | 588 of 594 (6: an upstream panic, also with the passes off) |
| frames passing line 4 (floor js-box 912/924) | 0 | 0 (the beauty: mean d 47.7 toon, 4.06 plain with the passes off) |
| per frame, on vs off (toon 555) | - | closer 442, further 113, median -1.04, 10 further than 2 |
| per frame, on vs off (plain 33) | - | equal (mean of means 4.063 both) |
| viewport, 24 sheet frames, default look | 0/24, median mean 52.1, edge F1 0.820 | 0/24, median mean 49.3, edge F1 0.833 |
| 87 screen cases (camera, selection, doc) | 87/87 each | 87/87 each |

## Changes taken from Rust (policy) and stand-ins

1. The beauty is the device's RGBA8 canvas-like colour, not a half-float target: display values quantised to 8 bits
   before the quad (frame.rs has no half-float scene target). Plain frames come out byte-equal to the scene.
2. The prepass depth is sample 0 of the 4-sample depth as R32Float (the JS reads an UnsignedInt depth texture
   resolved by the browser): 3 of 50 traced captures differ beyond 1e-6 on 2-33 % of pixels; the finish over them still
   passes.
3. `cozyGlass` (frame.rs cannot carry userData): a physical material with transmission 0, transparent, not writing
   depth, at `GLASS_PANE_OPACITY` is read as the glass pane stage-finish-surface.js leaves (949 nodes in the corpus,
   every one of them so).
4. `beautyOnly`: a sprite is left out of the prepass (every sprite the page draws is beautyOnly: 568 of 568 in the
   corpus). `cutoutTexture` is not seen (0 in the corpus) and not read.
5. A traced list's own lines are drawn in the prepass: they are the lines the finish's walk did not see (hand lines
   that come on during the draw: 4,571 drawn in the JS prepass, all of them in the beauty too); the lines the walk
   hid are not in a traced list, so a traced frame has no marks (498 of 561 toon captures had marks in the JS).
6. The composite lays the editor layers on premultiplied with the prepass depth (not the beauty's), and an editor item
   that wrote no depth is always shown.

## Not bound

| what | why |
|---|---|
| occlusion (stage-occlusion.js) over the off look | no list carries the stage's ao (from_trace and cc-view add no pass), and no measure reaches it (the viewport's default is toon; the off captures' lists have no pass): not drawn, `occlusion_pass::PROGRAM` names the pass a list would carry |
| marks of a traced list | from_trace keeps only shown nodes (item 5) |
| the form and the view setting in `build.rs` | bind-stage's file: it should call `finish_look::passes_for(doc.form, setting)` |
| `Item::outline` in cc-view lists | build.rs sets false for every item; the lane's pass says `outlines: false` until it is `!noInk` |
| the surface look (toon bands) in the beauty | bind-surface's (the beauty is drawn without it here) |

## Ported as it is (rule numbers)

- `FINISH_LOOKS` (rule 0: the owner's look, data). `GAIN` of stage-occlusion.js (rules 1, 2), untouched.
- stage-finish.js hides a mesh from the prepass when every material is see-through, occlusion when any is (as before).

## Deletion

`stage-finish.js`, `stage-finish-view.jsx`, `stage-occlusion.js` stay: `stage-capture.jsx` (bind-export),
`App.jsx`, `dualview.jsx`, `stage-sky.jsx` (mount) import them; the join deletes them with the mount.
