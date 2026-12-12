# Porting the rest of the Studio to Rust: shape, picture, view, told

Round 4 moves what is still JavaScript under the Studio's panels into the kernel: the object shape maker, the final
picture and the video, the Studio viewport and its interaction, and the text the motion tool answers with. The React
panels (chat, storyboard, timeline, settings, text input) stay and talk to the kernel; the viewport canvas is drawn
by the kernel's renderer.

This is a PARITY PORT. The JS original is the specification: for the same input each ported part gives the same
output. Nothing is improved, simplified or redesigned on the way. A behaviour of the original that looks like a bug
is ported as it is and listed in the group's PORT file under "Ported as it is". Where the JS has code made for one
object, one motion or one scene, the port keeps it and the group's handoff names it with the rule it touches. The JS
original stays in the tree behind the existing switches; removing it is a later step.

## Groups and crates

| group | crate | ports (the JS is the specification) | its PORT file |
|---|---|---|---|
| shape | `crates/cc-shape` | the object shape maker: `src/sculpt*` (recipe, shapes, curved, loft, scatter, repeat, shelf, report, refusals, run text) and its solid cuts (`src/sculpt-csg.js`, today on a C++ solid library compiled to WASM) | `PORT-SHAPE.md` |
| picture | `crates/cc-gpu` | the final picture and the video: materials (`src/material-*.js`, `src/object-look.js`, `src/primitive-look.js`), lights and shadows (`src/stage-lighting.js`, `src/soft-shadows.js`, `src/stage-shadow-fit.js`, `src/light-blockers.js`), the toon look, outline, occlusion and finish passes (`src/stage-finish.js`, `src/stage-occlusion.js`), depth and normal passes (`src/render-passes.js`), effects (`src/effects/`), the offscreen export (`src/offscreen-export.js`) | `PORT-PICTURE.md` |
| view | `crates/cc-view` | the Studio viewport: the document at a frame as a draw list (the same list the picture and video draw), camera moves, selection by pick, gizmos and drags (`src/*gizmo*`, `src/viewport-*.js`, `src/sculpt-pick.js`), the page's human projects drawn from the kernel | `PORT-VIEW.md` |
| told | `crates/cc-told` | the text the motion tool answers with: `src/lowvis/pi/*.mjs` (checks, told modules, receipts) and `src/lowvis/studio/*` (install, take, contacts, gaps, parts), beside what `cc-motion` already answers | `PORT-TOLD.md` |

The crates exist empty (they compile) at the map. A group writes only its crate, its PORT file, its tests and its
tools under `tools/<group>/`. Wiring a crate into `cc-kernel`, `cc-cli`, `cc-wasm` and the page, and changing
the measuring harness, is the last lanes' work; a group that needs it writes the need into its PORT file (and a
harness change as a patch file in its notes folder).

Who calls whom: `cc-view` and `cc-shape` (thumbnails) build `cc_gpu::frame::DrawList`s; `cc-gpu` draws them;
`cc-told` reads documents and clips, draws nothing. `cc-view` takes meshes from `cc-shape`; until shape lands it may
use any stand-in mesh in its own tests.

## The interface file: `crates/cc-gpu/src/frame.rs`

