# picture-light: lights, shadows and the stage set

Lane `picture-light` of `PORT-PICTURE.md`. The JS original is the specification: `src/stage-lighting.js`, `src/room.jsx`
(Room, StageLights, keyLightColor), `src/scene-lights.jsx` with `src/scene-light-place.js` (the per-frame light numbers),
`src/object-look.js`, `src/light-blockers.js`, `src/soft-shadows.js`, `src/stage-shadow-fit.js`, `src/stage-sky.jsx`,
`src/grid-floor.jsx`, `src/stage-hdr.js`, `src/stage-hdr-image.js`, `src/stage-hdr-builtins.js`, `src/stage-hdr-map.js`,
and three r187's `WebGLShadowMap.js`, `LightShadow.js`, `SpotLightShadow.js`, `PointLightShadow.js`,
`shadowmap_pars_fragment`, `shadowmap_pars_vertex` / `shadowmap_vertex`, `DataUtils` (half floats) and `HDRLoader.parse`.
What these read from other modules is ported beside them: `studio-elements.js` limits, `grid-view.js`
(stageBackground, GRID_FOG, GRID_COLORS), `stage-environment.js` environmentSpec, `object-colors.js`
normalizeObjectColor, `object-hidden.js` isEffectivelyHidden, `material-presets.js` objectMaterialFields (what
objectLookFields answers beside the light; picture-surface ports the same function for materials), and the lights'
half of `stage-finish-surface.js` (aimFillLight).

## What is where

