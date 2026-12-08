# Lane bind-stage: the stage set in the device and in the viewport's list

The JS original is the specification: `src/room.jsx` (makeDeckMaterial, Room), `src/grid-floor.jsx` (GridFloor),
`src/material-textures.js` and `src/material-look.js` (addPattern), `src/stage-sky.jsx` (StageAtmosphere) as
`stage_set::atmosphere` ports it, three's `WebGLBackground.js` (backgroundIntensity, backgroundRotation).

## What is bound

| part | where | drawn by |
|---|---|---|
| program slot 0: the deck (`stage_set::DECK_PROGRAM`) | `src/graph/programs.rs` `deck_draw`, WGSL `DECK_MAIN` over `stage_set::DECK_GRID_WGSL` | the lit program, its outgoing light times the line ink (gridInk in p7.w, p8.w) |
| program slot 1: the grid view's plane (`stage_set::GRID_PROGRAM`) | `grid_draw`, WGSL `GRID_MAIN` over `stage_set::GRID_FLOOR_WGSL` | unlit, its colour written as it is (no tone mapping, colour space or fog, as the JS ShaderMaterial) |
| program slot 2: a preset's pattern (`stage_set::PATTERN_PROGRAM`) | `pattern_draw` | `Program::Lit` itself (lit.rs's pattern code) with `material_look::pattern_params` and the tile in t5 |
| the deck, grid and patterns of a recorded draw | `stage_set::bind_capture` (by the material's `programKey`; the pattern from the document's part or primitive) | the measure (`tests/bind-stage.rs frames`); `from_trace` and the map's `picture-oracle` do not call it yet (Needs) |
| the viewport's list | `cc-viewport/src/list.rs`: deck and grid programs, a part's pattern and tile (once per pattern), scatter instances one item each with the instance colour (material colour white for a tinted part, applySculptColours), a gradient part's vertex colours; under auto colour (autoFlat, buildSculptGroup's materialFor) neither, as the JS skips applySculptColours | the scene pass |
| the viewport's look | `cc-view/src/scene/build.rs stage_look`: gradient sky or built-in HDR backdrop as the background texture (its floats clamped to 0..1, as `from_trace` reads a float texture), the fog's colour the flat sky (the backdrop's horizon times its intensity under an HDR backdrop), exposure, environment intensity, `Extras` background intensity and rotations, a built-in HDR map as `Extras::environment_source` | background.rs, bind-surface's environment pass |
| `background::cube_draw_for` | `src/background.rs` | not called yet: device.rs calls `cube_draw` (Needs) |
| `hdr::map_float_texture`, `hdr::map_rgba8_texture` | `src/hdr.rs` | build.rs |

## Deleted

- `cc-view/src/scene/sculpt_parts.rs` (the second copy of expandSculptParts): `props.rs` reads cc-shape's
  `recipe::expand_sculpt_parts`, `part_matrix` and `part_geometry::has_builder`. Outside the lane's file list this
  needed: `cc-view/Cargo.toml` (cc-shape as a dependency, one line), `cc-view/src/scene/mod.rs` (the module line),
  `cc-view/src/scene/props.rs` (the call site).
- JS `room.jsx`, `grid-floor.jsx` (App.jsx mount) and `material-textures.js` (`material-look.js`, the mount): kept for
  the join (PORT-BIND.md deletion list).

## Needs (for the join or the owning lane)

- `from_trace::draw_list` (or `picture-oracle`) calls `stage_set::bind_capture` so the map's picture measure draws
  the deck's lines and the patterns (the lane's frames test does).
- device.rs `draw_scene_mode`: `background::cube_draw_for(list, 0, tone_mapped)` in place of `cube_draw(0, ...)`,
  so backgroundIntensity and backgroundRotation reach the sky; backgroundBlurriness (a PMREM of the sky) is not drawn.
- lit.rs: `specularIntensity` (the deck's 0) has no input; the deck keeps the default 0.04 specular as every recorded
  MeshPhysicalMaterial does today. The surface look's own userData (surfaceFill 1, surfaceLampStock) is carried in
  the deck program's uniforms; p11..p13 are filled by no draw yet (bind-surface / bind-finish).

## Ported as it is (rules 2, 3)

Deck colours and glow, GRID_INK, TILE_M, the grid view's colours and fade distance, the pattern tiles' seeds and
formulas: per-case numbers of the JS, carried unchanged.
