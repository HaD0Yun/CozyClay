# Porting the picture and the video to Rust: cc-gpu

Group picture of `PORT-FULL.md`: everything that turns a document at a frame into the picture the Studio shows and
exports. The JS original is the specification (three.js 0.187 in the page, plus the page's own modules below): for
the same draw the port gives the same picture by the pass line at the end. Nothing is improved, simplified or
redesigned; a behaviour that looks wrong is ported as it is and listed by the lane under "Ported as it is".

## What calls what (the JS original)

```
 document at a frame (view group: props.jsx, stage-characters.jsx, room.jsx mount these)
   |
   +-- stage set ......... room.jsx (floor, StageLights) . grid-floor.jsx . stage-sky.jsx -> stage-hdr*.js
   |                         \-> stage-lighting.js (presets, recipes, stageLook, hazeRange)
   +-- light objects ..... scene-lights.jsx -> object-look.js (light, glow, flicker, caps) . light-blockers.js
   |                         \-> stage-shadow-fit.js (key shadow follows the set) . soft-shadows.js (chunk patch)
   +-- object looks ...... primitive-look.js -> material-look.js -> material-presets.js, material-textures.js
   |                       object-glow.js
   +-- figures ........... stage-characters.jsx -> rig-model.js (skeleton) . part-colours.js
   |                       lowvis/studio/skin.jsx -> skin-pose.js -> lowvis/looks/* (17-joint looks)
   |                       proxy-figure.jsx -> proxy-figure-parts.js
   +-- text .............. text/text-object.jsx -> text-record.js, TextGeometry (bundled typeface)
   +-- effects ........... effects/EffectsLayer.jsx -> effect-meshes.js -> simulate.js -> emitter.js, state.js,
   |                       effect-record.js, attach-history.js
   v
 three.js scene  --(capture: stage-capture.jsx CaptureRig, one per export / live capture)-->
   finish look on? (stage-finish-view.jsx: plain for a box project, toon by the view setting, else none)
     yes: stage-finish.js render: surface patch (stage-finish-surface.js) -> beauty draw (half float, tone mapped
          in the material) -> normal prepass + depth -> mark pass (own lines) -> finish quad (lines, ink,
          saturation) -> RGBA8 sRGB
     no:  plain draw into a canvas-like target (stage-occlusion.js contact shading when ao is on)
   three.js draw: WebGLRenderer (render lists, shadow maps, PMREM environment, transmission, tone mapping, fog)
   data passes: render-passes.js (depth, normal; depth-plate.js for exports)
   video: offscreen-export.js (frames in order, rows flipped, WebCodecs + mp4-muxer.js)
```

## Not ported, and why

| what | why |
|---|---|
| `src/mp4-muxer.js`, the WebCodecs encoder of `offscreen-export.js` | PORT-FULL.md: frames go raw (RGBA) to ffmpeg, an external program; the frame range, row order and frame order are ported (`capture.rs`) |
| the viewport's editor furniture (gizmos, selection cage, ghosts, plan view, pose handles, `dualview.jsx`'s own passes) | view group (`PORT-VIEW.md`); this group draws what they hand over as overlays and items |
| primitive geometries and the mounting of objects (`props.jsx`), sculpt meshes | view group and shape group build the meshes; this group gives their materials (`material_look.rs`) and draws them |
| imported pictures (cutout cards) and imported meshes (`scene-asset-cache.js`, `scene-mesh-cache.js` for assets, `imported-mesh.jsx`) | ported since by other lanes (cc-view and cc-viewport `sh_assets.rs`, cc-shape `model_import` and `fbx.rs`; the three files are deleted); no recorded document holds an asset (census: 0 of 1,287), so no corpus measured them (rule 7) |
| flat lettering of text objects as the browser draws it | the page draws it with the browser's text engine and the system's fonts (`text-object.jsx` FLAT_FAMILY); no permitted crate reproduces that. The lane draws flat lettering from the bundled typeface's outlines and every frame with flat lettering is reported as differing with this cause, for the owner to judge (rule 0) |
| the HDR library's storage and import UI (`stage-hdr-library.js` catalogue, IndexedDB) | page state, not drawing; the map making (decode, fit, built-ins, analysis) is ported (`hdr.rs`) |
| the rig characters' own skinned meshes | every launch draws rig characters in a look of `src/lowvis/looks` (figure.js), which hides the rig's meshes (skin.jsx); only the rig's skeleton is ported (`rig.rs`). Ghosts that still draw the rig mesh are viewport only (view group) |

