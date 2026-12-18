# bind-surface: the environment light, the surface look, transparency and transmission in the device

Lane `bind-surface` of `PORT-BIND.md`. The JS original stays the reference: `src/stage-sky.jsx` (environmentMap,
prefiltered, environmentIntensity and environmentRotation), `src/stage-environment.js`, `src/stage-hdr-map.js`,
`src/stage-finish-surface.js` (applySurfaceLook), `src/material-look.js`, three's `WebGLRenderer.js`
(renderTransmissionPass, renderObject's two passes), `WebGLMaterials.js` (envMapRotation), `PMREMGenerator.js`,
`envmap_physical_pars_fragment`, `transmission_pars_fragment`.

## What is bound

| part | where | what it does |
|---|---|---|
| pass `environment` | `src/graph/environment.rs` | the list's environment source (`Extras::environment_source`, else the texture `Look::environment` names) prefiltered by `pmrem::from_equirect`, uploaded as half floats, into `Frame.res.env` with `LightInfo.environment` (intensity, present, face size) |
| the atlas kept | `device.rs GpuRenderer::environment` | the last source's atlas is kept by its hash: a video prefilters once |
| environment rotation | `device.rs light_records`, `env_light.rs` | `LightInfo.env_rotation` = makeRotationFromEuler(`Extras::environment_rotation`) transposed, applied to the world direction before the lookup |
| producer helper | `pmrem::stage_environment(stage, light_theme, grid)` | StageAtmosphere's environment of a stage: a built-in HDR map (drawn here) or the look's own sky (stage-environment.js); intensity and rotation as the page sets them |
| surface look | `device.rs surface_of_list`, `draw_pass` | applySurfaceLook: the `stage-finish.js` pass's `surface.*` params give the lit draws their p11..p13; glass panes turn plain (transmission 0, transparent, 0.22, no depth write) |
| OPAQUE | `device.rs lit_draw` | p13.y as three's OPAQUE define (alpha 1 for an opaque material) |
| transmission | `device.rs draw_scene_mode`, `make_mips` | renderTransmissionPass: the opaque list into a 4-sample half-float target, its mip chain, then (double-sided transmissive) the back faces reading it into a second target; the lit draws with transmission read it as t4 |
| two-pass transparency | `device.rs two_pass` | a transparent double-sided draw's two culls' pipelines are made (it panicked: "no entry found for key") |
| ior | `lit.rs` | the Standard branch sets `m.ior` (1.5) too; transmission read an unset ior and drew black |

What producers put in: bind-stage's `scene/build.rs` calls `pmrem::stage_environment`, bind-finish's
`scene/finish_look.rs` adds the `surface.*` params, and `from_trace.rs` does both for the oracle (a patch for the join).

## Measures (2026-12-09, Mac, Metal, Apple M4 Pro; corpus `024d/corpus/picture`, JS run `js-mac-b`)

| measure | base | after |
|---|---|---|
| module checks material_look, surface_look, glow, pmrem, lit, unlit, device | 4,829, 924, 634, 688, 691, 8, 132 all same | the same |
| env_light (the environment the stage gives against the dump's: present, intensity, rotation; 230 first frames) | 0 of 175 (listing) | 230 of 230 |
| official oracle (`picture-oracle`, lists from from_trace: no environment source) | 330 drawn, pass 225 of 234 pass frames, mean of means 5.519 | the same (5.519) |
| frames with the producer's fill (`tests/bind-surface.rs frames`), environment pass on / off | - | 330 drawn; pass 225 both; mean of means 2.291 on, 5.519 off; 84 measured off frames: 57 closer, 8 farther, 19 same; median mean d 5.60 on, 18.59 off |
| beauty read-backs of the traced captures (graph passes to the scene, no bake) | 49 drawn, 2 pass, median 5.74 (with bake), 1 panic | 50 drawn, 2 pass, median 5.47; environment off: 0 pass, median 28.7; 34 closer, 5 farther, 11 same |

The 8 off frames and 5 beauties farther with the environment are scenes whose JS frames are darkened by shadows the
device does not draw yet (shadow maps are bind-shadow's): the environment lifts every surface, so the missing shadows
show more (sheets `off-frames/80483b379d670eee-off-f119.png`: JS, on, off).

## Not done here (needs a frame.rs field: the map's, the join's)

A material's own surface fill and lamp stock (the deck), the pattern's uniforms and tile, sheen roughness (p6.w is 0,
clamped to 1e-4), the studio reflections of a bare stage (reflectWhenBare: RoomEnvironment through fromScene), the
transmission values of the oracle's dumps (three keeps them behind accessors). cc-shape `run::preset_transmission` is
not deleted: cc-shape does not depend on cc-gpu; `material_look::part_transmission` answers the same for every preset.

## Code made for one case (rule numbers)

None added. Ported as the JS has it: the glass pane's opacity under a look (GLASS_PANE_OPACITY, rule 2); the presets
(rule 2) are read through `material_look`.
