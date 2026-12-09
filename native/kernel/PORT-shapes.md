# Porting the object shape maker to Rust: crate cc-shape

Group shape of `PORT-FULL.md`. The JS original (`src/sculpt*`, three.js r187 for the geometry it calls, the solid
library for the cuts) is the specification. Nothing is improved on the way; what looks like a bug is ported and
listed under "Ported as it is".

## What calls what (JS)

```text
object tool / kernel host                                       page (stays JS)
  recipe-partial ── recipe ── recipe-read                        sculpt-mode, sculpt-run(+run-text),
      │               ├── shapes ── shapes-curved ── curve       sculpt-blueprint, sculpt-shelf(+file),
      │               │        ├── shapes-loft-convex ── loft-rings   sculpt-sketch-state, *.jsx
      │               │        └── scatter-shape                 view group: sculpt-pick, sculpt-part-edit
      │               ├── part-fields ── cutters, surface-fields, repeat ── matrix, noise
      │               └── expandSculptParts ── matrix
  report ── recipe, repeat, matrix, shapes, cutters       refusal-path, shape-examples
  compare ── recipe, shapes(samples), repeat, matrix ── views

buildSculptGroup (geometry.js)
  ├── expandSculptParts                                    (recipe)
  ├── sculptPartGeometry = BUILDERS[shape] then detail
  │     blob/box/cylinder/torus/frame (three generators), lathe/tube/extrude (geometry-shapes ── shapes-curved),
  │     loft/convex (geometry-loft-convex ── loft-rings, shapes-loft-convex, three Loft/Convex)
  │     detail ── noise
  ├── cutSculptGeometry (csg) ── solid library: merge, boolean, getMesh
  ├── scatterMesh (scatter ── scatter-items ── noise)       applySculptColours (colours ── noise)
  └── repeatSculptGeometry ── repeat, mergeGeometries      lookMaterial (picture group)
thumb: sculptThumbCamera ── the group's box
```

## What is ported and what is not

Ported (4,079 of the 5,184 `.js` lines): every module above the line "page", the camera of `sculpt-thumb.js`, and
the three.js code the shape maker calls (geometry generators, `BufferGeometry` operations, `Matrix4`, `Quaternion`,
`Color`, `ConvexHull`, `LoftGeometry`, the ear cutting `ShapeUtils` uses).

Not ported (1,105 lines), with the reason:

| JS | lines | why |
|---|---|---|
| `sculpt-mode.js` | 173 | page state of the sculpt mode: model choice in localStorage, the agent client, framing of the page's camera; a panel's code (PORT-FULL: panels stay) |
| `sculpt-run.js`, `sculpt-run-text.js` | 316, 51 | the page's sculpt-from-image agent session (its turns and their text); chat panel code |
| `sculpt-blueprint.js` | 121 | the image-model request and canvas cropping of a blueprint sheet; page image work |
| `sculpt-shelf.js`, `sculpt-shelf-file.js` | 108, 92 | the card shelf in the page's IndexedDB and its file format |
| `sculpt-sketch-state.js` | 76 | the live preview state the page's agent client feeds |
| `sculpt-part-edit.js`, `sculpt-pick.js` | 115, 53 | viewport part picking and gizmo edits: group view (`PORT-FULL.md` lists `sculpt-pick.js` there) |
| `sculpt-*.jsx` (682 lines, not in the 5,184) | | React; the part gizmo, outline and stage go to group view |
| `renderSculptThumb`, `disposeSculptGroup` | | drawing and freeing GPU memory: the picture group's renderer draws the card from a draw list |

## The crate

`crates/cc-shape`, one file per JS module, dependencies `cc-doc` (ordered JSON, JS number text) and `libm`. The
map wrote and proved the shared base; every other file is a typed stub (`todo!("<lane>: ...")`) of its lane.