## The oracle (`tools/oracle/picture/`)

| file | what |
|---|---|
| `extract.mjs` | the corpus: every saved project file under the given folders (never a path with "requests", "req-" or a rows folder), prose masked (any string under a prose key or with white space longer than 12 characters becomes a same-length hash; the agent's asks, reference pictures and workflow dropped), deduplicated, counted by feature (object kind, material, finish, light kind and shadow, glow, effect preset, lighting preset, fog, shadow softness, environment light, exposure, sky, floor, aspect, form, cast model, posture, tint, takes, shots), and 200 chosen: every feature up to three times (rarest first), then a seeded fill. Writes `docs/`, `census.json`, `plan.json` (figure look of the launch, finish, frames first / middle / last, which are traced, passes, off) |
| `run-js.mjs` + `page-hook.js` | the JS original's frames: the Studio of a tree in headless Chrome (one launch per figure look), `project.open`, settle, then each planned frame through `cclay live capture --frames` (posed and parked as the video export draws it). `page-hook.js` wraps the page's renderers and records every render call of the capture, the scene as three was about to draw it (nodes, world matrices, geometry, materials, textures, lights, camera, fog, background, environment, renderer settings, the finish look, shadow matrices after the draw), and for traced documents each pass target read back (beauty half float, prepass normals, prepass depth, marks, the output) |
| `module-cases.mjs` | per-module traces without a page: each exported function of the modules that load in node, called with inputs from the corpus (and fixed sweeps), and what it answered |
| `compare.mjs` | "the same" for frames (below); `--scenes` also compares the recorded draws (uuids and three's counters renamed, numbers by 1e-5) |
| `sheet.mjs` | the owner's sheets: the 24 sheet frames of `plan.json`, JS alone (`sheets/ref`) or JS left and port right |
| `png.mjs` | PNG read and write, no package |

Run (Mac, ports 5671-5673; box, ports 6400-6402):

```
node tools/oracle/picture/extract.mjs --from <recorded runs> --out <corpus> --count 200 --sheet 24
# the JS frames and module cases were recorded from the JS original before it was deleted, by run-js.mjs,
# page-hook.js and module-cases.mjs (deleted with it; readable at commit 6926e9952f099847046a7478b5f5ad2ea05e84b1)
node tools/oracle/picture/compare.mjs <corpus>/js-mac-a <corpus>/js-mac-b --scenes --out <notes>/js-a-vs-b.json
```

The corpus, the JS runs and the notes are outside the repository; each lane's brief names the folders (`<corpus>`,
`<notes>`, `<sheets>` below).
Corpus (measured 2026-12-08): 1,381 saved project files read, 1 unreadable, 49 without a scene, 1,287 distinct after
masking; 136 features, all in the 200 chosen. Figure looks: cube 176 documents, block, box, capsule, stick, man,
woman, slab, slab-core 3 each. Finish: toon 189, plain 11 (box projects); off (stock draw) for 33. Traced (pass
read-backs of the middle frame): 50 documents; depth and normal passes: 40. Two documents are refused by the runner
(`plan.json` `refused`): partial saves with no app, kind or stage fields, for which the page keeps the cast and
timeline it held before, so their picture is not theirs. The reference run `js-mac-b` (Mac, Apple M4 Pro through
ANGLE Metal, three.js r187): 198 documents, 924 captures (690 frames at 1920 x 1080, 234 passes), 441,300 recorded
nodes of which 200,058 drawn; `tests/records.rs` reads every one with 0 problems. Module cases: 16 modules, 12,448
calls (`module-cases/`).

Proof of the oracle on itself (`js-mac-a` against `js-mac-b`, two runs on the Mac): 924 of 924 frames pass, 902 of
them byte for byte, the rest within mean 0.007. Recorded draws: 474 of 924 the same after renaming; the others
differ only in what follows the page's history and not the frame: the finish quad's input texture read at the call
(per-pixel half-float noise, 288), the glyph buffers of the page's text labels (built asynchronously, order varies),
a few helper geometries and poses of the data passes (drawn after a scrub of the playhead), and the first off-look
frame after switching looks (the occlusion pass warms up with more calls; its picture still passes). Module cases:
two runs byte for byte the same.

### "The same" for pictures

Per frame, the port's PNG against the JS one of the same capture, same width and height (1920 x 1080 for frames,
the pass size for passes). `d` = per pixel the largest of the four channel differences (0..255).
**pass: at least 99 % of pixels with d <= 8 and the mean of d at most 2** (PORT-FULL.md line 4). Reported beside it:
the largest d, and at a fixed size (480 wide, box filtered) the mean of d and the edge agreement (F1 of the two Sobel
edge maps of luma, threshold 64 of 255, an edge met within one pixel). Numbers in module checks:
`|a - b| <= 1e-5 * max(1, |a|, |b|)` (`src/measure.rs`). The pass line is not the judgement: each lane writes side by
side sheets and the owner judges the looks (rule 0); nothing is tuned to pass on one scene.

