# Lane picture-finish: the finish, contact occlusion, the composite, the effects

The JS original is the specification (PORT-PICTURE.md): `src/stage-finish.js`, `src/stage-occlusion.js`,
`src/stage-finish-view.jsx`, `src/effects/*`. Files: `src/{finish,occlusion,composite,effects,effect_meshes}.rs`,
`tests/picture-finish.rs`.

## Measure

```
cd native/kernel
CC_PICTURE_CORPUS=$C CC_PICTURE_JS=$C/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact <finish|composite|effects|effect_meshes|occlusion> --nocapture
CC_PICTURE_CORPUS=$C CC_PICTURE_JS=$C/js-mac-b cargo test -j 2 --release -p cc-gpu --test picture-finish -- --nocapture --test-threads 1
CC_EFFECTS_GEN=<effects-gen.jsonl> cargo test -j 2 --release -p cc-gpu --test picture-finish -- effects_generated --nocapture
```

`effects-gen.jsonl` holds generated scenes run through the JS original's `evaluateEffects` and `effectStateIn` (every
preset, stored and raw records with odd field values, range ends, routed and parented emitters, take tracks with
pos, quat, vis, lvl, hold and world, hidden sets, `only`, many emitters for the caps, fractional and negative
frames); the generator is kept outside the repository with the corpus.

The second lists every differing case with the time of each check; `CC_FINISH_SHEETS=<dir>` writes each finish frame
beside its reference (reference left, port right, rows top down).

| module | what is compared | cases | same |
|---|---|---|---|
| finish | traced toon / plain captures: recorded beauty (half float), prepass normals, prepass depth, marks through `finish_pass` on this machine's GPU, against the finish quad's read-back by the picture pass line; and the quad's uniforms as the port sets them (1e-5) | 50 | 50 |
| composite | `scene.finishLook` of every dump against `look_for(document form, setting)` as data, exactly | 924 | 924 |
| effects | module cases effects-simulate (stats, every particle and segment, 1e-5) and effects-state (records, lookup, hidden) | 217 | 217 |
| effect_meshes | every dump's two effect nodes: instance count, iPos, iParams, iColor, iStreak, rA0, rB0, rA1, rB1, rAlpha, rColor up to the count (1e-5), globalOpacity, the puff atlas texels exactly | 148 | 148 |
| effects, generated | stats, every recorded particle (each `stride`-th of a frame's), every segment and `effectStateIn` of generated scenes (1e-5); a case whose JS threw is no case | 718 + 728 | 715 + 727 |
| occlusion | off captures: whether the pass runs after the beauty draw, its four target sizes and every uniform it sets (1e-5); toon and plain captures: the pass never runs | 678 | 678 |

Finish frames (Mac, Apple M4 Pro, Metal; the reference ran on the same machine through ANGLE Metal): 49 of 50 byte
for byte, one with pixels 1 of 255 apart. The full screen passes (finish, composite, occlusion) take `vUv` as the JS
does, interpolated from FullScreenQuad's triangle and uv, not from the fragment's position: the two differ in the
last bits, which moved the line kernel's half-pixel taps and flipped the nearer-side owner `step` on single pixels.

The generated effects differ in 4 of 1,446 cases, one kind: a looping route at speed 0 at its last frame, where the
travel's `u` lands on 1 in the JS and on 0.9999999999999999 in the port (cc-doc's route curve length differs from
the JS's in the last bit, 14.300507098867897 vs 14.3005070988679), so the emitter stands at the route's start in one
and at its end in the other.

Not cases: two off captures whose dump is a viewport prepass drawn before the capture (the effect meshes are hidden
in it and their buffers not recorded), and twelve off captures whose first call is such a pass (occlusion): they hold
no record of their own frame's effects or pass.

## The checks' stand-ins

- effect_meshes reads the Studio's take from the document (`object_tracks_of`: each cast row's
  `motionTake.spec.raw.objects`, as `objectTracksOf` merges them); the kernel's body group decodes takes for the
  real path (`cc_body`), whose `ObjectTrack` has no lvl, hold or world arrays yet.
- occlusion reads the stage's `ao` from the recorded `normalizeLighting` of the same `stage.lighting` (picture-light
  ports normalizeLighting).