Shared types (the map's; a lane changes none of them):

| type | file | what |
|---|---|---|
| `Json` = `cc_doc::Value` | `lib.rs` | a recipe, a part, an answer object, in the JS's key order. A part of `expand_sculpt_parts` carries its `matrix` field (16 numbers) |
| `Geometry`, `Attribute`, `Group`, `Box3`, `Mat4` | `buffer.rs` | a three.js `BufferGeometry` (attributes in set order, float32 values, u32 index, groups, draw range) and `Matrix4.elements` (f64, column-major) |
| `apply_matrix4`, `scale`, `translate`, `compute_vertex_normals`, `to_non_indexed`, `bounding_box`, `merge_geometries`, `mat4_multiply`, `mat4_premultiply`, `mat4_invert`, `normal_matrix` | `buffer.rs` | the three.js operations more than one lane calls, line for line, float32 stores where the JS stores |
| `compose_matrix`, `multiply`, `apply_matrix`, `invert_rigid`, `reflect_x`, `identity` | `matrix.rs` | `src/sculpt-matrix.js` |
| `part_seed`, `Seed`, `SeededRandom`, `fbm3`, `is_mirror_copy`, `SCULPT_MIRROR_SUFFIX` | `noise.rs` | `src/sculpt-noise.js` |
| `Tv`, `read_case`, `case_ids`, `CaseWriter`, `oracle_dir` | `oracle.rs` | the oracle's case files, read and written |
| warnings | everywhere | a function that `console.warn`s in the JS takes `warn: &mut Vec<String>` and pushes the same line |

The boundaries between lanes (signatures fixed by the map, bodies by the owner):

| function | owner | called by |
|---|---|---|
| `recipe::expand_sculpt_parts(&Json) -> Vec<Json>` | shapes-recipe | group (surface), runner |
| `repeat::repeat_copies(&Json) -> Vec<Mat4>` | shapes-recipe | group (surface) |
| `shapes_curved::{lathe_rows, tube_centre, tube_radii}` | shapes-recipe | `part_geometry::build_raw` (solids) |
| `loft_rings::loft_rings(&Json) -> LoftRings`, `shapes_loft_convex::convex_points` | shapes-recipe | `geometry_loft_convex` (cut) |
| `part_geometry::sculpt_part_geometry(&Json) -> Result<Geometry, String>` | shapes-solids | group (surface), the csg `build` |
| `detail::apply_sculpt_detail(Geometry, &Json) -> Geometry` | shapes-surface | `sculpt_part_geometry` (solids) |
| `geometry_loft_convex::{loft_geometry_with, convex_geometry_with}` | shapes-cut | `build_raw` (solids) |
| `csg::cut_sculpt_geometry(Geometry, &Json, &[Json], build, warn) -> Geometry` | shapes-cut | group (surface) |
| `group::build_sculpt_group_with(&[Json], &GroupSteps, warn)`, `run::run_case` | shapes-surface | the runner `shape-oracle` |

Each lane's tests feed these from the JS traces (a `*_with` function takes the other lane's answer as an argument,
`GroupSteps` takes the steps as closures), so no lane waits for another; the whole runner joins them after merge.

## The oracle (`tools/oracle/shapes/`)

| file | does |
|---|---|
| `cases.mjs` | the case lists from the extracted corpora: `cases-objects.jsonl` (13,856 stored recipes with their stored box), `cases-calls.jsonl` (4,768 recipes and edit lists as the object tool received them, refusals included, extracted from recorded sessions with no request text), `cases-csg.jsonl` (2,943 recipes with op parts: 613 saved, 635 + 295 generated pairs, 1,000 + 400 random). Marks the traced cases: one in 128 by an id hash, plus every case bringing a feature (shape, op per shape, detail, gradient, repeat, mirror, smooth, facets, closed, holes, taper, roundness, scatter item and spread, material, edits) that fewer than 8 traced cases had |
| `oracle.mjs` | runs the JS ORIGINAL of a tree over a case list (shards); per case: normalize and keeping (or patch and keeping), refusal path and example of the answer and of every skipped part, bounds, standing box (and the stored box), build report (default limit and 120), surface report, expanded parts, `buildSculptGroup` meshes (name, kind, transform, shadows, vertexColors, solidSteps, geometry, instances), console.warn lines, thumbnail box and camera. A traced case has full arrays and per-module traces: per drawn part the point functions, the geometry before detail (`raw`), after detail, each solid step's tools and answer and warnings, gradient colours, scatter instances, repeat copies; four views' silhouettes; a reference compare against a picture drawn from the next case's silhouette (generated input: no picture was recorded). An untraced case has a digest per geometry instead of its arrays |
| `base.mjs` | traces of the shared base (`matrix`, `noise`, three.js operations) on generated inputs |
| `mesh.mjs` | digests and solid measures (volume, area, bounds, closed, pieces, farthest vertex from the other surface) |
| `compare.mjs` | two outputs case by case by the pass line below; exits 1 on any difference |