One file of types every group codes against: a draw list (meshes with transforms, materials of the page's kinds,
lights with shadows, camera and lens, the look's settings and screen passes, overlay primitives with pick ids), and
the `Renderer` trait: render to an offscreen target and read the pixels back (`render`, colour or the depth or
normal pass), render a frame range into a raw `VideoSink` (`render_range`), and the id under a pixel (`pick`).
Conventions follow three.js (column-major matrices, +y up, metres, linear colour), so numbers copy across without
conversion.

**No group changes `frame.rs`.** A group that needs more (a field, a material kind, an output) writes the need, with
the JS line that needs it, into its PORT file under "Interface needs"; the last lanes extend the file once for all
groups. Until then a group carries the extra in what the file already has: a `Material::Program` or `Pass` with
named params, or an `Overlay`.

The device: `cc_gpu::Gpu::headless()` (no window, no surface) and `Gpu::read_rgba`. Proof:
`cargo run -j 2 -p cc-gpu --example triangle -- out.ppm` draws one triangle, reads it back and checks 512 of 4,096
pixels lit.

| machine | backend | adapter | toolchain | result (measured 2026-12-08) |
|---|---|---|---|---|
| macOS arm64 | Metal | Apple M4 Pro | cargo 1.100 | 512 of 4,096 lit, frame (1.0, 0.5, 0.0) read as (255, 128, 0) |
| box, Linux x86_64, no display | Vulkan | NVIDIA GeForce RTX 3070, driver 595.112.07 | cargo 1.96 | 512 of 4,096 lit, read as (255, 127, 0) |
| wasm32-unknown-unknown | WebGPU (in the page) | - | cargo 1.100 (`cargo check`) | compiles; not run |

The same shader gives the same covered pixels on both machines and differs by one level on every lit pixel (0.5
rounds to 128 on Metal, 127 on Vulkan). So no picture test asks for the same bytes across backends; see the pass line.
The whole workspace builds on the box with cargo 1.96 (`cargo build --workspace --all-targets`); `cc-motion` reads
`src/lowvis/rig17.json` at build time, so a copy of the tree there keeps the `native/kernel` and `src/lowvis` layout.

## Dependencies

Permitted licences: MIT, Apache-2.0, BSD, Zlib, ISC (a crate under several of them, or under "X AND Unicode-3.0" for
its tables only, as below). No code of a GPL-licensed modeling kernel is opened, copied or depended on (clean room).
Rust builds with cargo 1.96.

The workspace already depends on `libm` 0.2 (MIT). This round adds the GPU layer once, for every group:
`wgpu = "=30.0.2"`, default features off, features `std parking_lot metal vulkan wgsl webgpu` (workspace
`Cargo.toml`). It pulls in (`Cargo.lock`, macOS and Linux targets):

| crate | version | licence |
|---|---|---|
| wgpu, wgpu-core, wgpu-hal, wgpu-types, wgpu-naga-bridge, wgpu-core-deps-apple, naga, naga-types | 30.0.2 | MIT OR Apache-2.0 |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 |
| autocfg | 1.5.1 | Apache-2.0 OR MIT |
| bit-set / bit-vec | 0.10.0 / 0.9.1 | Apache-2.0 OR MIT |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| block2 | 0.6.2 | MIT |
| bytemuck / bytemuck_derive | 1.25.2 / 1.12.1 | Zlib OR Apache-2.0 OR MIT |
| cfg_aliases | 0.2.2 | MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| codespan-reporting | 0.13.1 | Apache-2.0 |
| document-features | 0.2.12 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| foldhash | 0.2.0 | Zlib |
| half | 2.7.1 | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libloading | 0.8.9 | ISC |
| litrs | 1.1.0 | MIT OR Apache-2.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| objc2, objc2-encode, objc2-foundation | 0.6.5, 4.1.0, 0.3.2 | MIT |
| objc2-core-foundation, objc2-core-graphics, objc2-metal, objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| parking_lot / parking_lot_core | 0.12.5 / 0.9.12 | MIT OR Apache-2.0 |
| proc-macro2, quote, syn (2.0.119, 3.0.10) | 1.0.107, 1.0.47 | MIT OR Apache-2.0 |
| profiling | 1.0.18 | MIT OR Apache-2.0 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| raw-window-metal | 1.1.0 | MIT OR Apache-2.0 |
| rustc-hash | 1.1.0 | Apache-2.0/MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| smallvec | 1.16.6 | MIT OR Apache-2.0 |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 |
| thiserror / thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 |
| zerocopy / zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |

Linux (Vulkan) adds: ash 0.38.0 (MIT OR Apache-2.0), gpu-allocator 0.28.0 (MIT OR Apache-2.0), allocator-api2
0.2.22 (MIT OR Apache-2.0), presser 0.3.1 (MIT OR Apache-2.0), renderdoc-sys 1.1.0 (MIT OR Apache-2.0), spirv 0.4.0
(Apache-2.0), ordered-float 5.5.1 (MIT). WASM (WebGPU) adds: wasm-bindgen 0.2.130 with its macro, macro-support and
shared crates, wasm-bindgen-futures 0.4.80, js-sys and web-sys 0.3.107, bumpalo 3.20.4, futures-core, futures-task
and futures-util 0.3.34 (all MIT OR Apache-2.0), pin-project-lite 0.2.19 (Apache-2.0 OR MIT), slab 0.4.12 (MIT).
Nothing else is permitted without the last lanes adding it here: in particular the solid cuts of the shape group are written in Rust in `cc-shape` (no binding
to the C++ library, which would not build for `wasm32-unknown-unknown`); a group that finds it needs an outside crate
writes the need, crate, version and licence into its PORT file.

## Shared files

`CONTRACT*.md`, `PORT-*.md`, the workspace `Cargo.toml` and `Cargo.lock`, and word tables are shared. A group adds
its part as a new file or a new section at the end of a file and changes no line of another part. `frame.rs` and
this file are the map's and change only in the last lanes. Cargo runs with `-j 2` on the Mac (up to twelve builders
share it), one target directory per worktree.