### The floor: the same JS page on two machines

`js-mac-b` (Mac) against `js-box` (box: RTX 3070 through ANGLE OpenGL ES, Linux), same tree, same documents:
**912 of 924 captures pass** the pass line; mean of d per frame: median 0.24, 90th percentile 0.52, largest 3.23;
smallest share within 8: 0.947; edge agreement at 480 wide: median 0.9999, smallest 0.968. The 12 that differ
(`013f07d7b0707482` toon x3, `950c304389517443` toon x3, `b0b9ff2d4220ce28` toon x3, `bef0850d3cc57de8` off x2,
`fede41c7a88ec6c0` toon x1) are thin geometry under a pixel wide (fence wire, mesh lines: which samples a sliver
covers differs by GPU) and the stock draw's soft shadows (per-pixel noise of the shadow lookup). A port is held to the
pass line on the machine it runs on, and a frame of these 12 that differs is reported with this floor beside it.

## Crate layout (`crates/cc-gpu`)

| path | what | written by |
|---|---|---|
| `src/frame.rs`, `src/lib.rs` (device, `block_on`, `read_rgba`) | the interface and the device | frame node; read only |
| `src/trace.rs` | the JS run's records typed: `Capture` (calls, `Dump`, `PassDump`s, geometries, materials), `Node`, `MaterialRec`, `TextureRec`, `GeometryRec`, `Blob` (`values()` widens any typed array), `ReadBack`, `half_to_f64`, `active_scene` | map; read only |
| `src/cases.rs` | `Inputs` (from `CC_PICTURE_CORPUS`, `CC_PICTURE_JS`), `ModuleCase` (module-cases lines), base64 | map; read only |
| `src/measure.rs` | `same_num`, `first_num_diff`, `picture` (the pass line on RGBA8), `flip_rows`, `CaseResult` | map; read only |
| `src/fragment.rs` | `Fragment`: what a producer (look, light object, stage set, effect, glow, text) adds to a draw list; `world_positions` | map; read only |
| `src/png.rs` | PNG writing for the oracle's frames | map; read only |
| `tests/traces.rs` | one test per module: runs `<module>::check` and prints `<module>: N of M cases the same` | map; read only |
| `examples/picture-oracle.rs` | every capture of a JS run drawn by the port into `<out>/<doc>/<name>.png` | map; read only |
| `src/<module>.rs` | one JS module (or one three.js part): typed stubs, and `check(&Inputs)` that the lane writes | the module's lane |

Rules for a lane: write only the files of its scope; keep the signature of a function another lane or group calls
(below), retype freely what only the lane calls; no new outside crate (PORT-FULL.md); `frame.rs` is not changed: a
need goes to the lane's notes file and the map's "Interface needs" below; Cargo with `-j 2` on the Mac.

