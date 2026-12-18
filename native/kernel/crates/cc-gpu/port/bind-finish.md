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
  occlusion  stage-occlusion.js {strength}: depth prepass (half size past 960 px), occlusion, blur, multiply   scene colour or Frame.out
  composite  editor layers (Layer::ViewOnly) over the finished picture with the beauty set's depth (viewport lists)
```

- `finish::finish_pass` (CPU buffers, the module check) now uploads and calls `finish::finish_textures` (the same quad);
  the FullScreenQuad uv triangle and GL row order are kept; the pipeline is made once per device.
- `cc-view scene/finish_look.rs`: `passes_for(stage, form, toon_on)` answers stage-finish-view.jsx's choice through
  `composite::look_for`, and with the look off the contact occlusion when normalizeLighting's `ao` > 0
  (`occlusion_pass::pass`, as stage-sky.jsx installs it); `passes(stage, show)` (what `build.rs` calls) answers the
  setting's default for a human project (toon), because neither the stage nor `EditorShow` holds the project's form or
  the view setting.
- Two kinds of list: a traced beauty draw (from_trace: params `tone`, `exposure` only) is the finish's beauty already;
  a viewport list (`beauty: false`, `outlines: false`) keeps the stage's tone and own lines, so the graph draws the
  beauty itself (tone and exposure of the look, own lines and editor layers out) and runs the effects slot again on it.

## Measure

```
cd native/kernel; P=<picture corpus>; N=<notes>
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact finish|composite|occlusion --nocapture
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b cargo test -j 2 --release -p cc-gpu --test bind-finish -- --nocapture --test-threads 1
  (CC_BIND_FINISH_OUT=<dir>: the off captures with their occlusion pass written for compare.mjs --only 'off-')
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
| occlusion: off captures where the pass runs, JS vs port | 78 of 96 (JS) | not drawn; with the lane's list pass: 78, same decision 96/96 |
| occlusion: off frames, pass on vs off, mean d to JS (84 of 96 same size) | - | closer 20, further 47, same 17; median +0.11, 2 further than 0.5; mean of means 19.21 -> 19.12 |

## Changes taken from Rust (policy) and stand-ins

1. The beauty is the device's RGBA8 canvas-like colour, not a half-float target: display values quantised to 8 bits
   before the quad (frame.rs has no half-float scene target). Plain frames come out byte-equal to the scene.
2. The prepass depth is sample 0 of the 4-sample depth as R32Float (the JS reads an UnsignedInt depth texture
   resolved by the browser): 3 of 50 traced captures differ beyond 1e-6 on 2-33 % of pixels, every differing pixel on
   one side (ours nearer in two, farther in one) by at most 3.2e-5, no surface missing or added: depth precision, not
   coverage. The finish over them still passes.
3. `cozyGlass` (frame.rs cannot carry userData): a physical material with transmission 0, transparent, not writing
   depth, at `GLASS_PANE_OPACITY` is read as the glass pane stage-finish-surface.js leaves (949 nodes in the corpus,
   every one of them so).
4. `beautyOnly`: a sprite is left out of the prepass (every sprite the page draws is beautyOnly: 568 of 568 in the
   corpus). `cutoutTexture` is not seen (0 in the corpus) and not read.
5. A traced list's own lines are drawn in the prepass: they are the lines the finish's walk did not see (hand lines
   that come on during the draw: 4,571 drawn in the JS prepass, all of them in the beauty too); the lines the walk
   hid are not in a traced list, so a traced frame has no marks (498 of 561 toon captures had marks in the JS).
6. The composite lays the editor layers on premultiplied over the depth of the beauty set drawn again at one sample
   (the device's multisampled scene depth is not bindable; a sprite's quad is not in it), the furniture drawn at one
   sample (the canvas draws it multisampled), and an editor item that wrote no depth is always shown.
7. The occlusion's prepass depth is Depth32Float (the JS's UnsignedInt depth texture), and its multiply lands on the
   resolved 8-bit scene colour (the JS multiplies the 4-sample half-float target before its resolve).

## Not bound

| what | why |
|---|---|
| the occlusion pass on traced lists | from_trace adds no `stage-occlusion.js` pass to an off capture's list, so picture-oracle draws the off frames without it; the lane test adds it from the document's ao |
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

## Lane dev-finish: the finish in the real chain

A measure of the finish's own passes where they run for the video (the kernel's stills, cc-view's list), not on
traced lists:

```
CC_FINISH_DUMP=<dir>   the toon pass writes its inputs and output (beauty, normal, depth, marks, out; GL rows) over
                       <dir>/last-* on every picture (graph/toon.rs `dump`, natively only); a driver moves them per picture
CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> CC_FINISH_DUMPS=<dumps> \
  cargo test -j 2 --release -p cc-gpu --test bind-finish -- real_chain --nocapture
                       per traced toon capture: each input against the JS's read-back of the same call, the output
                       against the JS quad, and the quad again with one input taken from the JS
                       (CC_FINISH_SHEETS=<dir>, CC_FINISH_NORMAL_SHEETS=1: half-size sheets)
```

Measured on the box (Vulkan, against js-box, 45 traced toon captures of the 690 stills, base tree):

| what | count / mean d |
|---|---|
| real-chain picture passes line 4 | 1 of 45 (out mean 37.3) |
| real-chain beauty against the JS beauty | mean 36.5 (the JS's own beauty list through the device: 54.3) |
| the quad on the JS beauty, the rest the real chain's | 25 of 45 pass, mean 1.32 |
| the same with the JS prepass | 32 of 45 |
| the prepass on the JS's own list against the JS prepass | at most 172 pixels off by more than 8 per capture |

So nearly all of a toon frame's difference is the beauty the device draws (surface, environment, figure looks and
camera of other lanes), not the finish's passes. What the finish's inputs still differ by, by cause:

- The room's floor is in the line prepass: the JS leaves `noInk` nodes out (room.jsx's ground); cc-view lists carry
  no `Item::outline` (build.rs sets false) so `stage_pass` says `outlines: false`. Patch for the join (build.rs,
  finish.rs): normals mean d 32.1 -> 14.0 over the 45.
- The other prepass differences are the camera and the figure look of the list (other lanes): the prepass drawing the
  JS's list matches.
- The mark target: the JS read-back of the mark pass is empty in every traced capture (39 of 39 Mac, 37 of 37 box),
  but the untraced stills show the JS's own-line ink (turning the marks off moves 235 toon frames away and loses 2
  passing frames): the read-backs are an artefact of the trace hook, not the Studio. The mark pass stays as it is.
