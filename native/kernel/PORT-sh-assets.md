# Imported models and picture cards on the kernel (lane sh-assets)

What the Studio draws for a scene object that shows a stored file: an imported model (`renderer: "mesh"`, an asset id
`mesh-...`, glTF binary or OBJ) and a cutout card (`renderer: "cutout"`, an asset id `img-...`). Until this lane the
kernel had no reader for either: cc-view stopped at `todo!()` on a model record and drew every card blank.

## Where it lives

| part | file | ports |
|---|---|---|
| file reader and fit | `crates/cc-shape/src/sh_assets.rs` | three.js r187 `GLTFLoader` and `OBJLoader` as `src/scene-mesh-cache.js` calls them; `instantiateMesh` of `src/imported-mesh.jsx` (`Box3.setFromObject`, the height fit, standing on y = 0) |
| scene graph | `crates/cc-view/src/scene/sh_assets.rs` | `ImportedMesh` (placeholder box, clay, auto colour, per-instance materials of `src/mesh-graph-clone.js`), props.jsx `Cutout`, the session caches of `src/scene-mesh-cache.js` and `src/scene-asset-cache.js` (one read per asset id) |
| materials and pictures | `crates/cc-viewport/src/sh_assets.rs` | the material classes as cc-gpu materials, the pictures added to a draw list once; the page module's doors `asset_model`, `asset_model_image`, `asset_texels`, `asset_forget`, `asset_report` |
| page | `src/kernel/sh-assets.js` | reads each named file from the page's asset store (IndexedDB) once, hands model bytes to the module, decodes pictures with the browser (`createImageBitmap`) and hands their RGBA rows over |
| measure | `crates/cc-viewport/examples/sh-assets-draw.rs` | the draw items of a case project's records, natively |

Hooks in other lanes' files (one line each): props.rs dispatches `cutout` and `mesh` here (its old blank `cutout`
is removed), list.rs asks `sh_assets::material` first, view-shadow.js feeds the files on every answered state and
exposes `__cozyclayKernelView.assets()`, view-wasm.js exposes the module's doors as `assets`.

## Kept as the JS has it

- glTF: binary container or JSON text; buffers from the BIN chunk or `data:` URIs; accessors with byte stride,
  sparse values and normalized integers (`MathUtils.denormalize`); strips and fans as `toTrianglesDrawMode`; lines,
  line strips, loops and points; morph targets widening the box; the bounds from the accessor's min / max
  (`computeBounds`); every scene loaded in order, the chosen one answered.
- Names: `createUniqueName` (sanitized, `_n` on a repeat), node names before mesh names, `mesh_<index>`, a mesh used
  by several nodes cloned as `<name>_instance_<n>`, a node's own name over its mesh's.
- Node objects: one primitive is the node itself, several a group of them, joints are bones, a node with nothing an
  Object3D; a node matrix decomposed and composed again.
- Materials: standard, physical (when a physical extension is named), basic (unlit); base colour and opacity, metal
  and roughness factors (default 1 and 1, the loader's default material metal 1), emissive and its strength,
  double-sided, BLEND (transparent, no depth write), MASK (alpha test at the cutoff); points and lines take their own
  classes; no normals: flat shading; vertex colours.
- Skinning: weights normalized as `normalizeSkinWeights`; the box of a skinned mesh through its bones
  (`applyBoneTransform` with the identity bind the loader uses), kept from its first computation as
  `SkinnedMesh.boundingBox` is.
- OBJ: `o` / `g` objects, fans from the first corner, negative indices, `vn` / `vt`, a flat face normal where a face
  names none, `usemtl` groups, `s off` as flat shading, lines and points objects, a file of vertices only as points.
- Draw summary: a model item's geometry box is the loader's `geometry.boundingBox` when the file set one (accessor
  min / max widened by morph targets), as page.js `geo` reads it (hook: build.rs `sh_assets::geometry_summary`).
- Fit: the box is `Box3.setFromObject` (not precise), the scale `height / size.y` when both are positive, the box
  again, then `position.y -= min.y`.
- Cards: the plane at half height, double sided, alpha test 0.15, tinted by the record's colour; grey and blank while
  the picture is missing.

## Changed (THE POLICY), with the measure that judged it

- An OBJ file's `MeshPhongMaterial` is drawn as a standard material of roughness 0.25, metalness 0 (cc-gpu has no
  Phong program). Judged by the case pictures (`fix-sh-assets-diff.md`).
- A skinned mesh is drawn with its vertices through its bones on the CPU (the bind pose the file stands in); the draw
  summary still reports the stored attribute as page.js reads it in three (box: the loader's `geometry.boundingBox`;
  sum: the stored positions), not the skinned vertices cc-gpu draws.
- A card's alpha-to-coverage (MSAA on the matte edge) is not drawn: cc-gpu cuts at 0.15 only.

## Not ported

- Draco and meshopt compressed files (the record draws as its placeholder box, as when the file is gone; the FBX
  format is read since, by cc-shape `fbx.rs`, and draws from its file); KHR_texture_transform; second uv sets; normal, occlusion, metal-roughness and emissive maps; clearcoat,
  sheen, iridescence and the other physical extras beyond transmission, thickness and ior; cameras and lights inside
  a file (the JS hides them; they are not made here).
- OBJ material libraries (the JS reads none either: no `.mtl` is stored) and OBJ vertex colours.
- PNG and JPEG decoding in Rust: the kernel arm (cozykernel) has no browser, so it draws a card blank and a model
  without its pictures. No request makes a card or a model there (assets come from a user's import).
- Imported characters (`imported-character.jsx`, the rig retarget) are the pose group's.