## Not ported

| what | why |
|---|---|
| `attach-history.js` (an attached emitter's bone at another frame) | it runs the motion3 skeleton's forward kinematics over a character's take; no recorded document has an attached emitter (0 of 46 effect records), so it could not be measured (rule 7). An attached emitter takes its world matrix from the caller (`EffectScene::live`), as EffectsLayer's `liveWorld` gives it |
| `EffectsLayer.jsx` React parts: the editor's marker, the props registry, the redraw cache | viewport furniture and page state (view group); `effect_meshes::page_scene` is the scene it builds |
| `createFinish().render`'s draws (beauty, normal prepass, depth-only and mark passes), target cache | they are scene draws of the renderer (picture-core); the rules they follow are here: `hidden_in_prepass`, `own_line`, `MARK_LAYER`, `uniforms`, `FINISH_LOOKS` |
| `installOcclusion`'s draws and the pictures of the off look | the prepass is a scene draw (picture-core); the decision, sizes and uniforms are `occlusion::after_render`, the three passes are `occlusion::WGSL` (compiles; no read-back of an off capture exists to measure it) |
| `createViewFinish` and `FinishSetting`'s storage | the viewport pass (view group) and page state; the composite shader is `composite::WGSL` (compiles, not measured) |
| the effect programs drawn | `effect_meshes::WGSL` compiles against a stand-in prelude; three's light, tone, fog and depth-ramp chunks are the renderer's (interface needs below) |

## Ported as it is (JS behaviour that looks wrong)

1. `emitterOf`: an effect record with a preset is read as stored, with no clamp; only a record without a preset goes
   through `normalizeEffect`.
2. `evaluateEffects`: the stats are a Map by id; two emitters with the same id both draw, and the second's stats
   replace the first's.
3. The finish leaves a mesh out of the line prepass when every one of its materials is see-through (`every`); the
   occlusion prepass leaves it out when any is (`some`).
4. EffectsLayer builds a new take object on every render, so its redraw cache never hits; not ported (no cache).
5. The module cases call `evaluateEffects` with a take that has no frameCount: a routed emitter then stands at its
   frame-0 place at every frame (the page passes the timeline's frameCount).
6. `Math.min` and `Math.max` give NaN when either side is NaN (`js_min`, `js_max`): an emitter whose pose is NaN (a
   take track without a frame count) splits its births by NaN and emits nothing, and its bounds read NaN.
7. A take track without a frame count reads every array at index NaN: its vis hides the record, its lvl reads 1, its
   hold and world read no hold, its pos and quat give a NaN place.
8. A record whose effect has a preset is read raw (1.): when such a record lacks `wind`, `area` or `color` the JS
   throws inside `evaluateEffects` (82 + 72 of the generated scenes); the port cannot throw and reads NaN there. A
   stored record is normalized, so the page never holds one.

## Code made for one case (named by rule)

- `FINISH_LOOKS`: the owner's toon look and line width (rule 0 decided it; data).
- `EFFECT_PRESETS` and simulate.js `LOOKS`: numbers per effect kind (rules 1, 2).
- `stage-occlusion.js` `GAIN`, "tuned by eye on the clay figure" (rules 1, 2).
- `EMISSIVE_COVER` 0.85, chosen for a flame on the daylight grey and the night sky (rule 2).

## Interface needs

| need | where |
|---|---|
| instanced meshes: per-instance attributes and a count | effect meshes are carried as `Material::Program` uniforms (`count`, `iPos` .. `rColor` as `Param::Floats`) |
| the renderer's shader prelude for the effect programs: `cc_ambient_irradiance`, `cc_hemisphere_irradiance`, `cc_dir_*`, `cc_point_*`, `cc_spot_*`, `cc_distance_attenuation`, `cc_spot_attenuation`, `cc_tone_and_encode`, `cc_fog_factor`, `cc_fog_color`, `cc_depth_ramp` | `effect_meshes::WGSL` |
| the finish's targets: the beauty in half float (display-referred), the prepass's normals and depth texture, the marks multisampled and read filtered | `finish::finish_pass` takes them as arrays |
| a draw hook after the beauty draw (onAfterRender) for the occlusion pass | `occlusion::after_render` |