| file | what |
|---|---|
| `src/lights.rs` | stage-lighting.js (normalizeLighting, createKeyLight, LIGHTING_RECIPES, applyLightingRecipe, hazeRange, stageLook with environmentSpec); StageLights (`stage_light_recs`, `stage_lights`), keyLightColor, `aim_fill_light`; object-look.js (normalizeObjectLight, normalizeObjectGlow, objectLookFields, lightLibraryEntry, flickerAt, practicalShadows, capPracticalLights); light-blockers.js (blockedLights, isEffectivelyHidden); makeLight + placeSceneLight (`object_light_rec`, `object_light`); the JS helpers the lane shares (three's colour conversions, JS `Number`, `ToInt32`, `toFixed`, `Math.round`, a record compare) |
| `src/shadow_fit.rs` | stage-shadow-fit.js (`fit_key_shadow`: view volume, casters' extent in light space, the box ladder, texel snap, depth range, radius, normal bias, bias); three's lookAt, quaternion, compose, r187 invert, orthographic projection, shadow matrix, plane transform, bounding spheres (geometry, instanced), and the casters and camera of a dump |
| `src/shadow.rs` | `WGSL`: shadow coordinates (normal bias), interleaved gradient noise, Vogel disk, getShadow PCF with the soft-shadows 16-tap path and the toon look's cut (`bands`), basic, VSM, getPointShadow PCF on six layers, the shadow pass's position; `shadow_camera` (each light's shadow camera after a draw: stock, spot cone, directional box, point faces), `shadow_records` (the device's `ShadowRec` bytes), `perspective_projection`, `look_at_up` |
| `src/stage_set.rs` | Room (`stage_set`, `stage_set_for`: the deck plane and its material as program `room.jsx makeDeckMaterial`, `DECK_GRID_WGSL` for its grid lines), GridFloor (program `grid-floor.jsx GridFloor`, `GRID_FLOOR_WGSL`), StageAtmosphere (`atmosphere`: backdrop colour / gradient sky / HDR map, flat colour, fog, capture fog, exposure, environment, intensities, rotation), `gradient_sky` |
| `src/hdr.rs` | three's toHalfFloat / fromHalfFloat (tables), stage-hdr.js (fields, ids, wrapDegrees, sniff), the three built-in maps, halfMapFromFloats, fitMap, mapHorizon, mapBrightest, analyzedMap, HDRLoader.parse (RGBE, RLE, half floats), decodeRadiance, the map cache's built-in path (`builtin_map`) |
| `tests/picture-light.rs` | kinds of difference of each check (with the corpus), fixed values of the JS, the shadow WGSL compiled and drawn in a lit program (prints `picture-light sign: ...`), times (`CC_LIGHT_TIMES=1`), one fit printed (`CC_LIGHT_DEBUG=<doc>/<name>`) |

## Measures (2026-12-08, Mac, Apple M4 Pro; corpus `024d/corpus/picture`, JS run `js-mac-b`)

| check (`tests/traces.rs`) | result | what it compares |
|---|---|---|
| `lights` | 12,801 of 12,801 | module cases: stage-lighting 1,434, object-look 5,779, light-blockers 200; every dumped light (4,620 stage, 768 practical): type, colour, intensity, ground colour, position, target, distance, decay, angle, penumbra, castShadow, the key's userData and map size, the practical lights' shadow settings and cameras |
| `shadow_fit` | 924 of 924 | the key's shadow projection, view and matrix after every dump's draw, fitted from the dump's camera and casters |
| `shadow` | 2,604 of 2,604 | every other shown light's shadow projection, view and matrix after the draw (fill and rim, practical point, spot, directional); the 12 lights under a hidden group are not counted (below) |
| `stage_set` | 1,614 of 1,614 | per capture the deck node (vertices, matrix, flags, material numbers and userData), and for the 690 frame captures the background (colour, gradient bytes, HDR halves), fog colour and range, stageCapture, backgroundIntensity, environmentIntensity, both rotations, environment present, exposure |
| `hdr` | 64 of 64 | module cases stage-hdr 49, stage-hdr-builtins 6, stage-hdr-image 6; and the page path of each built-in (drawn, halved, analysed) against the catalogue's `brightest` (3) |
| widened corpus (`lights`, `hdr`) | 34,593 of 34,593; 913 of 913 | generated stages, records and files run through the JS original (500 documents: every lighting and key field in range, at and past its ends, of the wrong type; up to 30 records with lights, glows, parents, hidden flags and lights placed inside casters; flickerAt over ids, frames, amounts and fps; Radiance files flat and run-length, wider than 2,048, broken; half maps fitted, flipped, analysed). Two port errors found and fixed: fitMap of a map shorter than its factor read past the data (a panic; JS reads 0), and a flat Radiance buffer whose length is not a multiple of 4 has a fractional texel count in three (the half array keeps every byte, the last texel reads NaN) |
| frames | 0 of 690 drawn by this lane | 594 toon and plain frames wait for picture-finish's `finish_pass`, 96 off frames for picture-surface's `lit::WGSL`; the 234 pass frames are picture-core's (225 pass, unchanged). Sheets: `024d/sheets/picture-light` (24, port side grey) |

Page state the document does not hold is read from the dump, as an input: the UI theme (lights: the background or fog
is the light theme's grey; the set: the hemisphere's ground is the light theme's), the finish look's surface (bands aim
the fill lights flat), which lights are under a hidden group (a take's visibility), and the box a key's shadow camera
held before a draw when no caster can cast into the view. The checks state where each is read.

## Ported as it is (JS behaviours that look wrong)

- `keyLightColor` goes through `getStyle()`: the warmth colour is rounded to 8-bit sRGB (`rgb(232,240,255)`) before the
  light takes it.
- `hazeRange(undefined)` answers NaN for both ends (`1 - undefined`); stageLook always normalizes first, so only a
  direct call sees it.
- `lightLibraryEntry` of a light type (`point`, `spot`, `directional`) answers null: the menu's kinds are `point-light`
  and so on.
- three's `toHalfFloat` truncates the mantissa (no rounding); `fromHalfFloat` of a JS float reads it as int32 bits (the
  module cases hand `analyzedMap` / `fitMap` the built-in's floats: their horizon is 0 and their halves are tiny).
- `mapBrightest` stores luma in a Float32Array but takes the peak from the unrounded value; the 90 % test compares the
  two.
- `blockedLights`: `scaleX || 1` reads a scale of 0 as 1; isEffectivelyHidden is called without the characters, so a
  light carried by a hidden character still counts.
- `aimOf` takes the last key of the record (`Object.keys(...).at(-1)`) to choose between a point and an id.
- The key's shadow box keeps the previous draw's box when no caster can cast into the view (history of the page);
  `fit_key_shadow` takes that box as an input.
- Under the toon look's bands the fill and rim lights' targets sit on the lights themselves: a zero direction (the
  surface look reads it as "light every face alike").
- A spot that casts takes its cone and distance in the draw (SpotLightShadow.updateMatrices): its camera before the
  first draw is the stock one (fov 50, far 40), which a record taken before the draw holds.
- A practical light under a hidden group still exists and keeps the shadow camera of its last draw (page history:
  not ported and not counted by `shadow`; 12 lights in the corpus).

## Not ported, or not measured

| what | why |
|---|---|
| drawing the shadow maps in the device | `device.rs` (picture-core) binds a 1 x 1 cleared map; drawing each casting light's map (`shadow::shadow_pass_position`, three's shadow side: the material's side inverted, double stays double) and binding `shadow::shadow_records` is the join's (interface need below). The lookups compile and draw in a lit program (`tests/picture-light.rs`) |
| VSM moments map and its blur | every dump draws with PCFShadowMap (renderer shadowMap type 1); `get_shadow_vsm` is the lookup only |
| the cube compare of point shadows | the device has a 2D depth array: six layers per point light, the face and its uv picked as a cube sampler does; bilinear taps at a face's edge do not cross to the next face |
| stage-hdr-library.js, the asset store, EXR and picture decoding | page storage (IndexedDB) and three's EXRLoader / the browser's image decoder; no recorded document holds an HDR file (only built-ins), so a port could not be measured (rule 7). Radiance files are decoded (`decode_radiance`) and measured on generated files only (widened corpus) |
| `hdrIdForBytes`, `hdrFileProblem`, `declaredHdrSize`, `normalizeHdrAsset` | the import path of a file (SHA-256 needs a crate PORT-FULL.md does not name) |
| the light markers (bulb, cone, rays) and `emptyPick` | viewport furniture on the gizmo layer (view group) |
| the grid floor in the corpus | no capture draws the grid view; `stage_set_for(.., grid = true)` is built, not measured |
| a take's level track and visibility | page state of a compiled take (object-travel.js trackLevel, trackShown): `object_light_rec` takes the level as an input, the producer leaves a hidden light out |

## Interface needs (for the join; frame.rs is not changed here)

| need | JS that needs it |
|---|---|
| shadow maps drawn per casting light into `shadow_maps` (2D layers; six per point light) and `shadows` filled from `shadow::shadow_records` | WebGLShadowMap.render |
| the key's shadow camera per draw: `frame::Shadow` holds bounds but not the fitted view; the device should take `shadow_fit::KeyShadow` (projection, view, matrix, radius, normal bias, bias) | stage-shadow-fit.js |
| a perspective shadow camera's field of view and a light's shadow intensity | SpotLightShadow, LightShadow.intensity |
| the deck's grid lines in the lit program (`stage_set::DECK_GRID_WGSL` before three's opaque tail) and the program `room.jsx makeDeckMaterial` as a physical material | room.jsx onBeforeCompile |
| a background texture's rotation and intensity, a half-float equirectangular map (the HDR backdrop) | stage-sky.jsx |
| `order::invert` is three's older invert; r187's (`shadow_fit::invert`) rounds differently (the key's view differed in the last bits and moved a box by one texel in 13 dumps until the lane used r187's) | Matrix4.invert |

## Calls across lanes (kept or retyped)

Kept: `lights::{stage_lights, object_light, normalize_lighting}`, `shadow::WGSL`, `stage_set::stage_set`,
`hdr::{builtin_pixels, decode_radiance}`. Retyped (no caller yet): `shadow_fit::fit_key_shadow` takes the light's
position and target, the draw's camera (`FitCamera`), the casters (`Caster`), the light's userData radius and normal
bias and the box and shadow numbers held before, and answers `KeyShadow`; the map's guess (casters' box, radius,
normal bias) could not give the JS's fit. Added: `lights::{stage_light_recs, object_light_rec, aim_fill_light,
stage_look, ...}`, `stage_set::{stage_set_for, atmosphere}`, `shadow::{shadow_camera, shadow_records}`,
`hdr::{builtin_map, decode_radiance_map, fit_map, analyzed_map, to_half, from_half}`.

## Code made for one case (rule numbers; ported as data)

- `LIGHTING_RECIPES`: eight lighting looks tuned by eye (rules 2, 3).
- The three built-in environments (`stage-hdr-builtins.js`): hand-placed lamps, a skyline, a tree line and softboxes
  with their own numbers, and the catalogue's `brightest` directions (rule 2).
- The deck colours and grid ink per theme, the default key (`DEFAULT_KEY_LIGHT`, the owner's pick 2026-11-16), the fill
  and rim positions and colours, `LIGHT_INTENSITY_SCALE` tuned against the old key (rule 0 decided them; data).
- `soft-shadows.js` keeps the five-tap filter at radius 1 so studio frames stay as they were, and 16 taps past it
  (rule 3: a branch kept for old pictures).
- `PRACTICAL_LIGHT_CAP` 16 and `PRACTICAL_SHADOW_CAP` 4, measured on one GPU (data).