Corpus: a folder outside the repository, `C` below (its path is in each lane's brief).

| set | cases | refused whole | some parts left out | traced | meshes | meshes with solid steps | scatter meshes |
|---|---|---|---|---|---|---|---|
| objects | 13,856 (+ `scatter-items`) | 0 | 0 | 494 | 95,776 | 839 | 1,767 |
| calls | 4,768 | 101 | 283 | 452 | 36,091 | 555 | 95 |
| csg | 2,943 | 4 | 11 | 602 | 6,972 | 3,007 | 16 |

Traced parts: objects 4,090, calls 3,699, csg 2,586 (every shape kind at least 66 times in objects and in calls; scatter 16 times in csg); traced solid steps
70 + 76 + 611. The JS output (`$C/js-a`, 8.0 GB) took about 6 minutes on the Mac in 9 processes.

Proof on the JS against itself (Mac, 2026-12-08): two runs (`js-a`, `js-b`) are byte-identical (`diff -r`), and
`compare.mjs` finds every case the same: objects 13,857 / 13,857, calls 4,769 / 4,769, csg 2,944 / 2,944, base
3 / 3. Not measured: the JS on the box against the JS on the Mac (the cross-machine floor).

## The pass line ("the same")

`compare.mjs` and `tests/support/mod.rs` hold the same meaning:

1. Every case of the JS is in the Rust output and no other; objects have the same keys, arrays the same length.
2. Text (report lines, refusals, refusal paths and examples, warnings, ids), booleans and null: exactly.
3. Numbers: `|a - b| <= 1e-5 * max(1, |a|, |b|)`, NaN only with NaN; typed arrays item by item.
4. A geometry no solid step acted on: the same attributes in the same order and item sizes, the same index,
   groups and draw range, every value by 3. Against an untraced JS case (a digest): the digest of the Rust arrays,
   counts exactly, min and max by 3, sums within `1e-5 * max(1, |a|, |b|, count * largest |value|)`.
5. A geometry solid steps acted on (triangles are free): the same attribute names and sizes, the same closed state
   and piece count, volume and area within 1e-5 relative, bounds within 1e-5 of the diagonal, and every vertex
   of each within 1e-4 of the diagonal from the other's surface (compare.mjs; the Rust test checks the rest).

## The solid kernel (decided by a measured trial)

Candidates, pure Rust, looked up on 2026-12-08: `boolmesh` 0.2.3 (MPL-2.0: not a permitted licence, not tried);
`csgrs` 0.20.1 (MIT, a BSP-tree boolean that does not give the solid library's closed meshes and pulls crates
outside the list: not tried); `manifold-rust` 0.19.6 (Apache-2.0, a port of the same solid library the JS runs,
its version 3.5.4; the JS runs 3.5.5): tried. Code of our own was not tried: it could not give the library's
triangles, and the tried port did.

Trial (a scratch crate outside the repository): every traced
solid step's inputs as the JS hands them to the library (the part's geometry and each tool moved into its frame,
float32, with the same vertex properties), run through `manifold-rust` 0.19.6 (merge, boolean in recipe order, the
same skip rules), judged against the JS's answer by the solid pass line:

| traced solid parts | pass | same vertex and triangle counts as the JS | differ |
|---|---|---|---|
| csg 611 | 602 | 568 | 9: 1 needs the seam split the JS falls back to (`splitAtSeams`, not in the trial); 8 with surface distance <= 1.4e-8 of the diagonal but area off by up to 5.4e-3 and volume by up to 9.7e-4 relative (a few triangles more or fewer: 3,948 against 3,950) |
| objects 70 | 70 | 70 | 0 |
| calls 76 | 76 | 76 | 0 |

The release build ran the 611 csg parts in 12.8 s on the Mac, one thread, and checks for `wasm32-unknown-unknown`.

**Choice: the boolean subset of `manifold-rust` 0.19.6 (Apache-2.0), taken in as source under
`crates/cc-shape/src/solid/`, not as a dependency.** As a dependency it brings `clipper2-rust` 1.0.3 (BSL-1.0, not
in the permitted list; used only by its 2D cross-sections) and `dashu-int` / `dashu-ratio` 0.5.1 (MIT OR
Apache-2.0; used only by its second, "robust" engine); the shape maker uses neither. The subset is about 14,700
lines (`boolean3*`, `boolean_result*`, `collider`, `sort`, `disjoint_sets`, `edge_op*`, `face_op*`, `polygon*`,
`impl_mesh`, `manifold*` for `from_mesh_gl` / `boolean` / `get_mesh_gl` / `status` / `is_empty`, `types*`,
`linalg`, `math`), its `parallel` feature off. The 8 near misses are the lane's to explain (3.5.4 against 3.5.5
first) and, where they stay, list with their cause.

