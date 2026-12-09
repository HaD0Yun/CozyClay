# bind-shadow: shadow maps in the device

Lane `bind-shadow` of `PORT-BIND.md`. The JS original is the specification: three r187 `WebGLShadowMap.js` (render,
getDepthMaterial, renderObject), `shadowmap_pars_fragment` / `shadowmap_pars_vertex` / `lights_fragment_begin` (the
lookups and where they are applied), `LightShadow.js`, `SpotLightShadow.js`, `PointLightShadow.js`, and the page's
`src/soft-shadows.js` and `src/stage-shadow-fit.js`. The math was ported by picture-light (`shadow.rs`,
`shadow_fit.rs`, `lights.rs`); this lane draws the maps in the pass graph and binds them to the lit programs.

## What is where

| file | what |
|---|---|
| `src/graph/shadow_maps.rs` | the pass `shadow_maps`: three's depth maps of every casting light into one `Depth32Float` 2D array (tiles), the depth material's rules (casters: shown, on the list's layer, `cast_shadow`, meshes, lines and points, not sprites; side inverted, double stays; a mirrored world flips the face; a map with alphaTest discards; one draw per material group and per instance of `ext.instances`), the comparison sampler (LessEqual, linear, clamp), `f.res.shadow` |
| `src/shadow.rs` | `WGSL`: `cozy_light_shadow` (the hook lit.rs calls: receiveShadow, gl_FragCoord from the world position, PCF directional / spot and point lookups), `shadow_atlas` (where a shadow's map lies in the array); `DEPTH_WGSL` (the depth material); `casting_lights` (the casting lights of a list with their cameras: the key fitted, the others by three), `atlas_layout`, `tile_of`, `list_fit_inputs` (the fit's camera and casters from a list), `shadow_records` (now with intensity and first layer) |
| `src/shadow_fit.rs` | unchanged but `sphere_union` made public (an instanced item's caster sphere) |
| `tests/bind-shadow.rs` | `pass_draws_shadows` (a list of its own: key, spot and point; prints the sign), `cameras_from_the_list` (every casting light's camera from the capture's list against the JS's after the draw), `probe_casting_lights` (what the corpus casts with) |

## Choices (by a stated measure)

- **The array.** The group-3 binding is a `texture_depth_2d_array` (device.rs, not this lane's). Its layers are as wide
  as the widest map of the draw; a map of size s takes an s x s tile, a light's faces the tiles of its own layers from
  its first layer (`ShadowRec.params2.y`, the field the prelude names "blur samples": VSM is not drawn). Taps are held
  half a texel inside the tile: three's clamp to edge. Memory of the corpus's largest draw (key and four spots): five
  2048 layers, 80 MB.
- **Point lights: six tiles, not a cube.** A cube array needs the binding changed. Measure (traced beauties with a
  point shadow, Mac): 8 of 9 closer to the JS than without the pass, the ninth 0.017 farther (mean 28.9, effects not
  bound); `0df08ccb8a02cd55` 14.79 -> 0.03. Known difference: a bilinear tap at a face's edge does not cross to the
  next face (three's seamless cube filtering does): at most a half-texel band along the seams of a 512 map.
- **The stage key.** The list has no field that marks the key: the pass takes the first casting directional light (the
  Room's lights come before every record's in both producers; 924 of 924 captures). The list's `Shadow` of the key
  holds what the shadow held before the draw (from_trace: the dump's; `lights::stage_lights`: the stock box with the
  look's radius and normal bias). A box on the fit's ladder was left by a fit, so the look's numbers are recovered from
  it (radius x scale, normal bias / max(1, scale)); any other box is the stock one and its numbers are the look's.
- **gl_FragCoord.** The hook has no fragment position: it is the pixel centre the world position projects to
  (`floor(..) + 0.5`), which is gl_FragCoord unless float error crosses a pixel edge.
- **Pipelines per draw.** Two headless devices of two instances compare equal in wgpu 30 (`Device == Device` compares
  ids), so no cache keyed by device is safe; the pass makes its module and pipelines each draw. Cost measured below.

## Measures (2026-12-09)

Mac, Metal, Apple M4 Pro, corpus `024d/corpus/picture`, JS run `js-mac-b`; on = the graph as committed, off =
`CC_GPU_PASSES_OFF=shadow_maps` (the base tree gives the same compare numbers as the off run on all 924 captures).

| measure | on | off (base) |
|---|---|---|
| module checks `lights`, `shadow`, `shadow_fit`, `stage_set`, `lit` | 12,801 / 2,604 / 924 / 1,614 / 691 all same | the same |
| oracle frames pass (330 drawn, 594 toon and plain refused: the finish is bind-finish's) | 228 | 225 |
| pass frames (depth, normal) | 225 of 234 | 225 of 234 |
| off frames (96; 84 compared, 12 differ in size) | 3 pass; 34 closer, 14 farther within the floor, 36 farther beyond it | 0 pass |
| traced beauties (`calls[0].read`, 49 drawn) | 17 pass, median mean d 1.058; 48 closer, 1 farther by 0.017 | 2 pass, median 5.739 |
| every casting light's camera from the list vs the JS after the draw | 1,212 of 1,214 | - |
| time, 96 off frames, 1920 x 1080 | 10.9 s | 8.7 s (+23 ms a frame) |

Box, Vulkan, RTX 3070, against the box's own JS run `js-box`: frames 227 pass of 330 drawn (off 225); off frames 2 of
68 compared pass (0), 29 closer, edge F1 higher in 62; beauties 17 of 49 pass (2), median mean d 0.925 (5.625);
cameras 1,207 of 1,214 (7 key boxes one texel off, as on the Mac); the unit test's sign on Vulkan.

Why the 36 off frames move away: the oracle's device binds no environment yet (bind-surface), so where the key is
shadowed the JS still has the environment's fill and the port has only ambient and hemisphere: the shadow is right
and too dark. Evidence: 22 of the 36 belong to documents with a traced beauty (drawn with the environment baked in),
and all 22 beauties move closer (e.g. `9909e44fc3d51480` frame 41.1 vs 33.3 off, its beauty 1.10 vs 8.99); edge
agreement (compare.mjs edge F1) rises in 34 of the 36. Sheets for the owner: `024e/sheets/bind-shadow` (`beauty-*`
49, `off-*` 96; JS left, port right).

## Kinds of difference left

| kind | count | cause | where it shows |
|---|---|---|---|
| key box one texel lower or left | 2 of 924 keys (Mac), 7 (box) | the list's numbers are f32: a box centre that is a whole texel in f64 floors one texel down | a picture: the shadow moves 1.4 cm |
| shadowed areas darker than the JS in oracle frames | 36 off frames | no environment light bound (bind-surface) | pictures until the environment is bound |
| point shadow at a cube face seam | not counted | six tiles, no seamless filter | pictures with point shadows, a half-texel band |
| receiveShadow false still shadowed | not counted | device.rs writes `object.flags.y` 0 for every item (join need) | a mesh that does not receive |
| an alphaToCoverage material casts with its own alphaTest | 3 materials in 1 document (`7d8472f85b515691`, toon captures, not drawn: finish) | three's depth material takes alphaTest 0.5 when `alphaToCoverage` is true (WebGLShadowMap getDepthMaterial); `frame::MaterialBase` has no such field (join need) | the shadow of a cutout card or a textured lettering: the JS cuts at 0.5, the port at the material's 0.15, so a soft-edged texture casts a slightly wider shadow |

## Not ported, or not bound

| what | why |
|---|---|
| Basic and VSM lookups chosen by `Look::shadows` | the record has no field for the type; every capture and the page draw PCF (PCFSoft falls back to it in r187). `Off` draws no map: the device's stand-in record is zero and `cozy_light_shadow` reads a map size of 0 as "no map" (lit), as three compiles no lookup without USE_SHADOWMAP |
| VSM moments and blur | as above |
| `receiveShadow` | the hook reads `object.flags.y == 1` as "does not receive"; device.rs must write it (join) |
| skinned figures in the fit | the JS fits a skinned mesh by its bones (pad 0.35 m); a list has posed meshes only: their bounding sphere. Measured inside the 1,212 same cameras |
| the key's userData in the list | recovered from the box ladder (above); a field would be exact (join) |

## Interface needs (for the join)

- `device.rs`: write `object.flags.y = 1` for an item with `receive_shadow == false`; rename `ShadowRec.params2.y` to
  "first layer"; drop lit.rs's `shadow_stand_in` (dead now that `SHADOWS_IN` is true).
- `frame.rs`: `MaterialBase.alpha_to_coverage` (props.jsx cutouts and text-object.jsx set it), so the pass uses three's
  depth alphaTest 0.5 for such a material.
- `frame.rs`: a mark of the stage key (followSet) and its userData radius and normal bias on `Shadow`, so the pass
  does not read the first casting directional light as the key.
- Not caused here: `device.rs:742` panics ("no entry found for key") on a transparent double-sided draw whose cull
  variants were not made (12 toon captures, the same on the base); `tests/picture-core.rs picture_core_lit_interface`
  and `tests/picture-light.rs picture_light_shadow_wgsl` fail because their own lit sources lack `by_inverse_view`
  that env_light.rs calls (the same on the base).

## JS deletions

`src/soft-shadows.js` and `src/stage-shadow-fit.js`: imported by `room.jsx` (the three.js mount): the join deletes
them with the mount. `src/light-blockers.js` stays: `commands/objects.js` and `studio-made-assets.js` read it (the
agent's tools). Nothing deleted in this change.

## Code made for one case (rule numbers)

- `soft-shadows.js`: radius 1 keeps the five-tap filter, past it 16 taps (rule 3: a branch kept for old pictures),
  ported as it is in `get_shadow`.
- stage-shadow-fit.js's ladder of box sizes, pad, bone pad, reach and bias in metres (data tuned by eye, rule 0).
- The caps of 16 lights and 4 shadows are the producer's (lights.rs, data).

## Sign

`bind-shadow sign: shadow_maps drew <n> lights, <f> faces, <c> casters, <s> x <s> x <l> on <backend> <device>` from
`cargo test -p cc-gpu --test bind-shadow pass_draws_shadows -- --nocapture`; in any draw, the graph's log entry
`shadow_maps` holds the same `<n> lights, <f> faces, ...` text only when the pass drew maps.

## Lane dev-shadow: ground shadows in the real chain (2026-12-09)

The join's check A video showed no ground shadows under the people and the furniture where the Studio has them. Found
in the real chain (document -> cc-viewport picture.rs -> cc-view list -> device), not in a module test:

| step | what it holds for frame 96 of the check A document |
|---|---|
| list | the key directional light with its shadow (2048, normal bias 0.02, radius 1); 53 casting items on the picture's layer; 100 receiving items |
| pass `shadow_maps` | `1 lights, 1 faces, 53 casters, 2048 x 2048 x 1`: the map is drawn |
| look off (`--toon off`) | the ground shadows are drawn |
| toon look | the shadows almost vanish on the deck |

Cause: under the toon look's bands the deck takes the look's fill gain (2.2) instead of its own (room.jsx
`makeDeckMaterial` sets `userData.surfaceFill` 1 and `surfaceLampStock`; applySurfaceLook gives such a material its
own defines). The JS's recorded draw of the corpus says the same: the deck's defines carry `COZY_FILL` "1.0" and
`COZY_LAMP_STOCK` while every other lit material carries "2.2". The deck is a page program
(`stage_set::deck_material`, uniforms `surfaceFill`, `surfaceLampStock`), and device.rs applies the look's shared
surface numbers to every lit draw (`surface_defines(.., Own::default())`): 2.2 times the sky and ground fill on the
deck drowns the key's shadow. The shadow files are not the cause; the repair is in device.rs (not this lane's file).

### Interface needs (device.rs), as a patch

`024f/notes-dev-shadow/device.patch` (applies to this tree):

- a page program whose uniforms carry `surfaceFill` / `surfaceLampStock` takes them as its own (`surface_look::Own`)
  under the bands, as applySurfaceLook reads a material's userData;
- `object.flags.y` = 1 for an item with `receive_shadow` false (three's `receiveShadow` uniform), which
  `cozy_light_shadow` already reads.

Measured with the patch (box, Vulkan RTX 3070, 690 stills of `024d/corpus/picture` against `js-box`; the base run of
this tree reproduces the join's numbers exactly):

| run | pass | mean of means | closer / farther / same (vs base) |
|---|---|---|---|
| base (148f70a2) | 47 | 29.420 | - |
| deck's own fill | 63 | 29.238 | 99 / 202 / 389 |
| and receiveShadow | 63 | 29.238 | the same 690 frames as the line above (no corpus frame has a non-receiving item under a shadow) |

By finish: toon 561 frames, pass 10 -> 26, mean 32.198 -> 31.974; off 96 and plain 33 unchanged. Passes lost: none.
Farther: 202 toon frames, median +0.22, 16 by more than 1, at most +4.45 (`028e351f29856ea2`, `1ebaad6df033491b`:
night stages whose JS deck is bluish and lighter than the port's under either fill; the deck's hue and level beside
the JS's own fill 1 is the environment and sky fill, not the shadow). Test: `pass_draws_shadows` with
`CC_BIND_SHADOW_RECEIVE=1` checks receiveShadow false (passes with the patch, fails without: 1,534 of 1,534 shadowed
pixels stay shadowed).

### Point-light shadows of light objects

Drawn in the real chain: the list's lights match the JS's recorded draw (bind-video: 690 of 690, shadows included).
The 105 frames of the 31 documents with a casting point light: pass 1 -> 1, mean 24.39 -> 24.34 with the patch. Three
of them were put beside the JS (`7dc590342128827b` toon f239, `1119ec349875d593` off f239, `287170c3ce21cf1a` toon f0):
the point shadows are on both sides; the visible differences there are the surface pattern, the figure look and the
environment. Not counted shadow by shadow. The six-tile seam (above) stays.

### Not ported here

- alphaToCoverage casters (three's depth alphaTest 0.5): `frame::MaterialBase` has no field (the map's shared file);
  3 materials in 1 document.
- Basic and VSM lookups, VSM blur: as above (no shadow type in the record; the corpus is all PCF).

### Review (2026-12-09)

Measured again on the box (Vulkan RTX 3070, 690 stills against `js-box`): this tree as committed gives 47 pass, mean
of means 29.4197, all 690 frames the same as the base (the change is a WGSL comment and a gated test); with the
device change applied, 63 pass, 29.2377, 99 closer / 202 farther / 389 the same, no pass lost, toon 10 -> 26. The
device change is the JS's rule as ported in `surface_look::surface_of` (a material's own `surfaceFill` /
`surfaceLampStock` under the bands), read from any page program's uniforms: no per-object code. Deck colour samples
show where the 202 farther frames come from: on day stages the deck under the device change equals the JS's to the
unit (`0adace8226da5a11` f59: 235,237,241 both), on the night stages the JS deck is bluish (80,85,100) where the port
is grey (62,60,60 with the change, 69,67,68 without): a hue the shadow and the fill do not make (environment / sky,
not this lane's). `pass_draws_shadows` on Vulkan: passes on this tree; with `CC_BIND_SHADOW_RECEIVE=1` it fails here
(1,535 of 1,535 pixels shadowed) and passes with the device change (0).

Three r187 samples point shadows from a `samplerCubeShadow` (seamless across faces); the port's six tiles stay until
the group-3 binding (device.rs) becomes a cube array: the seam band above stays a known difference.
