# picture-core: the draw loop and the unlit picture

Lane `picture-core` of `PORT-PICTURE.md`. The JS original is the specification: three r187's draw path
(`WebGLRenderer.js` projectObject / renderObjects / renderObject, `WebGLRenderLists.js`, `WebGLBackground.js`,
`WebGLState.js` sides and blending, the unlit `ShaderLib` programs, `tonemapping_pars_fragment`,
`colorspace_pars_fragment`, the fog chunks, `examples/jsm/lines/LineMaterial.js`) and the page's `src/render-passes.js`,
`src/depth-plate.js`, `src/offscreen-export.js` (range, rows, order) and `src/stage-capture.jsx` (targets, fog push,
gizmo layer).

## What is where

| file | what |
|---|---|
| `src/device.rs` | `GpuRenderer` (`frame::Renderer`): the shader interface (head of the file), upload, pipelines, the draw in three's order (background first, opaque, transmissive, transparent; a transparent double-sided material in two passes), MSAA 4 and resolve, the three targets, read-back, `render_range`, the lit programs' group 3 (`LIGHTS_PRELUDE`, `light_records`) |
| `src/from_trace.rs` | a capture's first dump as a `DrawList` (+ `Extra`: what frame.rs cannot hold, counted) |
| `src/order.rs` | `lists`: visible, layer, frustum culling by bounding sphere, clip-space z, painter sorts; three's matrix helpers (invert, determinant, normal matrix, projection) |
| `src/unlit.rs` | WGSL of the depth pass, MeshNormalMaterial, MeshBasicMaterial / LineBasicMaterial, SpriteMaterial, LineMaterial (screen-space width), PointsMaterial (one pixel); `draw_of` |
| `src/output.rs` | tone curves (CPU and WGSL), sRGB transfer, fog, `finish_output` (three's fragment tail) |
| `src/background.rs` | clear, planeMesh / boxMesh draws, the equirectangular sky into a cube of the image's height |
| `src/passes.rs` | render-passes.js (ramp, file names, cover, veils) and depth-plate.js (`DepthPlate`, `DepthSoftener`, `depth_still`, `surveyed_depth_plate`, `depth_range_over_frames`) |
| `src/capture.rs` | `normalize_frame_range` (the JS words), `capture_fog`, `capture_layers`, `capture_target`, `flip_rows`, `RawSink` |
| `src/overlay.rs` | overlays tessellated in pixels and blended over the read-back |
| `src/pick.rs` | the raycaster's pick on the CPU (nearest triangle, sidedness), `encode` / `decode` of an id pair |
| `tests/picture-core.rs` | the lane on its own draw list (colour, normal, depth plate, range, pick, overlay, the lit interface) and, with the corpus, the pass times |

## Measures (2026-12-08, Mac, Metal, Apple M4 Pro; corpus `024d/corpus/picture`, JS run `js-mac-b`)

| measure | result |
|---|---|
| module checks against JS outputs (`tests/traces.rs`) | passes 41 of 41 (render-passes.js calls), capture 7 of 7 (offscreen-export.js calls), from_trace 924 of 924 (items and vertex counts against the dumps' drawn nodes), order 912 of 924 (projection against the dumps' matrix, below), device 132 of 132 (view matrix against the dumps' `matrixWorldInverse`), background 188 of 188 (the dumps' background carried) |
| self checks, no JS output compared | output 9 of 9 (tone curves and sRGB against hand values of the GLSL formulas), unlit 8 of 8 (programs compile, fat-line quad shape), overlay 85 of 85 (the capture camera's layers exclude the gizmo layer; one line tessellates), pick 41 of 41 (a ray through a camera-facing triangle's centre hits something). The pictures measure these paths only as far as the pass frames draw them |
| pass frames (`pass-*`, picture pass line) | 225 of 234: normal 117 of 117, depth 108 of 117; median mean d 0.006 (drawn in GL's row order, below) |
| pass frames of a wider corpus (`024d/corpus/picture-core-wide`: the 159 documents planned without passes, one frame each) | 313 of 318: normal 159 of 159, depth 154 of 159; median mean d 0.006 |
| floor (the JS page, Mac against the box, same frames) | 234 of 234, median mean d 0.027, smallest share within 8 0.998; wider corpus 316 of 316 (2 box frames missing), median mean d 0.028 |
| on the box (cargo 1.96, Vulkan, RTX 3070) | builds, lane test 4 of 4; pass frames drawn there against the JS page on the box: 225 of 234 (the same 9 effect frames) |
| the other 690 captures | not drawn, refused with the cause: 594 (toon and plain) carry the finish look as a screen pass (`stage-finish.js`, picture-finish's `finish_pass`), 96 (off) need the lit program (picture-surface's `lit::WGSL`) |

The 14 pass frames that differ (9 of the corpus, 5 of the wider one) are all depth frames of documents with effect
meshes (`userData.ownDepth`: their own ShaderMaterial draws its distance in the depth plate; that program is
picture-finish's `effect_meshes::WGSL`, so the device skips it and names it in `GpuRenderer::skipped`).

Drawn top row first (wgpu's own clip y), 3 depth frames of a glass house (`a2ca7b4098b62c22`) and 7 normal frames of
wire meshes of the wider corpus fell below the line, and the median mean d was 0.055: edges and geometry thinner than
a pixel took other samples than WebGL's, which draws bottom row first. The device now draws in GL's row order
(device.rs head) and those 10 pass. The JS on two machines agrees on the same frames (floor), so the row order, not
the GPU, made the difference.

The order check's 12: every `off-f0` capture whose first scene draw is the viewport's occlusion draw (1438 x 892, a
camera view offset), not the capture's; frame.rs has no view offset. The record holds no camera of the capture's own
draw for these, so a later draw of them from the record would show the viewport's view.

## Ported as it is

- `depthGrey` and `greyDistance` treat the curve "ratio" as "linear" (only the shader knows "ratio").
- `halfFloats` reads exponent 31 (infinity, NaN) as 0; the plate counts every 16th pixel (`i += 64` over RGBA).
- The plate is made in GL row order (bottom row first): its sampling grid starts two pixels from the bottom, so the
  device flips the read-back up, makes the plate, flips it down (the page's `bufferToPng` flip).
- Stores into a `Uint8ClampedArray` round halves to even (`passes::u8_clamped`); the plate keeps Float32Array storage
  (f32) and JS arithmetic (f64) as the JS does.
- `normalizeFrameRange` rounds before it checks, so -0.4..3 is 0..3; the refusal names the rounded range.
- The normal pass of a geometry with no normals (lines, the edges of the block figure) normalises a zero vector: the
  pixel is black, as in the page.
- The pass's override material is single-sided: back faces of double-sided materials are culled in both passes.
- In the normal pass effect meshes keep `allowOverride` and are drawn with the normal material, although
  render-passes.js says they stay out of the normal plate.
- An equirectangular sky is resampled into an 8-bit sRGB cube of its height and sampled again (two quantisations).
- A clear colour on the canvas-like target is encoded with three's `LinearToSRGB` (exponent 0.41666).
- A see-through mesh is veiled whole in the depth pass: one material (the pass material at the cover of its most solid
  material) replaces its material list, so a mesh of several materials is drawn once, without its groups; lines and
  points are not veiled.
- The lights of a lit program follow three's order: shadow-casting lights first (stable sort), then by kind.

## Not ported, or not measured

| what | why |
|---|---|
| the WebCodecs encoder and the mp4 muxer | PORT-FULL.md: frames go raw (`RawSink`) to an outside encoder |
| the depth still of a renderer without half-float read-back (`depthStill`'s first branch) | this renderer reads half floats; the functions it uses are ported (`depth_range_from_counts`, `DepthSoftener`) |
| LineMaterial `worldUnits` and dashes; points wider than one pixel; mipmaps (drawn with linear filtering) | no capture of the corpus draws one (survey of every third capture: no Line2, no Points); the device names them in `skipped` |
| MeshMatcapMaterial and the lit kinds | lit kinds are picture-surface's `lit::WGSL` (the device errs with that cause until it lands); matcap appears in no capture |
| text and image overlays | the view group hands them over as fills or pictures |
| skinning, morph targets | no drawn node of the corpus is skinned; a skinned node is drawn at its bind pose and noted |
| the transmission pre-pass | it draws into its own target for the transmission lookup (picture-surface) |

## Interface needs (frame.rs is not changed here)

| need | JS that needs it | carried meanwhile |
|---|---|---|
| a camera view offset, or the projection matrix | `stage-capture.jsx` (`cam.view`), the viewport's draws | dropped, noted |
| a material's `visible` | three skips it in projectObject | program `three:hidden` |
| `allowOverride` | render-passes.js veils, effect meshes | `Param::Bool(false)` on a program |
| instanced meshes (matrices, colours, per-instance attributes) | scatter, effects | one item per instance; colours and attributes dropped, noted |
| group render order, object id, material id | painterSortStable | material order by three id; item index for ties; group order dropped, noted |
| a material array of one (groups drawn) apart from one material (drawn whole) | projectObject | an item with one material is drawn whole |
| the renderer's clear colour and alpha; `backgroundIntensity`, blurriness, rotation | WebGLBackground | `Extra` |
| cube textures, float textures | `scene.environment`, a cube sky, HDR | float clamped into RGBA8; a cube background dropped, noted |
| texture centre, sprite centre and rotation, vertex colour alpha | three Texture, Sprite | dropped, noted |
| `frustumCulled` per item; `depthFunc`; blending subtractive and custom | three Object3D, Material | every item culled; LessEqual; normal blending, noted |
| which target a colour draw goes into (canvas-like, plain sRGB for a finish) | stage-capture.jsx | `Output::Color` is the canvas-like target; a list with screen passes waits for picture-finish |
| `LineMaterial`, `PointsMaterial` as kinds | Line2, Points | programs `LineMaterial`, `PointsMaterial` |
| a material's authored opacity apart from the drawn one (Pose mode's fade) | render-passes.js `authoredOpacity` (pose-fade.js) | the drawn opacity |
| an item's `beautyOnly` (glow halos hidden from a pass) and `ownDepth` (effects drawing their own distance) | render-passes.js | a dump has them applied already; a producer's list hides them itself |

## Calls across lanes (kept)

`device::GpuRenderer` (`frame::Renderer`; `lit_source` lets a lane draw with its own lit WGSL before it lands in
`lit::WGSL`), `from_trace::draw_list`, `order::lists`, `output::{tone_map, srgb_encode, WGSL}`,
`capture::{normalize_frame_range, RawSink}`. Retyped (only this lane calls them): `overlay::tessellate` takes the camera,
`capture::capture_fog_of` beside `capture_fog`, `unlit::draw_of` takes whether the lit program is ready.

## Code made for one case (rule numbers)

None added. Ported as the JS has it: `CAPTURE_FOG_NEAR` / `FAR` of the room scale and the large scale (data), the depth
plate's constants (`TONE_BY_SURFACE`, `RELIEF`, `RELIEF_REACH`, `RELIEF_SPAN`, `STEP`, `CLIP`, chosen by eye in the
page: rule 0 decided them, ported as data), `GLASS_PANE_OPACITY` (material-presets.js).