## Lanes

No lane waits for another (each tests against the JS traces); the whole runner (`shape-oracle` over the three
sets with `compare.mjs`) can only pass after the four merge, and is run where they join.

| node | JS (lines) | write scope | depends on |
|---|---|---|---|
| shapes-recipe | `sculpt-recipe-read.js` 89, `sculpt-recipe.js` 325, `sculpt-recipe-partial.js` 95, `sculpt-shapes.js` 138, `sculpt-shapes-curved.js` 223, `sculpt-shapes-loft-convex.js` 218, `sculpt-loft-rings.js` 225, `sculpt-curve.js` 123, `sculpt-scatter-shape.js` 58, `sculpt-surface-fields.js` 65, `sculpt-part-fields.js` 29, `sculpt-cutters.js` 48, `sculpt-repeat.js` 119, `sculpt-refusal-path.js` 21, `sculpt-shape-examples.js` 32, `sculpt-report.js` 231, `sculpt-compare.js` 348, `sculpt-views.js` 75 (2,462) | `crates/cc-shape/src/{recipe_read,recipe,recipe_partial,shapes,shapes_curved,shapes_loft_convex,loft_rings,curve,scatter_shape,surface_fields,part_fields,cutters,repeat,refusal_path,shape_examples,report,compare,views}.rs`, `crates/cc-shape/tests/recipe.rs` | - |
| shapes-solids | `sculpt-geometry.js` builders 115, `sculpt-geometry-shapes.js` 250; three.js `SphereGeometry` 180, `BoxGeometry` 219, `RoundedBoxGeometry` 216, `CylinderGeometry` 333, `TorusGeometry` 161, `ExtrudeGeometry` 910 with the `Shape`/`Path`/`CurvePath`/`LineCurve` parts it uses, `ShapeUtils` 114, the ear cutting it bundles (about 680) | `crates/cc-shape/src/{part_geometry,geometry_shapes,three_sphere,three_box,three_cylinder,three_torus,three_extrude,earcut}.rs`, `crates/cc-shape/tests/solids.rs` | - |
| shapes-surface | `sculpt-geometry.js` assembly 66, `sculpt-detail.js` 207, `sculpt-colours.js` 65, `sculpt-scatter.js` 124, `sculpt-scatter-items.js` 183, `sculpt-thumb.js` camera 72; three.js `Color` with its sRGB transfer, `Quaternion`, `Matrix4.compose`/`decompose`, `PolyhedronGeometry` 348, `IcosahedronGeometry` 75; the case runner (`oracle.mjs` `runCase`) | `crates/cc-shape/src/{detail,colours,scatter,scatter_items,group,thumb,three_color,three_quaternion,three_polyhedron,run}.rs`, `crates/cc-shape/src/bin/shape-oracle.rs`, `crates/cc-shape/tests/surface.rs` | - |
| shapes-cut | `sculpt-csg.js` 288, `sculpt-geometry-loft-convex.js` 100; three.js `LoftGeometry` 355, `ConvexGeometry` 72, `ConvexHull` 1,695; the solid kernel subset above (about 14,700 Rust lines taken in) | `crates/cc-shape/src/{csg,geometry_loft_convex,three_loft,three_convex}.rs`, `crates/cc-shape/src/solid/**`, `crates/cc-shape/tests/cut.rs` | - |

Measure (every lane; `C` the corpus folder, from `native/kernel`):

- The JS original's outputs exist in `$C/js-a/{objects,calls,csg,base}`. To make them again (same bytes):
  `node tools/oracle/shapes/oracle.mjs --root ../.. --cases $C/cases-<set>.jsonl --out <dir>/<set> --shard i/n`
  and `node tools/oracle/shapes/base.mjs --root ../.. --out <dir>/base` (the tree needs `node_modules`).
- The lane's traces: `CC_SHAPE_ORACLE=$C/js-a cargo test -j 2 --release -p cc-shape --test <recipe|solids|surface|cut>`
  with the lane's `#[ignore]`s removed. Same: the pass line above; the test lists the first 20 cases that differ.
