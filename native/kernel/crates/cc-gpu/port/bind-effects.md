# Lane bind-effects: effects, particles and glow in the device

JS original: `src/effects/effect-meshes.js` (the two instanced meshes, their shaders, the puff atlas, `ownDepth`),
`src/effects/EffectsLayer.jsx` (the scene the meshes are updated from), `src/object-glow.js` (the halo), the
depth pass's own-distance rule of `src/render-passes.js`. Files: `src/graph/{effects,effect_programs}.rs`,
`src/{effect_meshes,glow,effects}.rs`, `tests/bind-effects.rs`.

## What is bound

```
document objects at frame f
  -> effect_meshes::document_effects (effects::evaluate_effects, instances, data textures)    the video's list
  -> one item per effect mesh: `quads(count)` (zero-sized, never culled), Program "effects/particles" or
     "effects/ribbons", uniforms count, globalOpacity, passDepth/Near/Far/Curve, map (puff atlas), instances
pass graph:
  scene      device: an effect program is named in `skipped` (colour), drawn by slot 4 in a depth pass (own distance)
  effects    graph/effects.rs: slot 4's WGSL, own pipeline, premultiplied blend (One, OneMinusSrcAlpha), into the
             scene's MSAA colour (resolved) over its loaded depth, back faces then front faces, in three's list order
A dump (from_trace) is bound the same way by effect_meshes::bind_trace (the dump's own instance attributes).
```