## Lanes

Measure commands (every lane; `C=<corpus>`, `N=<notes>` of the lane):

```
cd native/kernel
CC_PICTURE_CORPUS=$C CC_PICTURE_JS=$C/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact <module> --nocapture
cargo run -j 2 --release -p cc-gpu --example picture-oracle -- $C/js-mac-b $N/frames [<doc or name filter>]
node tools/oracle/picture/compare.mjs $C/js-mac-b $N/frames --only '<the same filter>' --out $N/compare.json
node tools/oracle/picture/sheet.mjs --corpus $C --js $C/js-mac-b --port $N/frames --label rust --out <sheets>/<node>
```

The module checks a lane writes (`check` in each module file), by what they read:
- picture-core: `from_trace` (every capture converts; one item per drawn node), `passes` (module cases render-passes),
  `capture` (module cases offscreen-export); frames: every `pass-*` PNG (depth and normal: no lighting) and the frames
  of the plain look (`plain-*`, the box projects: stock light, no lines) once picture-surface and picture-light land,
  the others through the join.
- picture-surface: `material_look` (module cases material-look, material-presets, material-textures; and the
  materials of each object's meshes in the dumps), `surface_look` (the defines and uniforms of every dumped material
  under its finish look), `pmrem` (the environment texture of the dumps), `glow` (glow nodes); frames: the beauty
  read-back of traced captures (`calls[0].read`, half float, before the finish) and the frames.
- picture-light: `lights` (module cases stage-lighting, object-look, light-blockers; every dumped light: kind,
  colour, intensity, position, target, distance, decay, angle, penumbra, shadow settings), `shadow_fit` (every
  shadow camera and matrix, `after.shadows`), `stage_set` (floor, grid and sky nodes, background, fog), `hdr`
  (module cases stage-hdr, stage-hdr-builtins, stage-hdr-image); frames as picture-surface.
- picture-finish: `finish` (each traced toon or plain capture: the recorded beauty, prepass normals, prepass depth
  and marks into `finish_pass`, against the recorded output read-back, by the picture pass line), `composite` (the
  finish look of every dump), `effects` (module cases effects-simulate, effects-state), `effect_meshes` (the
  instanced attributes of the effect nodes in the dumps).
- picture-figure: `looks` (module cases looks: every look built at rest), `skin_pose` (the look meshes of every
  character in the dumps, from the same dump's rig bones: world vertices within 1e-5 of the scene's size), `rig`
  (bone rest and bind matrices), `part_colours`, `characters` (module cases proxy-figure-parts; box people nodes),
  `text` (text nodes: solid letters by vertices; flat lettering: the card, its texture size, see "Not ported").

