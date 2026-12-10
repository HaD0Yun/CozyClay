# The solid shape of a record (src/solid-shape.js) on the kernel

`src/solid-shape.js` answered three questions about what the viewport draws for a scene record, so that a record's
box (footprint x height) is not taken as solid where it is air (a stair, a table, an arch, a bench):

- `hits(box, eye, p)`: does the segment from `eye` to `p` cross the drawn surface (short of the last 0.02 m)? See-through
  surfaces (a glass part or primitive, a model's transmissive or mostly transparent mesh) never hide.
- `depth(box, p)`: how deep `p` lies inside the drawn solid (0 outside).
- `top(box, region)`: the highest height at which the drawn surface reaches into a region.

Its callers: `src/solid-contact.js` (contact and support gaps the agent's placement checks read),
`src/studio-geometry-facts.js` through `contactBody` (occlusion facts), `src/studio-motion-visual.js`,
`src/commands/shot-held.js`, `src/commands/shot-travel.js` (sight lines through `motion3/sightline.js`), and the bind
oracle tools `native/kernel/tools/oracle/bind/camera-page-*.mjs`.

The JS built the shapes with three.js (a sculpt's `buildSculptGroup`, the primitives' geometries, an imported model's
loaded scene) and asked them with three-mesh-bvh. It now asks the kernel; the file keeps only the hand-over and imports
neither three.js nor three-mesh-bvh.

## Where it lives

- crate cc-measure `page_solid.rs` (feature `page`): the shapes and the questions, ported one to one. Sculpts come from
  cc-shape's flat display build (cutters applied), the round primitives from cc-view `three_geometry` with the
  arguments `props.jsx` gives, models from cc-shape `model_import.rs`. The triangle tree is built as `MeshBVH` builds
  it (CENTER split, leaf size 10, Float32 bounds widened by a float32 epsilon, one root per draw group) and walked in
  its order, so the nearest of two faces at the same distance is the same face.
- crate cc-shape `model_import.rs`: a glTF binary and an OBJ text read as three.js r187's `GLTFLoader` and `OBJLoader`
  read them, keeping only what the measure reads: world matrices (decompose and compose again as `applyMatrix4` does),
  positions as `fromBufferAttribute` reads them (normalized integers, sparse accessors, interleaved views, strips and
  fans as `toTrianglesDrawMode` makes them), the loader's bounding boxes (accessor min / max widened by morph targets),
  `EXT_mesh_gpu_instancing` copies (Float32 matrices; a missing attribute keeps its last value), skinned meshes' boxes
  (`SkinnedMesh.computeBoundingBox` in the attached bind mode, weights normalized and stored back as the attribute
  stores them), and the material fields a sight line reads.
- The page reaches it through the viewport module (crate cc-viewport routes `measure.*` to `cc_measure::page::call`):
  - `measure.solidModel` `{ id, type, bytes (base64) }` -> `{ loaded, error? }`; `{ id, forget: true }` forgets it.
  - `measure.solidOf` `{ record }` -> `{ solid: handle | null, sign: "kernel-solid-cc-measure" }`.
  - `measure.solidAsk` `{ solid, q: "hits" | "depth" | "top", box, eye?, p?, region? }` -> the answer; `{ solid, asks }`
    answers a list.
- `src/scene-mesh-cache.js` hands each model file it parsed to the kernel (`registerSolidModel`) and forgets it when the
  asset is evicted or the cache cleared, so a model has its shape exactly while the page's cache holds its scene, as
  before.
- The kernel keeps the newest 512 solids by record content (and model load) and the newest 32 sculpt shapes, as the JS
  kept 32; a page that asks a dropped handle asks for the record's solid again.

## The measure

`examples/solid_oracle.rs` answers a corpus of cases (records with sight-line, depth and top questions over two
placements each) with `page_solid` directly; the page path answers the same cases through `src/solid-shape.js` and the
built viewport module in Node; the JS original answers them with three-mesh-bvh from the base tree. Numbers are the
same within 1e-5 relative, booleans and nulls exactly.

## Not ported

- glTF files compressed with Draco or meshopt: three.js decodes them with outside code. The kernel refuses them, and
  such a model's record is its box for these questions, as a model whose file has not loaded is. (FBX files are read
  since: cc-shape `fbx.rs`, `model_import::load` "model/fbx"; their solids answer these questions.)
- A glTF mesh marked skinned (another node uses it with a skin) drawn by a node without a skin: the JS throws on the
  first question; the kernel takes its geometry box.
- A glTF exporter's pivot extras (`userData.pivot`) and a joint node shared by two parents.