- The device draws one item once (no instances, `device.rs` is bind-surface's). So the per-instance attributes ride
  in a data texture (each texel one f32's four bytes, 20 floats an instance, 16 instances a row) and the vertex stage
  reads instance and corner from `vertex_index`. `Extras::instances` is not used: the device's depth pass can reach
  only a draw's textures, and one form serves both passes.
- The zero-sized corners make every override pass (normal, ink prepass, a depth pass without own distance) draw
  nothing, as the JS's zero instance matrices do.
- Two unindexed far points centre the mesh's bounding sphere on the origin (three's sphere of an InstancedMesh with
  zero matrices) and keep it in view (`frustumCulled = false`; order.rs culls every item).
- The puff atlas is drawn with three's mipmaps (`generateMipmaps`, a 2 x 2 mean per level) in the effects pass. In
  the depth pass the device's texture has no mipmaps (level 0, linear).
- Row orientation of the atlas (round 4 assumed GPU row 0 = the JS buffer's row 0): verified. With the atlas flipped,
  the pixels the pass changes moved away from the JS (3df0ddf6 off-f119 2.79 -> 6.48, 4b91729d off-f239 26.75 ->
  35.62 mean d).
- `CC_GPU_PASSES_OFF=effects` turns off the pass and the device's own-distance draw (`effect_programs::effects_off`).
- Glow halos: a dump's halo is a `SpriteMaterial` with its map, which the device's sprite program draws. Slot 3
  claims nothing. The video's list (cc-viewport `list.rs`, bind-stage) gives the halo no map. Need:
  `cc_gpu::glow::halo_texture()` on a `SpriteMaterial` of `src/object-glow.js#makeHalo`. `Extras::sprite_centers`:
  no picture sprite has a centre other than (0.5, 0.5). Only `draft-ghost.jsx` (viewport, bind-panels) has one.

## Measure (Mac: Metal; box: Vulkan)

```
cd native/kernel; P=<picture corpus>
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact <effects|effect_meshes|glow> --nocapture
CC_EFFECTS_GEN=<effects-gen{,-b}.jsonl> cargo test -j 2 --release -p cc-gpu --test picture-finish -- effects_generated --nocapture
CC_PICTURE_CORPUS=$P CC_PICTURE_JS=$P/js-mac-b CC_EFFECTS_OUT=<dir> CC_EFFECTS_DOCS=<ids> [CC_GPU_PASSES_OFF=effects] \
  cargo test -j 2 --release -p cc-gpu --test bind-effects -- frames --nocapture
node tools/oracle/picture/compare.mjs $P/js-mac-b <dir>
```

| measure | base | this lane |
|---|---|---|
| module effects / effect_meshes / glow | 217 / 148 / 634 same | 217 / 148 / 634 same |
| generated effects-gen / -b | 715/718, 727/728 | 715/718, 727/728 |
| drawable frames of the 31 effect documents, pass line 4 against js-mac-b (Mac) | 39 of 57 | 48 of 57 |
| the same against js-box (box, Vulkan) | 39 of 57 | 48 of 57 |
| depth frames of the effect documents (24) | 9 differ | 0 differ |
| frames the pass changes: changed pixels closer to the JS / farther (Mac; box) | - | 22 / 0; 22 / 0 |
| toon captures drawn without their finish passes (bind-finish's), changed pixels closer / farther | - | 70 / 4 (the 4: base colour differences, see the diff file) |
| document-made effects against the dump-bound ones (107 frames) | - | 107 of 107 byte-equal |
| ribbon profile (no recorded document has a trail) | - | within 0.43 of 255 |
| picture-oracle as it stands (does not call bind_trace) | - | 57 of 57 byte-equal to base |

The 9 drawable frames that still differ are `off` beauties of 3 documents (shadows, environment, glass: other lanes),
2 of them of another size than the JS frame (from_trace's target, not this lane). The 93 toon captures are refused
by the toon slot (bind-finish) as before.

## Ported as it is

- `EFFECT_PRESETS` and `LOOKS` (effects.rs, rules 1 and 2), `EMISSIVE_COVER` (rule 2), unchanged.
- The ribbon's lit rule (lit unless additive) and the particle's lit flag, as the JS shaders.

## Changes from the JS (policy: no worse by a stated measure)

- The effect meshes are drawn after the whole scene, not sorted among the scene's transparent items. Measure: in all
  150 captures of the effect documents, no transparent item stands after an effect mesh in three's list
  (`after_effects` in tests/bind-effects.rs). A scene with one (a transparent item of renderOrder above 5, or of 5
  and nearer) would blend in another order.
- In a depth pass a double-sided effect material is given as a back-side and a front-side copy, because the
  device's two-pass path for a transparent double-sided material looks up pipelines it never made (device.rs, a
  panic: "no entry found for key"; bind-surface's file). Same draw order as three's two passes.

## Needs (for other lanes and the join)

- bind-surface (device.rs): `draw_scene_mode` runs a transparent double-sided draw with the culled `PipeKey`s but
  creates only the uncull'd key. Any transparent double-sided material panics there today.
- bind-video (picture.rs): `effect_meshes::document_effects(objects, take, frame, opacity, None)` added to the
  frame's list with `effect_meshes::add_to`; for a depth pass `Some(passes::depth_ramp(...))`.
- bind-stage (list.rs): the halo's map, as above.
- join: `examples/picture-oracle.rs` calls `effect_meshes::bind_trace` (patch in the lane's notes); the round-4
  `effect_meshes::WGSL` and its entry in tests/picture-finish.rs `wgsl_compiles` go together.

## Not removed (deletion list)

| JS | still imported by |
|---|---|
| `effects/EffectsLayer.jsx` | `props.jsx` (mount) |
| `effects/effect-meshes.js` | `EffectsLayer.jsx` |
| `effects/emitter.js` | `effects/simulate.js` (kept) |
| `effects/attach-history.js` | `props.jsx`, `App.jsx` (mount), `emitter.js`, test `qa-attach-effect-browser.mjs` |
| `object-glow.js` | `props.jsx`, `scene-light-place.js` (mount), `light-blockers.js` (kept), test `verify-light-blocked.mjs` |
| `effects/simulate.js`, `effects/state.js` | kept (studio-app-binding.js, motion tests) |

No switch belongs to this part: the effects are drawn when the list has them.

## Review

- `GpuRenderer::skipped`: the device names an effect material without instance data by that reason; the effects
  pass takes off exactly the names left to it (`effect_programs::EFFECTS_PASS`), also when every effect mesh is
  empty. Frames unchanged (57 of 57 byte-equal); no capture of the 31 effect documents reports a skipped name.
- Measured with bind-finish's toon slot laid over (box, against js-box): 48 of 150 pass (39 with the pass off);
  92 frames nearer the JS, 4 farther by at most 0.003 mean d.
- Glow halos (43 documents, 216 captures; `CC_EFFECTS_NO_HALO` in tests/bind-effects.rs): the pixels the halos
  change are nearer the JS in 71, farther in 16 (the additive halo over a background that already differs), the
  same in 122.