| node | title | scope (write only these) | JS (lines) | depends on |
|---|---|---|---|---|
| picture-core | The draw loop and the unlit picture: dump to draw list, render and read back, three's order, tone and encoding, background, depth and normal passes, capture and video, overlays, pick | `crates/cc-gpu/src/{from_trace,device,order,unlit,output,background,passes,capture,overlay,pick}.rs`, `crates/cc-gpu/tests/picture-core.rs`, `crates/cc-gpu/port/picture-core.md` | render-passes.js 204, depth-plate.js 205, offscreen-export.js 245, stage-capture.jsx 272 = 926; three: WebGLRenderer.js draw path (of 3,803), WebGLRenderLists.js 257, WebGLBackground.js 303, WebGLState.js, ShaderLib basic, normal, line, points, sprite, depth; tonemapping_pars 200, colorspace_pars 15, fog chunks; examples LineMaterial.js 742 | none |
| picture-surface | Lit surfaces: the physical lighting model, image-based light and PMREM, transmission, the toon surface layer, object looks and glow | `crates/cc-gpu/src/{lit,env_light,pmrem,transmission,surface_look,material_look,glow}.rs`, `crates/cc-gpu/tests/picture-surface.rs`, `crates/cc-gpu/port/picture-surface.md` | stage-finish-surface.js 165, material-look.js 192, material-presets.js 82, material-textures.js 157, primitive-look.js 38, object-glow.js 139 = 773; three: lights_physical_pars_fragment 757, bsdfs 33, lights_pars_begin 236, lights_fragment_begin 281, envmap_physical_pars_fragment 117, cube_uv_reflection_fragment, transmission_pars_fragment 235, meshphysical, PMREMGenerator.js 770 | picture-core (the frame measure needs its draw loop and shader interface; the module checks do not) |
| picture-light | Lights, shadows and the stage set: stage and object lights, shadow maps and lookups, the key shadow fit, floor, grid, sky and haze, environment pictures | `crates/cc-gpu/src/{lights,shadow,shadow_fit,stage_set,hdr}.rs`, `crates/cc-gpu/tests/picture-light.rs`, `crates/cc-gpu/port/picture-light.md` | stage-lighting.js 157, room.jsx 191, scene-lights.jsx 156, object-look.js 240, light-blockers.js 94, soft-shadows.js 37, stage-shadow-fit.js 137, stage-sky.jsx 157, grid-floor.jsx 96, stage-hdr.js 130, stage-hdr-image.js 116, stage-hdr-builtins.js 107, stage-hdr-map.js 94, stage-hdr-library.js 70 = 1,782; three: WebGLShadowMap.js 613, shadowmap_pars_fragment 474, shadowmap_pars_vertex 80, WebGLLights.js 654 | picture-core (the frame measure; the module checks do not) |
| picture-finish | The finish over the frame (toon and plain lines, ink, grade), contact occlusion, the composite, and the effects | `crates/cc-gpu/src/{finish,occlusion,composite,effects,effect_meshes}.rs`, `crates/cc-gpu/tests/picture-finish.rs`, `crates/cc-gpu/port/picture-finish.md` | stage-finish.js 268, stage-occlusion.js 210, stage-finish-view.jsx 87, effects/simulate.js 260, effect-meshes.js 251, EffectsLayer.jsx 123, effect-record.js 103, attach-history.js 66, emitter.js 60, state.js 59 = 1,487 | none (the finish pass is checked on the recorded pass read-backs) |
| picture-figure | Figures and text: the 17-joint looks over a rig's bones, the rig skeleton, part colours, cast placement and box people, text objects | `crates/cc-gpu/src/{looks,look_parts,look_solids,look_block,look_box,look_cube,look_capsule,look_mannequin,look_loft,look_slab,look_stick,skin_pose,rig,part_colours,characters,text}.rs`, `crates/cc-gpu/tests/picture-figure.rs`, `crates/cc-gpu/port/picture-figure.md` | lowvis/looks/* 1,383 (block 243, loft 201, mannequin-shapes 168, cube 149, parts 129, mannequin 109, slab 74, stick 57, drawn-solids 54, block-shapes 50, capsule 47, solids 41, box 34, index 27), rig-model.js 160, part-colours.js 115, stage-characters.jsx 144, proxy-figure.jsx 45, proxy-figure-parts.js 44, lowvis/studio/skin.jsx 38, skin-pose.js 64, text/text-object.jsx 106, text/text-record.js 122, auto-flat.js 10 = 2,231; three: TextGeometry.js 102, ExtrudeGeometry.js 910, ShapeUtils.js 114 and earcut, FontLoader.js 262 | none |

The same, for every lane: the module checks print all cases the same (`tests/traces.rs`), and for pictures the
pass line above on every frame the lane's modules draw, beside the floor; frames that differ are listed with their
cause. Sheets go to `<sheets>/<node>/` (`sheet.mjs --port`), the reference
alone is `<sheets>/ref/`.

Calls across lanes (keep these signatures):
- picture-core gives: `device::GpuRenderer` (implements `frame::Renderer`), `from_trace::draw_list`, `order::lists`,
  `output::{tone_map, srgb_encode, WGSL}`, `capture::{normalize_frame_range, RawSink}`; the shader interface it fixes
  for lit materials, lights and shadows (bind groups, the fragment inputs, where `lit::WGSL`, `env_light::WGSL`,
  `shadow::WGSL`, `surface_look::WGSL`, `transmission::WGSL` are included) is written at the head of `device.rs`.
