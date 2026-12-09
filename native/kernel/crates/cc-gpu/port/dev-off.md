# dev-off: the plain lit picture, a look material as the Studio draws it, studio reflections on a bare stage

Continues `dev-surface` (port/dev-surface.md) and `bind-stage` (port/bind-stage.md, "Needs": specularIntensity).
The JS original is the specification: `src/material-look.js` (`lookMaterial`, `addPattern`, `reflectWhenBare`),
`src/primitive-look.js` (`usePrimitiveLook`), `src/props.jsx` (`Primitive`), `src/shared-sculpt.js` (`sculptInstance`,
`tintSculpt`), `src/sculpt-thumb.js` (`renderNow`), `src/room.jsx` (`makeDeckMaterial`), three r187
`Material.copy`, `MeshPhysicalMaterial.copy`, `lights_physical_fragment`.

## What the JS does that the kernel did not

| JS behaviour | evidence | kernel before | where now |
|---|---|---|---|
| a primitive with a material or a finish (and no auto colour) draws the material `lookMaterial` mints (props.jsx `usePrimitiveLook`): preset numbers, pattern, reflections on a bare stage | the JS frames' dumps: 960 of 960 primitive look materials of a patterned preset carry the pattern program key | props.jsx's clay (roughness 0.82, the record colour) for every primitive | `material_look::primitive_look`, `look_draw` (minted); producer: cc-viewport `list.rs` |
| a sculpt part draws a COPY of its look (shared-sculpt.js `material.clone()`): three's `Material.copy` keeps the numbers, sheen roughness too, but not `onBeforeCompile`, `customProgramCacheKey` or `onBeforeRender`: no pattern, never the studio room | 0 of 42,216 sculpt part materials in the dumps carry the pattern key | the pattern program and its tile on every patterned part | `look_draw` (copy); producer: `list.rs` |
| the record's colour multiplies each part's colour (`tintSculpt`; not the default grey, not under auto colour) | e.g. a wall of part colour #c2c6c8 and record colour #e6e1d6 | not applied | `material_look::sculpt_tint`; producer: `list.rs` |
| reflectWhenBare: on a stage with no environment a minted look of a preset with `env` reflects the studio room at that strength | the dumps: a room CubeTexture on 13 of 14 look materials of one bare stage (the 14th not traced; three calls onBeforeRender only for an object it draws), on none of 35 other metals | no producer filled `Extras::reflect_when_bare` | producer `list.rs` from `look_draw`'s `reflect_when_bare` |
| the deck's `specularIntensity: 0` (room.jsx): no specular at all (F0 0, F90 0) | the off frames' far deck was 13 to 75 levels brighter (grazing sky) | the default 0.04 and F90 1 | lit.rs (1 - p9.w), `graph/programs.rs deck_draw` |
| sculpt-thumb.js draws `buildSculptGroup`'s own group: minted materials (pattern, room) | sculpt-thumb.js 40 | (as the scene) | producer: cc-viewport `export.rs` (`gpu_list_with`, sculpt minted) |
| a record's own `opacity` below 1 (props.jsx `applyPoseFade(group, fade, object.opacity ?? 1)`): every mesh material of the object transparent at its opacity times it, no depth write | 11 objects in 8 of the 200 documents | drawn opaque | `material_look::object_opacity`, `fade_material`; producer: `list.rs` |

## What is where (this crate)

| part | where |
|---|---|
| `primitive_look(object, kind, side)` | `src/material_look.rs`: usePrimitiveLook's active test (JS truthiness of autoColor, material, finish), PRIMITIVE_SIZE, the side props.jsx passes |
| `look_draw(lm, lit, minted, map) -> LookDraw` | `src/material_look.rs`: the draw list's material and the room strength; the pattern program with the tile (minted), or without a tile when the copy's sheen roughness is not three's default 1 |
| `sculpt_tint(object)` | `src/material_look.rs` |
| `object_opacity(object)`, `fade_material(material, own)` | `src/material_look.rs` (pose-fade.js with no pose fade) |
| `look_program(lit, pattern)` | `src/stage_set.rs`: the pattern program's material with or without the pattern (`pattern_material` calls it) |
| slot 2 without `lookMap` | `src/graph/programs.rs pattern_draw`: the lit material alone (lookTile 0 turns lit.rs's pattern code off) |
| specularIntensity | `src/lit.rs` (both branches of lights_physical_fragment: with ior 1.5 they are the same numbers), `graph/programs.rs deck_draw` writes 1 - specularIntensity into p9.w; every other draw leaves p9.w 0 |

## Producers (outside this crate's files; `notes-dev-off/producers.patch`, not applied here)

- cc-viewport `list.rs`: a primitive's look from its record (`primitive_look`, `look_mat` with the depth rank,
  `look_draw` minted, the glow's emissive), a sculpt part's look as a copy (`look_draw` not minted) times the record's
  tint (`sculpt_tint`), `Extras::reflect_when_bare` filled from `look_draw`, a record's own opacity on its mesh
  materials (`fade_material`); `gpu_list_with(draw, scene, sculpt_minted)`.
- cc-viewport `export.rs`: the sculpt card picture draws the sculpt parts minted (sculpt-thumb.js); the made card
  pictures and every other list draw copies.

## Code made for one case (rule numbers)

None added. Ported as the JS has it (rule 2): the deck's specularIntensity 0, PRIMITIVE_SIZE, GREY_BOX as the
"no tint" colour, the presets' env strengths (dev-surface).

## Measured

The picture measure of PORT-BIND.md on a Linux box (Vulkan), the 690 stills against the JS frames of the same box:
base 332 pass, mean of the frames' mean differences 2.492; the crate's changes alone (the deck's specularIntensity is
the only one a producer already calls) 347, 2.404; with the producers above 600, 0.974 (toon 484 / 561, off 83 / 96,
plain 33 / 33), 475 frames closer, 1 farther (+0.26), no base pass lost. The card pictures (470, drawn natively):
sculpt 124 -> 214 of 273, made 122 -> 160 of 197 with the producers, none farther.