- The base: `CC_SHAPE_ORACLE=$C/js-a cargo test -j 2 --release -p cc-shape --test base` (map: 4 of 4 pass).
- After the four merge (where they join): `cargo build -j 2 --release -p cc-shape --bin shape-oracle`, then per set
  `target/release/shape-oracle $C/cases-<set>.jsonl <out>/<set> --shard i/n` and
  `node tools/oracle/shapes/compare.mjs $C/js-a/<set> <out>/<set> --report <file>`; report cases same, differ
  with cause, missing.

What each lane must know:

- **shapes-recipe.** Text is byte for byte: every refusal names JS paths and JS number text (`cc_doc::json::fmt_number`
  for `${value}`, `JSON.stringify` for quoted values); key order of every answer object is the JS's. Port
  `normalizePart` reading order exactly (the first refusal wins). `samples` of every shape is in `ShapeSpec`. The
  material names and finishes of `part-fields` and the report come from `src/material-presets.js` (picture group):
  copy the name lists only, and write the copy under "Interface needs". Start with `recipe_read`, `curve`, `shapes*`,
  `recipe`; `compare` last (it rasterizes at 256 px).
- **shapes-solids.** Port each three.js generator line for line with its float32 stores (`Float32BufferAttribute`
  from a JS array of doubles: each value rounded once at the end; `setXYZ` rounds per write); index order and
  uv layout are compared exactly. `build_raw` dispatches all ten shapes, taking lathe/tube points from shapes-recipe
  and loft/convex geometry from shapes-cut; the tests give those from the trace. `frame` builds an `ExtrudeGeometry`
  with a hole, then translates by `-d / 2`. Do not port three.js features the calls do not reach (bevels, curves
  other than lines, UV generators other than the default).
- **shapes-surface.** `detail` welds with an open-addressed table on quantized positions: keep the same hash so
  the same vertices weld. `Color` from a hex goes through the sRGB to linear transfer (`ColorManagement`), and
  `offsetHSL` reads and writes HSL in sRGB: port those paths. `castShadow` needs the part look's transmission
  (`lookMaterial`, picture group): `GroupSteps::transmission` takes it; do not port `material-look.js`. Mesh
  transforms come from `Matrix4.decompose` of the part matrix. `run.rs` repeats `oracle.mjs` `runCase` with this
  crate (keys, order, digests are not needed: the runner writes full arrays) so `compare.mjs` reads both.
- **shapes-cut.** Take the boolean subset in under `src/solid/` with its licence text and notice, adapted to the
  crate (no outside dependency, `parallel` off, builds with cargo 1.96 and for wasm32-unknown-unknown); then port
  `sculpt-csg.js` on it: `solid()` with its layout of carried properties, merge, the `splitAtSeams` fallback, the
  skip rules and their warning words, `drawable()` (vertices split where flipped and unflipped faces meet, normals
  turned on the flipped run), `lendColours`. Explain the 8 trial near misses before anything else (JS 3.5.5 vs the
  port's 3.5.4). `loft`: `LoftGeometry` then cap normals set outright, `toNonIndexed` and crease normals when not
  smooth; `convex`: `ConvexHull` (keep its face order) and box uvs.
- **Every lane.** Up to twelve builders share the Mac: `cargo ... -j 2`, one target directory per worktree. Do not
  run lint, the full suite or cozy-ci. No harness change is needed by this group (no `harness.patch`). Code made for
  one object or test scene: none in this group's JS seen by the map; a lane that finds one ports it and names it
  with the rule (1, 2).

## Ported as it is

- `wordSeed` normalizes a word seed to NFC before hashing; the port hashes the word as given (the same for text
  already in NFC). Exact parity needs the Unicode tables (see "Interface needs").
- `THREE.LoftGeometry` prints an error and builds nothing for fewer than two sections (seen on the corpus; the
  part is then drawn empty); `three_loft::loft_geometry` answers `None` there.
- The oracle's traces call `latheRows` and `tubeCentre` with the step counts the geometry computes (the same
  formulas, repeated in `oracle.mjs` and `tests/recipe.rs`).

## Interface needs

1. `frame.rs`: instancing. A scatter is one `InstancedMesh` (`src/sculpt-scatter.js:72`) with per-instance
   matrices and colours (`src/sculpt-colours.js:49`, `setColorAt`); `Item` has neither.
2. The look of a part (`lookMaterial(part)`, `src/sculpt-geometry.js:151`) is the picture group's; cc-shape gives
   the part's look fields and takes the transmission for `castShadow` through `GroupSteps::transmission`.
3. One table of material preset names and finishes (`src/material-presets.js`), read by recipe validation and the
   report here and by the materials in cc-gpu; cc-shape keeps a copy of the names until the last lanes place it.
