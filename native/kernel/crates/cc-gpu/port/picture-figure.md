# Lane picture-figure: figures and text

Group picture (`PORT-PICTURE.md`). The JS original is the specification; nothing is improved on the way.

## What is ported, and where

| file | JS original |
|---|---|
| `src/looks.rs` | `src/lowvis/looks/index.js` (LOOKS, sizedLook), `rig17.js` (REST, TIPS, SOURCE_REST_QUAT, qRotate); three r187 Vector3, Quaternion, Matrix4 (compose, invert, decompose), Color (sRGB to linear), Object3D graph and traverse, BufferGeometry (translate, applyQuaternion, applyMatrix4, computeVertexNormals, setFromPoints), Box, Sphere, Cylinder, Cone, Capsule and Edges geometries, the three material kinds the looks make (every other property three's default) |
| `src/look_parts.rs` | `parts.js` (createJointRig, attach, span, PARTS, KNUCKLES, clayMaterial, accentColor) |
| `src/look_solids.rs` | three `ConvexHull.js` (quickhull step for step), `ConvexGeometry.js`, `parts.js` solidsOf, `solids.js` solidOf |
| `src/look_block.rs` | `block.js`, `block-shapes.js` (MAN), mitten and fist |
| `src/look_box.rs`, `look_capsule.rs`, `look_stick.rs`, `look_slab.rs`, `look_cube.rs` | the looks of the same names (slab-core is slab without the arms) |
| `src/look_loft.rs`, `look_mannequin.rs` | `loft.js`, `mannequin.js`, `mannequin-shapes.js` (MAN, WOMAN), the geometry cache per table |
| `src/skin_pose.rs` | `studio/skin-pose.js` (jointBones, fingerBones, handsClosed, followBones), `studio/skin.jsx`, `poses.js` normalizeBoneName |
| `src/rig.rs` | `rig-model.js` bonesOf and the Skeleton's bind inverses, from `src/motion3/rigs/{x,y}-bot-tpose.json` (no new crate: cc-doc's JSON) |
| `src/part_colours.rs` | `part-colours.js` (PART_COLOURS, paletteViolations, partForBone; applyPartColours' colour of a bone) |
| `src/characters.rs` | `proxy-figure-parts.js`, `proxy-figure-shape.js` boxPersonBox, `proxy-figure.jsx`, `stage-characters.jsx` (rig clay tints), `stage-startup-defaults.js` default cast colours |
| `src/text.rs` | `text/text-record.js`, `text/text-object.jsx`, `auto-flat.js`; three Curve/Path/Shape/ShapePath.toShapes, ShapeUtils and earcut 3.0.2 (ISC), ShapeGeometry, ExtrudeGeometry (no bevel, no path), TextGeometry, FontLoader's Font.generateShapes over `src/text/fonts/helvetiker-bold.typeface.json`, PlaneGeometry |

Producers (`fragment::Fragment`): `looks::look`, `skin_pose::follow_bones`, `characters::proxy_figure`, `text::text_object`.

## Measure

`CC_PICTURE_CORPUS=$C CC_PICTURE_JS=$C/js-mac-b cargo test -j 2 -p cc-gpu --test traces -- --exact <module> --nocapture`
with `C=notes/024d/corpus/picture`. Results (Mac, 2026-12-08):

| module | cases | same | differ |
|---|---|---|---|
| looks (and look_* through it) | 54 | 54 | 0 |
| skin_pose | 1,365 | 1,365 | 0 |
| rig | 1,365 | 1,365 | 0 |
| part_colours | 14 | 14 | 0 |
| characters | 171 | 171 | 0 |
| text | 81 | 72 | 9: flat lettering (Not ported, below) |

`tests/picture-figure.rs`: negative controls (another look and a moved vertex are seen), JS toFixed, the build time,
and the lettering sheets (`CC_FIGURE_SHEETS=<dir>`).

How the dump checks read the page's state that is not this lane's:
- skin_pose: under a finish look (toon, plain) stage-finish.js hides the set's own lines for the colour draw; the dump
  is that draw, so lines are expected hidden there, except a hand shape's lines, which setPose (run inside the draw by
  followBones) shows again.
- characters: the posture at a frame is the placement's (root-path.js, view group). The body is checked for the
  saved posture, and where the frame draws another, for that one of the three boxes (the case label says so).
- text: a glowing object's emissive is object-glow.js's (picture-surface lane) and is not compared; alphaTest is not
  in the recorded material (a getter) and is compared only where present.

## Not ported

- Flat lettering as the browser draws it (text engine, system fonts). `text::flat_lettering` draws it from the bundled
  typeface's outlines (white on clear, no antialiasing); every frame with flat lettering differs (9 cases, one
  document): against the page's canvas 72.8 to 83.2 % of pixels within 8, mean 40.7 to 67.5. alphaToCoverage has no
  field in `frame::MaterialBase`.
- The rig's skinned meshes (rig-model.js drawnParts, cut, skinned): no launch draws them (PORT-PICTURE.md).
- `drawn-solids.js` / `solids.js` LOOK_SOLIDS data (the inside measure's solids, read by the told group): solidOf is
  ported, the kept corner tables are not embedded; not measured.
- applyPartColours on a mesh (part colours of the rig's skinned meshes): the colour per bone is ported, the meshes are
  not (above).
- Named CSS colours as tints (no corpus tint uses one): refused with a reason.

## Ported as it is (JS behaviours that look like bugs)

- In a toon or plain frame the open-hand (or fist) edge lines of the block and cube looks are drawn in the colour
  pass: the finish hides the set's lines, then followBones' setPose, run inside the same render, sets the hand shapes'
  visibility again (seen in the toon dumps of the block and cube looks).
- ExtrudeGeometry: with no hole the contour and the vertex list are one array, so triangulateShape's removal of a
  repeated end point would shorten the list after its length was taken (guarded in practice by mergeOverlappingPoints).
- `normalizeText`: a `size` of null clamps to the minimum (JS `Number(null)` is 0), not the default.
- skin-pose.js handsClosed reads the finger bone's local quaternion against the x-bot bind turn whatever the rig.

## Code made for one case (named by rule; ported as it is)

- `cube.js` CUBE_SHAPE and `figure.js` BODY.cube (0.943): the cube look shaped to the owner's body (rules 1, 2).
- `slab-core`: only for one comparison video (rules 1, 2).
- `part-colours.js` PART_COLOURS with one rig's bone names (`mixamorig*`) (rule 1).
- `block-shapes.js` MAN and `mannequin-shapes.js` MAN, WOMAN: tables tuned by eye (rule 2).

## Interface needs

- `frame::MaterialBase` has no alphaToCoverage (flat lettering).
- A look's world matrices are f64 in the JS; `frame::Item::transform` is f32.
