# Shapes: the remaining rows (figures, props, the command line)

The "shapes" rows of the delete list that are neither the solid shape, the drawn-shape measures nor the imported
assets: 21 files. For each, what it does, who imports it, the kernel part that gives the same answer, and that
answer's measure. The JS is the specification; nothing here adds behaviour.

## Changed: `src/scene-objects.js` no longer imports the 3D library

`scene-objects.js` (the object records and their edits; 122 importers: the page, the agent's tools, the MCP server)
used the library's `Euler` and `Quaternion` for four things: the orientation of a record, the turn between two
orientations (`rigidMotionBetween`), a child's new orientation under a turning parent (`updateSceneObject`) and the
screen ring (`screenRotatePatch`). These now come from `src/euler-xyz.js`, which does the library's arithmetic
operation for operation (`setFromEuler` XYZ, `multiplyQuaternions`, `invert` of a unit quaternion,
`setFromAxisAngle`, `setFromQuaternion` XYZ through `Matrix4.compose`). One listed change: the `quaternion` that
`rigidMotionBetween` returns is a plain `{ x, y, z, w }` instead of the library's class; its only readers
(`updateSceneObject`, `domains/objects.js`) read the four numbers.

Measure (cases from the 13,856 object records of the motion corpus and the 87 saved screen projects, each scene also
grouped under its first object and nested two deep, since saved scenes rarely group):

| answer | cases | JS with the library vs JS without | JS vs kernel (`cc-view` `scene_objects.rs`, `object_patch.rs`) |
|---|---|---|---|
| `rigidMotionBetween` + `carryPointByMotion` (3 points) | 13,856 | byte-identical | 13,737 same; 119 differ by one unit in the last place in the turn's quaternion or matrix, never in a carried point or the yaw |
| `screenRotatePatch` (6 axes, 5 angles, snaps 5 and 0) | 69,285 | byte-identical | 69,285 same |
| `updateSceneObject` (6 patches x 8 objects x 3 groupings) | 10,980 | byte-identical | 10,980 same |

The 119: the JS was recorded with the box's x86 build of the JS engine; `cc_doc::math` follows the engine's build
that fuses multiply-adds (see its notes). They show in no record value. Measured: with `Math.sin`, `cos`, `asin` and
`atan2` answered from the kernel's values for the same arguments (117 of the 25,856 arguments differ on that
machine), the JS and the kernel agree on all 94,121 cases.

Widened at the ends of the ranges (a generator: all 3,375 triples of 15 edge angles, among them 0, -0, +-90, the XYZ
gimbal edge at rot +-90 and just off it, +-180, 270, 360, 720, 1e-9; 40,500 turns, 118,125 screen-ring cases, 6,750
group edits): JS with the library vs JS without, 165,375 of 165,375 byte-identical. JS vs kernel: 151,445 the same;
the 13,930 others (13,298 in the turn's quaternion or matrix by at most 2e-15, 1 carried point by 1e-9, 631 group
edits whose child's rot differs by at most 2e-5 degrees, 89.99999 against 90.00001, next to the gimbal edge) all go when the four functions are answered from the kernel's values for the
same arguments (139 of 100,772 arguments differ): 165,375 of 165,375 the same.

Run: `native/kernel/crates/cc-view/examples/scene_turns.rs` answers a case file; the case maker, the JS runner and
the comparison are the lane's notes tools (`so-cases.mjs`, `so-run.mjs`, `so-compare.py`).

After the change the static import closure of `bin/cozyclay.mjs` held one file that imported the library,
`src/scene-fbx.js` (an imported-asset row), reached through `src/scene-mesh.js`'s `parseFbxBounds`. That row is
ported since (the viewport module's `model.bounds`, cc-shape `fbx.rs`) and the file is deleted: the command line and
the MCP server load none of the library.

## The other 20 rows: drawn by the kernel already; JS kept only for the picture rig, Pose thumbnails and tools

| file | what it does | imported by (page chain) | kernel part | measure, cases the same |
|---|---|---|---|---|
| `lowvis/looks/{block,box,capsule,cube,loft,mannequin,parts,slab,stick}.js` | the 17-joint figure looks as library meshes | `looks/index.js` <- `rig-model.js` <- `pose-thumbs.js` <- `posestudio.jsx`; `studio/skin.jsx` (rig); viewer; `tools/lowvis/cube-*`; tests | `cc-gpu` `looks.rs`, `look_*.rs` | traces: looks 54/54, look_parts 54/54, look_block 6/6, look_box 6/6, look_capsule 6/6, look_cube 6/6, look_loft 12/12, look_mannequin 12/12, look_slab 12/12, look_stick 6/6, look_solids 12/12, skin_pose 1,365/1,365, rig 1,365/1,365 |
| `proxy-figure-parts.js`, `proxy-figure.jsx` | the box person | `App.jsx` (rig export retry), `stage-characters.jsx` | `cc-gpu` `characters.rs`, `cc-view` `scene/proxy_figure*.rs` | traces: characters 171/171 |
| `stage-characters.jsx` | a cast row's figure in the rig | `app-stage.jsx` re-export <- `App.jsx` (rig) | `cc-view` `scene/stage_characters.rs` | pictures (stills) |
| `props.jsx`, `shared-sculpt.js` | objects in the rig; one built sculpt per recipe, tinted per object | `App.jsx` (rig), `props.jsx` | `cc-view` `scene/props.rs`; `cc-gpu` (tint) | pictures (stills); part_colours 14/14 |
| `sculpt-geometry.js` | the library meshes of a recipe (its shapes from `cc-shape`) | `shared-sculpt.js` (rig), `solid-shape.js` (solid lane), tests | `cc-shape` + `cc-view` props | pictures (stills) |
| `effects/effect-meshes.js` | the effect particle meshes | `EffectsLayer.jsx` <- `props.jsx` (rig) | `cc-gpu` `effect_meshes.rs`, `effects.rs` | traces: effect_meshes 147/147, effects 217/217 |
| `lowvis/viewer/{main,scene}.js` | the development page `/lowvis/` (clips in looks, panels) | `lowvis/index.html`, `tools/lowvis/record*.mjs` | not ported (see below) | none |
| `sculpt-pick.js` | Sculpt mode's part tree and Escape owner | `use-sculpt-mode.js` | `cc-view` handles | imports nothing of the library |

None of these 20 is in the command line's closure. In the page, every one is reached only through the hidden picture
rig in `App.jsx` (`SetProps`, `PlaybackCharacter`, `LowvisSkin`, `placeProxyFigure`) or through Pose mode's
thumbnails (`pose-thumbs.js` -> `rig-model.js` -> `looks/index.js`). They go when those importers go.

Not ported: the `/lowvis/` viewer page. It draws a clip's figures in a chosen look in a grid of panels for
development; it is not in the package (`package.json` files list) and no page, command or tool of the Studio reaches
it. Its clip bounds are already three-free (`lowvis/studio/clip-load.js`).
