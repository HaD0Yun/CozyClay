# picture-surface: lit surfaces, image light, the surface look, object looks and glow

Lane `picture-surface` of `PORT-PICTURE.md`. The JS original is the specification: `src/stage-finish-surface.js`,
`src/material-look.js`, `src/material-presets.js`, `src/material-textures.js`, `src/primitive-look.js`,
`src/object-glow.js`, three r187's `meshphysical` program (`lights_physical_pars_fragment`, `lights_pars_begin`,
`lights_fragment_begin` / `_maps` / `_end`, `lights_physical_fragment`, `normal_fragment_begin`, `common`,
`envmap_common_pars_fragment`, `envmap_physical_pars_fragment`, `transmission_pars_fragment`, `transmission_fragment`,
`DFGLUTData.js`), `PMREMGenerator.js`, and `src/stage-environment.js` (no lane names it; it makes the PMREM's input and
is ported beside it).

## What is where

| file | what |
|---|---|
| `src/material_look.rs` | MATERIAL_LOOKS, FINISH_ROUGHNESS, `look_tint`, `object_material_fields`, `look_mat` (every number `lookMaterial` sets, `LookMat`), `look_material` (frame material and the pattern tile), `pattern_pixels` (the ten patterns, bytes as the JS), `pattern_params` (where the lit program reads the pattern), `depth_rank`, `primitive_size` |
| `src/surface_look.rs` | `surface_defines`, `surface_of` (defines, stamp, the glass pane's state), `SurfaceSet::params` (the lit program's p11..p13), `WGSL` (the patched chunk pieces: light step, lamp pool, hemisphere steps) |
| `src/lit.rs` | `WGSL`: three's physical model (Standard; Physical's ior, clearcoat, sheen), the light loops in three's order, the indirect light, the material pattern (`onBeforeCompile` "cozyclay-look-1"), the DFG table filtered by hand; `SHADOW_HOOK` and a stand-in while picture-light's shadow::WGSL lacks it |
| `src/env_light.rs` | `WGSL`: `getIBLIrradiance`, `getIBLRadiance`, `roughnessToMip`, the bands' three flat environment values, over the PMREM atlas (read texel by texel and filtered as WebGL 2 filters a cube: seamless across faces, linear between levels) |
| `src/pmrem.rs` | `from_equirect` (fromEquirectangular on the CPU: source cube with four sub-samples, mip chain, GGX levels, integration levels, half-float stores, the source read with seamless cube filtering), `CubeUv` (atlas), `environment_spec` / `environment_pixels` (stage-environment.js) |
| `src/transmission.rs` | `WGSL`: getIBLVolumeRefraction and the transmission mix (reads the transmission target as t4) |
| `src/glow.rs` | `halo_pixels`, `glow_plan` (emissive, halo place, scale, visibility, colour), `object_glow` (the halo as a fragment in the record's group frame) |
| `tests/picture-surface.rs` | the PMREM on a constant map, the PMREM against three's own (`picture-surface pmrem:`), the atlas reader on the GPU against three's texels (`picture-surface env_light:`), the lit program against three's ambient diffuse on a list of its own (sign line `picture-surface lit:`), the beauty measure on the corpus (`picture-surface beauty:`), the check counts |

## Measures (2026-12-08, Mac, Metal, Apple M4 Pro; corpus `024d/corpus/picture`, JS run `js-mac-b`)

| measure | result |
|---|---|
| material_look (module cases material-look 400, material-presets 4,222, material-textures 10; the dumped materials of the objects' meshes: 11,792 materials in 197 documents) | 4,829 of 4,829 cases the same; the ten pattern tiles byte for byte |
| surface_look (every lit material of a mesh off the editor layers, 62,715 in 924 captures: surface defines, stamp, glass pane state) | 924 of 924 |
| glow (634 halos with 942 lit materials: emissive, intensity, no shadow, halo place and scale, visibility, colour, material state, texture bytes) | 634 of 634 (the gain read from the materials, see the check) |
| pmrem (688 environment records against the PMREM target's settings; the port alone on a constant map) | 688 of 688 |
| pmrem against three's own PMREM (review, `pmrem_against_three`; oracle `024d/corpus/review-picture-surface/pmrem.jsonl`: 20 environments, 16 spread over the 53 distinct ones `stageLook` answered in the module cases and 4 generated ends, made by stage-sky.jsx's steps in a headless Chrome on the Mac, every level of every face read back; same = every channel within two half-float steps, 2^-9 relative, or 1e-4) | environmentPixels 20 of 20 within 1e-5; texels 10,453,013 of 10,483,200 (99.71 %); by level: 0 99.91 %, 1 99.39 %, 2 97.75 %, 3 to 5 100 %; largest relative difference 7.4e-3 (level 0), 1.05e-2 (1), 1.5e-2 (2). Before the review's seamless filter: 9,762,218 (93.1 %), level 2 up to 1.67e-1 |
| env_light's atlas reader on the GPU (`env_light_reads_three_pmrem`: `env_sample` at every texel centre of every level of the first environment, the port's PMREM uploaded) | 523,998 of 524,160 give three's texel (the rest are the PMREM's own differences); the atlas layout and face orientation are three's |
| lit (the composed program compiles; 690 captures convert their lit materials to lit draws) | 691 of 691 |
| env_light, transmission (listing checks) | 175 first-frame captures with an environment, 54 stock-draw captures with a see-through material: listed as not drawn with their cause |
| off frames (`off-*`, 96) by the picture pass line | 0 pass; 12 are the viewport's dump (size 1438 x 892, picture-core's note); 84 measured: median mean d 18.6, median share within 8 0.31. Floor (Mac against box, same frames): 94 of 96 pass, median mean d 0.21 |
| beauty read-backs of traced captures (49 drawn of 50; the surface look and, where the document's look makes it, the environment's last PMREM level baked into the program by the test) | 2 pass, 47 differ, median mean d 5.74; 1 not drawn (the device panics, below) |
| lane tests | `pmrem_constant_map_stays_constant`, `lit_program_draws_three_ambient_diffuse` (centre 253 of 255, three's 253) pass |
| pass frames after the lane (rule 10) | 225 of 234, as picture-core measured |

Why frames differ (counts over the 49 drawn beauty captures): a shadow-casting light 49 (shadows are picture-light's
`cozy_light_shadow`; the stand-in shadows nothing), the deck's grid shader 44 (grid-floor.jsx, picture-light), an
environment 38 (drawn from the document in the beauty measure; in the oracle frames the device binds no environment),
the material pattern 15 (the device has no channel for its uniforms and tile), effect meshes 6 (picture-finish). The
off frames add the contact occlusion pass (ao, picture-finish), the image light (no environment in the device), and
the Physical accessors the dumps do not keep (below). Where none of these is in the frame the lit surfaces match: the
side by side sheets show the figures, props and toon bands the same outside shadows, grid and effects.

## Ported as it is

- Under a flat look a glass pane is a plain pane at GLASS_PANE_OPACITY, but an object with its own opacity draws its
  pane at that opacity: pose-fade.js runs on every render after applySurfaceLook and sets it back (the check reads
  it so).
- `surfaceDefines` writes a band field that is missing as the text "undefined" in the define.
- `lookMaterial` ignores a look's `opacity` and `renderer` (the module cases pass them); a matte ceramic gets
  clearcoat 0 and still a clearcoat roughness; an empty colour with no preset colour reaches `new Color("")`, which
  warns and stays white.
- `tintSculpt` compares the record's colour with GREY_BOX case-sensitively, `lookTint` after lowercasing it.
- `patternPixels` stores the raw values in a Float32Array before the means, so the means are of f32 values.
- A glow's halo on a text record is sized from the record's saved footprint, which the page lays out again on load
  (text-record.js); the check leaves the text halo's size out.
- three's MeshPhysicalMaterial with ior 1.5 and the default specular equals MeshStandardMaterial's 0.04; the program
  takes Standard's branch for it.
- r187's PMREM: a mipmapped cube (not the cube-UV strip of earlier releases), rough levels integrated over a 16 x 16
  mip. WebGL 2 filters every cube map seamlessly (a tap past a face's edge reads the next face); the port does the
  same in the PMREM's source reads and in the atlas reader. A tap past a corner takes the mean of the three texels
  there (the hardware's choice is not specified; the measure above shows no class of differences at corners).

## Not ported, or not measured

| what | why |
|---|---|
| the studio reflections (`reflectWhenBare`: RoomEnvironment through `PMREMGenerator.fromScene` with a blur, as the metal, glass, ceramic and plastic presets' envMap while the scene has none) | needs a scene drawn into a cube and the blur pass; no material record keeps the envMap (it is set on the first draw) |
| the pattern texture's mipmaps and anisotropy 8 | the device uploads one level (picture-core) |
| normal maps (tangent frame), alpha, emissive, AO and light maps, iridescence, anisotropy, dispersion, attenuation, rect area lights, light probes | no material `lookMaterial` makes has them; the dumps were not surveyed for them beyond the material kinds |
| the shadow chunk's patch (cut at the middle, no per-pixel noise, kernel 1..2 texels) | inside the shadow lookup, picture-light's; the lit program passes `bands` to it |
| the environment drawn in the oracle frames | the device binds a white texel at group 3 binding 5 (interface need) |
| the image light of the stock draw in the beauty measure | the radiance needs every PMREM level; only the last one is baked by the test |
| the PMREM's last 0.29 % of texels (levels 0 to 2, at most 1.5 % apart) | the GPU's own filtering precision (bilinear and mip weights in fixed point); emulating 8-bit weights was tried and made it no closer |

## Interface needs (for the last lanes; frame.rs and device.rs are not changed here)

| need | JS that needs it | carried meanwhile |
|---|---|---|
| a material's surface look (defines, its own fill and lamp stock) into the lit params p11..p13 (`surface_look::surface_of(..).params()`) | stage-finish-surface.js applySurfaceLook, room.jsx surfaceFill / surfaceLampStock | the beauty measure bakes the capture's shared surface into the program; the deck's own fill is lost |
| OPAQUE (not transparent, normal blending) as p13.y | WebGLPrograms `opaque` | alpha is the material's opacity |
| the pattern: `material_look::pattern_params` into p10.zw, p13.zw, p14, p15 and the tile (`pattern_texture`, mipmapped, anisotropic) as t5 | material-look.js addPattern | off (p14.w is 0) |
| sheen roughness (frame::Material::Physical has none) as p6.w | MeshPhysicalMaterial.sheenRoughness | 0, clamped to 0.0001 |
| the PMREM atlas (`pmrem::from_equirect`) at group 3 binding 5 as a float texture, `light_info.environment.z` its size; the environment rotation (scene.environmentRotation) | stage-sky.jsx, WebGLMaterials envMapRotation | no image light; identity |
| the transmission pass (opaque and back faces into a mip-mapped target) as t4 | WebGLRenderer renderTransmissionPass | a white texel |
| `receiveShadow` of the item for the shadow hook | lights_fragment_begin `receiveShadow` | assumed true |
| the dumps' MeshPhysicalMaterial accessors (clearcoat, sheen, transmission, iridescence, anisotropy, dispersion) | three keeps them as `_clearcoat` behind getters, so the recorder misses them; from_trace reads 0 | the stock draw shows ceramic, fabric, foliage and glass without them |

## Calls across lanes (kept)

`lit::WGSL`, `env_light::WGSL`, `pmrem::from_equirect`, `transmission::WGSL`, `surface_look::{surface_of, WGSL}`,
`material_look::{look_material, look_tint, pattern_pixels, depth_rank}`, `glow::object_glow`. Retyped: `SurfaceSet`
holds the defines as the JS strings, the stamp and the pane state; `pmrem::CubeUv` gained `size` and `levels`;
`glow::object_glow` gives the halo in the record's group frame (the caller multiplies the group's world matrix in;
the materials' emissive is `glow_plan`). New for the light lane: the shadow hook `cozy_light_shadow(shadow_index:
i32, kind: u32, world_position: vec3<f32>, world_normal: vec3<f32>, bands: bool) -> f32` (`lit::SHADOW_HOOK`); once
shadow::WGSL defines it, `lit::WGSL` drops its stand-in by itself (`lit::SHADOWS_IN`).

## Found in another lane (not changed here)

device.rs (picture-core): a transparent double-sided material draws in two passes with pipeline keys that were never
created, and `self.pipelines[key]` panics ("no entry found for key"); `8714deb27b52d340/toon-f119` (its glass pane
under the toon look) hits it.

## Code made for one case (rule numbers)

None added. Ported as the JS has it: MATERIAL_LOOKS (14 presets with numbers chosen by eye) and the ten pattern
functions, one per preset (rule 2); FINISH_ROUGHNESS (rule 2); the toon look's band numbers (FINISH_LOOKS, data;
rule 0 decided them); the deck's own fill and stock lamp light (`userData.surfaceFill`, `surfaceLampStock`: one
material of room.jsx, rule 1); HALO_GAIN and POINT_RADIUS (data).