- picture-surface gives: `lit::WGSL`, `env_light::WGSL`, `pmrem::from_equirect`, `transmission::WGSL`,
  `surface_look::{surface_of, WGSL}`, `material_look::{look_material, look_tint, pattern_pixels, depth_rank}`,
  `glow::object_glow`.
- picture-light gives: `lights::{stage_lights, object_light, normalize_lighting}`, `shadow::WGSL`,
  `shadow_fit::fit_key_shadow`, `stage_set::stage_set`, `hdr::{builtin_pixels, decode_radiance}`.
- picture-finish gives: `finish::{finish_look, finish_pass}`, `occlusion::WGSL`, `composite::look_for`,
  `effects::evaluate`, `effect_meshes::{effect_meshes, WGSL}`.
- picture-figure gives: `looks::look`, `skin_pose::follow_bones`, `rig::skeleton`, `part_colours::part_for_bone`,
  `characters::{proxy_figure, proxy_yaw}`, `text::{text_layout, text_object}`.
- to the view group: the producers above return `fragment::Fragment`s; `cc-view` merges them into its draw list.

## Code made for one case (named by rule; ported as it is)

- `stage-lighting.js` LIGHTING_RECIPES: eight lighting looks "tuned by eye" (rules 2, 3).
- `src/lowvis/looks/cube.js` CUBE_SHAPE and `figure.js` BODY.cube: the cube look shaped to the owner's body;
  `slab-core` exists only for one comparison video (rules 1, 2).
- `effects/effect-record.js` presets (smoke, fire, rain, snow, dust, sparks, steam) with their own numbers (rule 2).
- `stage-finish.js` FINISH_LOOKS: the toon look from the owner's references, the line width the owner picked
  (rule 0 decided it; ported as data).
- `part-colours.js` PART_COLOURS and the bone names of one rig (`mixamorig*`) (rule 1).

## Interface needs (for the last lanes; frame.rs is not changed here)

| need | JS that needs it |
|---|---|
| float and cube textures: `Texture` holds RGBA8 only; the environment is a half-float cube-UV map, HDR pictures are float, the sky can be a `CubeTexture` | `stage-sky.jsx` (scene.environment), `stage-hdr-image.js` halfMapFromFloats, three `PMREMGenerator` |
| instanced meshes: per-instance attributes and a count | `effects/effect-meshes.js` instancedQuads (iPos, iParams, iColor, iStreak; rA0 .. rColor) |
| per-material defines and flags of the surface look | `stage-finish-surface.js` applySurfaceLook (COZY_BANDS, COZY_LAMP_STOCK, material.userData.surfaceFill, surfaceLampStock) |
| the clear colour and alpha apart from the background; `backgroundIntensity`, `backgroundBlurriness`, background and environment rotation | three `WebGLBackground`, `stage-sky.jsx`, `stage-finish.js` (setClearColor 0, 0 for the prepass) |
| a light's shadow intensity and blur samples; perspective shadow cameras | three `LightShadow.intensity`, `blurSamples`; `stage-shadow-fit.js` |
| a camera view offset (a crop of a wider frustum), or the projection matrix itself | `stage-capture.jsx` (`cam.view`), three `PerspectiveCamera.setViewOffset` |
| a sprite's centre | three `Sprite.center` (object glow halos) |
| `frustum_culled` per item | three `Object3D.frustumCulled` |
| the fat line material (`LineMaterial`, width in pixels, world units) | three `examples/jsm/lines/LineMaterial.js` (Line2 in the scene); carried as `Material::Program` until then |

## Pass line of the group

Per lane: its module checks all the same; then, once picture-core has the draw loop, the oracle frames of the
documents its modules draw by the picture pass line, beside the floor, with sheets. The group passes when the whole
JS reference run (every frame and pass of `js-mac-b`) is drawn by `picture-oracle` and every frame passes or is
listed with its cause, and the video of a range has the same frame count, size and rate with every frame passing
(PORT-FULL.md line 5).