4. The card thumbnail's draw list (`src/sculpt-thumb.js` `renderNow`: hemisphere light 0xfff6ea / 0x5a5048 at 1.6, a
   directional light 2.2 at (2, 4, 3), clear alpha 0, sRGB output, 256 px): cc-shape gives the camera; who builds
   the `DrawList` (cc-shape with a `cc-gpu` dependency, or cc-view) is for the last lanes.
5. NFC normalization for word seeds: `unicode-normalization` (MIT OR Apache-2.0) is not in the permitted list.
6. The solid kernel's Apache-2.0 notice: taking the source in requires keeping its licence and notice text, which
   names the original project; the public-text rule says repository text names no third-party product. The owner
   decides (with the `THIRD_PARTY_NOTICES.md` entry an earlier join already asked for).
7. Wiring: the kernel answers a `sculpt` prepare with cc-shape (today the host does it in JS,
   `bin/agent/human-kernel-shapes.mjs`), and the kernel's renderer draws the meshes instead of the bounding box.

## Lane del-shapes: the page's sculpt meshes from cc-shape

`src/sculpt-geometry.js` keeps its exports (`buildSculptGroup`, `disposeSculptGroup`, `sculptPartGeometry`) and makes
no geometry of its own: the viewport module answers `shape.group { recipe, flat }` and `shape.part { part }`
(`crates/cc-viewport/src/shape.rs`, dispatched by `web.rs` `call`), the arrays as one block of little-endian bytes
(`shape_bytes`). The file turns them into three.js meshes with the caller's look (`material-look.js` or
`materialFor`), for the page's picture rig, its captures and the drawn-shape measures. A group carries
`userData.madeBy = "kernel-shape-cc-shape"`.

Deleted (replaced): `src/sculpt-csg.js`, `sculpt-detail.js`, `sculpt-colours.js`, `sculpt-scatter.js`,
`sculpt-scatter-items.js`, `sculpt-geometry-shapes.js`, `sculpt-geometry-loft-convex.js`, the C++ solid library
package and the 56 packages only it pulled in; `src/sculpt-part-edit.js` (only its two tests imported it; the part
edit is cc-view's furniture). The JS oracle (`tools/oracle/shapes/oracle.mjs`) loads the JS of the tree it is given
(`--root`): it runs on a tree before this lane.

Changed in cc-shape: its transcendental functions come from `cc_doc::math` (the workspace's one math path; `libm`
stays for `floor`, `ceil`, `sqrt`, `fmod` and inside `solid/`); `composeMatrix`'s rotation reads "not an array" as no
turn, as the JS does (`matrix::rotation_arg`; a recipe that is not normalized gave NaN transforms before).

Measure: `buildSculptGroup` of the lane tree against the tree before it, every case of the shape corpus, the default
look and a flat display material: 42,924 of 42,924 builds the same (every attribute's float32 bits, index values,
groups, draw range, transforms, shadows, material colour and vertexColors, instance matrices, colours and boxes,
console.warn lines, throws, the group's box). Index arrays are `Uint32Array` (the JS used `Uint16Array` where every
index fits): the values are the same.

### Review of lane del-shapes

Widened corpus (`buildSculptGroup` of the tree before the lane against the lane, three looks: default, flat, and a
per-part material with transmission as `solid-shape.js` passes): the raw recipes of the shape corpus without
normalizing, and one seeded mutation per normalized recipe (rotation missing or not an array, repeat turn not an
array, unknown or missing shape, sizes x1e-3 and x50, roundness and taper at their ends, gradient ends, position
missing), each also normalized again. Four classes of difference were found and ported:

- `src/sculpt-geometry.js` reads the recipe's parts before it asks the kernel, as the JS did, so a recipe whose parts
  cannot be read throws before any warning is printed.
- JSON carries no NaN: the kernel writes a NaN transform or box value as null, and the page reads null back as NaN
  (a mirrored part with a rotation that is not an array).
- cc-shape `colours.rs`: a gradient without `from` and `to` takes `to === from` as the JS does (two missing fields
  are the same `undefined`), so its vertices take the part colour instead of NaN.
- cc-shape `solid/manifold_meshgl.rs`: the import ends with the library's finite check, so a mesh whose triangles all
  collapse (a lathe of zero radius) is refused with `NonFiniteVertex`, as the JS binding refuses it.

NaN values compare as NaN whatever their bit pattern.
