# dev-surface: the pattern tile, sheen roughness and the studio room in the device

Continues `bind-surface` (port/bind-surface.md). The JS original is the specification: `src/material-look.js`
(`patternTexture`, `addPattern`, `studioReflections`, `reflectWhenBare`), `src/material-presets.js` (sheenRoughness of
fabric and foliage), three r187 `WebGLTextures.js` (generateMipmap, anisotropy), `PMREMGenerator.js` (fromScene,
`_blur`, `_applyPMREM`), `examples/jsm/environments/RoomEnvironment.js`, `lights_physical_pars_fragment`,
`WebGLRenderer.js` (setProgram: a material's own envMap at its envMapIntensity, unrotated).

## What is where

| part | where | what it does |
|---|---|---|
| mip-mapped textures | `device.rs upload_texture`, `mip_chain` | `Filter::Mipmap` (three's LinearMipmapLinear with generateMipmaps) uploads every level down to 1 x 1, each the 2 x 2 box of the one above (sRGB bytes averaged as light); the sampler filters between levels. Before, level 0 only: the pattern tile aliased into grain at a distance |
| the pattern tile's anisotropy | `device.rs` (material group) | material-look.js `texture.anisotropy = 8` for the tile the lit program samples in t5 |
| the tile's lookups | `lit.rs look_triplanar` | texture2D's implicit derivatives given explicitly (`textureSampleGrad` with the derivatives of vLookPos); before `textureSampleLevel(.., 0)` |
| sheen roughness | `device.rs sheen_roughness_of` | a lit page program's own uniform `sheenRoughness` (the producer's; frame.rs's Physical has no field) into p6.w; without it three's default 1 (was 0, clamped to 1e-4: no sheen) |
| the studio room | `pmrem.rs room_environment` | `fromScene( new RoomEnvironment(), 0.04 )`: the room ray-cast at each texel centre of a 256 cube (the boxes, the back-sided room, the six area lights, the point light through `RE_Direct_Physical` with the DFG table of lit.rs), the two blur passes, the source's mips, `_applyPMREM` (shared with `from_equirect`). Made once per process |
| reflectWhenBare | `graph/environment.rs`, `device.rs room_environment`, `lit.rs`, frame.rs `Extras::reflect_when_bare` | a bare stage (no environment source) with materials named in the field: the room's atlas with `LightInfo.environment.w` 1; each lit draw's p2.z is its strength (0 for the rest) and weighs the image light; the rotation is the identity |

## Measured

The picture measure of PORT-BIND.md on the box (Vulkan, RTX 3070), 690 stills against `js-box`: see
`notes/024f/fix-dev-surface-diff.md`. The room's level 0 against three's own (`tests/dev-surface.rs
studio_room_against_three`, the oracle made by three r187 in a headless Chrome): 1,179,618 of 1,179,648 channels within
two half steps; means 0.9237 (three) and 0.9245 (port).

## Producers (not in this file's crate scope; `notes/024f/notes-dev-surface/producers.patch`)

- cc-view `scene/build.rs stage_look`: the look's own environment (`pmrem::stage_environment`) when the stage names
  no built-in HDR map. Without it the kernel's pictures have no image light on most stages.
- cc-viewport `list.rs` and `stage_set::bind_capture`: the pattern program's `sheenRoughness` uniform.
- `Extras::reflect_when_bare` is filled by no producer: filled from the looks, 24 frames of the corpus move away from
  the JS (up to +18 mean difference) although the room matches three's; the Studio's frames show no room reflection
  on those materials. Cause not found.

## Code made for one case (rule numbers)

None added. Ported as the JS has it: the presets' sheenRoughness and env strengths (rule 2, `material_look`), the
room's boxes and lights (three's RoomEnvironment, rule 2), the tile's anisotropy 8.