## The pass line of a parity port

A part passes when, on the inputs recorded from real runs (the extracted corpora named in the group's brief, no request
text kept), its output equals the JS output by the measure below, run on
the same machine, and every case that differs is shown with its cause.

1. Numbers: `|a - b| <= 1e-5 * max(1, |a|, |b|)`, NaN only with NaN, infinities exactly; strings, booleans, null and
   key sets exactly (as `PORT-MOTION.md`). A JS refusal is refused with the same words.
2. Text the model reads (told lines, receipts, refusals): the same characters, byte for byte.
3. Meshes (shape): the same vertex and triangle counts where the JS output does not come from the solid library;
   for solid cuts, where triangulation order is free, the same closed or open state, volume and surface area within
   1e-5 relative, bounds within 1e-5 of the diagonal, and every vertex of each within 1e-4 of the diagonal of the
   other's surface.
4. Pictures (picture, view): the Rust frame against the JS page's frame of the same draw (same size, same camera,
   same frame), per pixel the largest channel difference: pass when at least 99 % of pixels differ by at most 8 of
   255 and the mean is at most 2 of 255; the pick map (which id each pixel shows) the same on at least 99.5 % of
   pixels, differences only on silhouette edges. Each group reports beside its numbers the floor: the same JS page
   drawn on the Mac and on the box by this measure. The numbers are not the judgement: each group also writes side
   by side sheets (JS left, Rust right, same frames) for the owner, who judges how it looks (rule 0); nothing is
   tuned to pass on one scene.
5. Video: the same frame count, size and rate; every frame by 4.
6. Interaction (view): for a recorded sequence of pointer and key events, the same document changes and the same
   selection, by 1 and 2.

A group reports per part: cases, pass, differ with cause, and the floor; "ported as it is" items; interface needs.
After the last lanes the whole is measured on new requests against the page path (`38c1649a`) with no browser in
the new arm's run, and the owner judges the videos.

## Lane fbx: FBX model files

The FBX reader `crates/cc-shape/src/fbx.rs` (three.js r187 `FBXLoader`: binary from version 6400, ASCII from 7000)
adds one dependency, for the inflate a binary file's compressed arrays need:

| crate | version | licence |
|---|---|---|
| miniz_oxide (features `with-alloc`, no defaults) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| adler2 (pulled in by miniz_oxide) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |

The file becomes the same `sh_assets::Model` a glTF or OBJ file does, so the kernel view draws an imported FBX prop,
the measures read its solid (`model_import::load`, through `fbx::scene_of`), and the page's importers read it through
the viewport module's `model.bounds` and `model.nodes` (`crates/cc-viewport/src/model_file.rs`,
`src/kernel/model-file-kernel.js`). Animation clips are not read (no importer reads them).
