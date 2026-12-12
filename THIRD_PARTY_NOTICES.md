# Third-Party Notices

CozyClay is an independent project. The names and licenses below apply only to their respective third-party projects and do not imply sponsorship, affiliation, or endorsement.

## Three.js

CozyClay's test suite uses [Three.js](https://threejs.org/) through `three`; the browser-based 3D studio no longer loads it.

- Copyright (c) 2010-2026 three.js authors
- License: MIT
- Source: https://github.com/mrdoob/three.js
- License text: https://github.com/mrdoob/three.js/blob/dev/LICENSE

The scene kernel (`native/kernel`) ports parts of Three.js r187 to Rust step for
step, so that its pictures and geometry match the Studio's: shader chunks and
shader programs of the physical lighting model, the renderer's draw order, light
set-up, shadow map, background and environment, PMREM and image-based light,
geometry classes, math classes, raycasting, the font loader and text geometry,
and the examples' `LineMaterial`, `ConvexHull`, `ConvexGeometry`, `LoftGeometry`
and `RoundedBoxGeometry`. The
same licence applies to those parts. `ConvexHull` is itself a port of
quickhull3d (Copyright (c) 2015 Mauricio Poppe, MIT,
https://github.com/maurizzzio/quickhull3d), carried by Three.js under its licence.

## NVIDIA ARDY

CozyClay provides an optional bridge and data-conversion workflow for externally installed [ARDY](https://github.com/nv-tlabs/ardy), an interactive human-motion generation project from NVIDIA Research.

ARDY is not bundled with CozyClay. Users must obtain, install, and operate ARDY separately under NVIDIA's terms.

- Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES
- ARDY source license: Apache License 2.0
- Source: https://github.com/nv-tlabs/ardy
- Source license: https://github.com/nv-tlabs/ardy/blob/main/LICENSE

ARDY model checkpoints and other model assets may be governed by separate terms, including the NVIDIA Open Model License identified by the ARDY project. Users are responsible for reviewing and complying with those terms before downloading or using the models.

## Meta Llama 3

ARDY's text encoder is based on Meta Llama 3 (`Meta-Llama-3-8B-Instruct`).
CozyClay does not bundle or redistribute the model weights; the optional
`tools/ardy/setup-text-encoder.py` script downloads them directly from a
public repository to the user's own machine for local use, together with the
model's LICENSE and USE_POLICY files.

Built with Meta Llama 3.

- Copyright © Meta Platforms, Inc. All Rights Reserved.
- License: Meta Llama 3 Community License
- License text: https://www.llama.com/llama3/license/
- Acceptable Use Policy: https://www.llama.com/llama3/use-policy/

Meta Llama 3 is licensed under the Meta Llama 3 Community License,
Copyright © Meta Platforms, Inc. All Rights Reserved.

## LLM2Vec

ARDY's text encoder applies the LLM2Vec adapters from McGill NLP
(`LLM2Vec-Meta-Llama-3-8B-Instruct-mntp` and `-mntp-supervised`). Like the
base weights, they are downloaded by the setup script for local use, not
bundled.

- Copyright (c) 2024 McGill NLP
- License: MIT (the adapters are derived from Meta Llama 3; the Meta Llama 3
  Community License applies to that underlying model)
- Source: https://github.com/McGill-NLP/llm2vec
- License text: https://github.com/McGill-NLP/llm2vec/blob/main/LICENSE

## Fonts

CozyClay bundles subsets of two typefaces. Both are licensed under the SIL Open
Font License 1.1, which allows them to be redistributed with software as long as
the copyright notice and the licence travel with the files. The licence texts are
in `public/fonts/` next to the fonts themselves.

The text object's solid letters use one more typeface, bundled as glyph outlines
in `src/text/fonts/`, under its own permissive licence (text in the same folder).

### Inter

- Copyright (c) 2016 The Inter Project Authors
- License: SIL Open Font License 1.1
- Source: https://github.com/rsms/inter
- License text: `public/fonts/Inter-OFL.txt`

### Instrument Serif

- Copyright 2022 The Instrument Serif Project Authors
- License: SIL Open Font License 1.1
- Source: https://github.com/Instrument/instrument-serif
- License text: `public/fonts/InstrumentSerif-OFL.txt`

### Helvetiker Bold

- Copyright (c) 2004 Magenta Ltd.
- License: MgOpen font license (redistribution permitted with the notice)
- Source: the three.js examples font set (`examples/fonts/helvetiker_bold.typeface.json`)
- License text: `src/text/fonts/helvetiker-LICENSE.txt`
- The scene kernel (`native/kernel`: `cc-gpu`, `cc-view`) embeds the same glyph
  outlines in its binary and WASM modules.

## Character models

CozyClay ships no third-party character files. The rig character is made by the
Studio itself (`src/rig-model.js`): the bones of `src/motion3/rigs/*-tpose.json`
with a skin that is CozyClay's own figure (`src/lowvis/looks`). Both are part of
this repository and covered by its licence.

The bones keep the names and the layout of a widely used humanoid convention, so
that takes, poses and imported characters made for it keep working. Versions up
to 3.3.5 carried two third-party rig files in `public/models/`; they were never
covered by this repository's licence and are no longer distributed.

## posthog-js

The hosted site at cozyclay.org uses [posthog-js](https://posthog.com/docs/libraries/js) for anonymous usage analytics.

The disclosed wire events include session start/end (bucketed duration and
actions), one-per-session feature usage, project save/open buckets, and the
hosted composer/login/ticket/result funnel. Events carry only the registered
`origin_kind`, coarse `os`, and npm `install_kind`; prompts, filenames, paths,
project names, and timestamps are excluded. Source checkouts keep telemetry
disabled. See the Analytics & privacy section in `README.md` for the complete
event table and opt-out controls.

- Copyright PostHog Inc.
- License: Apache-2.0 AND MIT
- Source: https://github.com/PostHog/posthog-js

## pi agent packages

The optional agent sidecar loads `@earendil-works/pi-ai`,
`@earendil-works/pi-agent-core` and `@earendil-works/pi-codemode` at runtime (they are declared dependencies,
loaded lazily by the sidecar; the launcher itself does not import them).

- Copyright (c) Earendil Works
- License: MIT
- Source: https://github.com/earendil-works/pi (packages/ai → @earendil-works/pi-ai, packages/agent → @earendil-works/pi-agent-core, packages/codemode → @earendil-works/pi-codemode)

Their transitive runtime dependencies, which the agent sidecar also loads, are:

- `@anthropic-ai/sdk` — License: MIT — https://github.com/anthropics/anthropic-sdk-typescript
- `openai` — License: Apache-2.0 — https://github.com/openai/openai-node
- `@google/genai` — License: Apache-2.0 — https://github.com/googleapis/js-genai
- `@aws-sdk/client-bedrock-runtime` — License: Apache-2.0 — https://github.com/aws/aws-sdk-js-v3
- `@smithy/node-http-handler` — License: Apache-2.0 — https://github.com/smithy-lang/smithy-typescript
- `http-proxy-agent` — License: MIT — https://github.com/TooTallNate/proxy-agents
- `https-proxy-agent` — License: MIT — https://github.com/TooTallNate/proxy-agents
- `partial-json` — License: MIT — https://github.com/promplate/partial-json-parser-js
- `typebox` — License: MIT — https://github.com/sinclairzx81/typebox
- `@earendil-works/pi-telemetry` — License: MIT — https://github.com/earendil-works/pi
- `quickjs-wasi` — License: MIT — https://github.com/vercel-labs/quickjs-wasi

## jpeg-js

The MCP runtime decodes JPEG reference images for `compare_sculpt` with `jpeg-js`, on the local machine.

- Copyright (c) 2014, Eugene Ware and Adobe
- License: BSD-3-Clause
- Source: https://github.com/jpeg-js/jpeg-js

## ONNX Runtime

The Auto Pose tool (`src/poser/`) runs its pose network in the browser with `onnxruntime-web` (WASM); its Node tests use the same package. The Auto Pose network file ships in the npm package (`dist/models/`), not in the git repository or on the hosted site; it is CozyClay's own model and is loaded from the local server on first use.

- Copyright (c) Microsoft Corporation
- License: MIT
- Source: https://github.com/microsoft/onnxruntime
- License text: https://github.com/microsoft/onnxruntime/blob/main/LICENSE

## Scene kernel (`native/kernel`)

The scene kernel is CozyClay's own Rust code (crates `cc-*`). It is built into the
native `cozykernel` binary and into the WASM modules the Studio page loads
(`src/kernel/cc-kernel.wasm`, `src/kernel/viewport/`). Besides the Three.js parts
named above it contains the following third-party material.

### Solid boolean subset (`crates/cc-shape/src/solid/`)

A subset of manifold-rust 0.19.6, a Rust port of the Manifold solid geometry
library, taken in as source: the boolean path only (its parallel feature, second
boolean engine, 2D cross-sections and tests removed, module paths rewritten,
and places where the port departs from the library version the Studio runs
brought back to that version, each marked "Parity:"). `mod.rs` in that folder
states these changes; the files keep their own copyright headers.

- Copyright 2026 Lars Brubaker (manifold-rust); Copyright The Manifold Authors
  (`math.rs`)
- License: Apache-2.0
- Source: https://github.com/larsbrubaker/manifold-rust (crate `manifold-rust`
  0.19.6); the library it ports: https://github.com/elalish/manifold
- License text: `native/kernel/crates/cc-shape/src/solid/LICENSE`
- The project ships no NOTICE file.

`solid/math.rs` holds trigonometric helpers adapted from FreeBSD msun via musl,
with the Sun Microsystems notice below kept in the file.

### Elementary math routines

`crates/cc-doc/src/math/elementary.rs` (sine, cosine, tangent, their inverses,
`exp`, `log` and their argument reduction) writes out again the freely
distributable math library routines as the JavaScript engine builds them, so the
kernel's results equal the engine's bit for bit. The notice is kept in the file
as the routines ask:

- Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved. (`exp`:
  Copyright (C) 2004 by Sun Microsystems, Inc.)
- Terms: "Permission to use, copy, modify, and distribute this software is freely
  granted, provided that this notice is preserved."
- Source: http://www.netlib.org/fdlibm/

### JavaScript engine behaviour

Where a result depends on how the JavaScript engine computes it, the kernel
follows the engine's algorithm: the math routines above as the engine builds them,
`Math.hypot` (scaled, compensated sum), and `Array.prototype.sort` on short
arrays (run detection and binary insertion sort).

- Copyright the V8 project authors
- License: BSD-3-Clause
- Source: https://github.com/v8/v8
- License text: https://github.com/v8/v8/blob/main/LICENSE

### earcut

`crates/cc-shape/src/earcut.rs`, `crates/cc-view/src/scene/earcut.rs` and the
text geometry of `crates/cc-gpu/src/text.rs` port earcut 3.0.2, the polygon
triangulation Three.js bundles.

- Copyright (c) 2024, Mapbox
- License: ISC
- Source: https://github.com/mapbox/earcut
- License text: https://github.com/mapbox/earcut/blob/main/LICENSE

### three-mesh-bvh

The kernel's contact gaps between bodies and objects follow `three-mesh-bvh`
(0.9.16), which the Studio used before: `crates/cc-told/src/studio/gaps.rs` ports
its tree build (center split, leaf size, depth) and its closest-point traversal
order.

- Copyright (c) 2018 Garrett Johnson
- License: MIT
- Source: https://github.com/gkjohnson/three-mesh-bvh
- License text: https://github.com/gkjohnson/three-mesh-bvh/blob/main/LICENSE

### Rust crates

The kernel depends on the crates below (from `native/kernel/Cargo.lock`, built
for macOS, Linux and `wasm32-unknown-unknown`; build-time macros included). Each
is used under the licence named, or under one of the licences offered where it
offers a choice. Their licence texts are in each crate's source at
https://crates.io.

- MIT OR Apache-2.0 (60): `allocator-api2 0.2.22`, `arrayvec 0.7.9`, `ash 0.38.0+1.3.281`, `autocfg 1.5.1`, `bit-set 0.10.0`, `bit-vec 0.9.1`, `bitflags 2.13.2`, `bumpalo 3.20.4`, `cfg-if 1.0.5`, `document-features 0.2.12`, `equivalent 1.0.3`, `futures-core 0.3.34`, `futures-task 0.3.34`, `futures-util 0.3.34`, `gpu-allocator 0.28.0`, `half 2.7.1`, `hashbrown 0.16.1`, `hashbrown 0.17.2`, `indexmap 2.14.2`, `js-sys 0.3.107`, `libc 0.2.191`, `litrs 1.1.0`, `lock_api 0.4.14`, `log 0.4.35`, `naga 30.0.2`, `naga-types 30.0.2`, `num-traits 0.2.19`, `once_cell 1.21.4`, `parking_lot 0.12.5`, `parking_lot_core 0.9.12`, `pin-project-lite 0.2.19`, `presser 0.3.1`, `proc-macro2 1.0.107`, `profiling 1.0.18`, `quote 1.0.47`, `raw-window-metal 1.1.0`, `renderdoc-sys 1.1.0`, `rustc-hash 1.1.0`, `rustversion 1.0.23`, `scopeguard 1.2.0`, `smallvec 1.16.6`, `static_assertions 1.1.0`, `syn 2.0.119`, `syn 3.0.10`, `thiserror 2.0.21`, `thiserror-impl 2.0.21`, `unicode-width 0.2.3`, `wasm-bindgen 0.2.130`, `wasm-bindgen-futures 0.4.80`, `wasm-bindgen-macro 0.2.130`, `wasm-bindgen-macro-support 0.2.130`, `wasm-bindgen-shared 0.2.130`, `web-sys 0.3.107`, `wgpu 30.0.2`, `wgpu-core 30.0.2`, `wgpu-core-deps-apple 30.0.2`, `wgpu-core-deps-windows-linux-android 30.0.2`, `wgpu-hal 30.0.2`, `wgpu-naga-bridge 30.0.2`, `wgpu-types 30.0.2`
- MIT (8): `block2 0.6.2`, `cfg_aliases 0.2.2`, `libm 0.2.16`, `objc2 0.6.5`, `objc2-encode 4.1.0`, `objc2-foundation 0.3.2`, `ordered-float 5.5.1`, `slab 0.4.12`
- Zlib OR Apache-2.0 OR MIT (6): `bytemuck 1.25.2`, `bytemuck_derive 1.12.1`, `objc2-core-foundation 0.3.2`, `objc2-core-graphics 0.3.2`, `objc2-metal 0.3.2`, `objc2-quartz-core 0.3.2`
- Apache-2.0 (2): `codespan-reporting 0.13.1`, `spirv 0.4.0+sdk-1.4.341.0`
- BSD-2-Clause OR Apache-2.0 OR MIT (2): `zerocopy 0.8.66`, `zerocopy-derive 0.8.66`
- Zlib (1): `foldhash 0.2.0`
- ISC (1): `libloading 0.8.9`
- MIT OR Apache-2.0 OR Zlib (1): `raw-window-handle 0.6.2`
- (MIT OR Apache-2.0) AND Unicode-3.0 (1): `unicode-ident 1.0.27`

`Cargo.lock` also names crates that are compiled only for other platforms
(Windows, Android, Redox) or behind features the kernel does not turn on; they are
not part of the builds above. All are under MIT, Apache-2.0, Zlib or
Unlicense OR MIT terms.

## Desktop application

Each desktop package lists the locked Rust dependencies for that target, their source URLs and licence
texts in `Resources/THIRD_PARTY_NOTICES.txt`. On macOS the Resources directory is inside the app's Contents.
The Studio and Node.js runtime are bundled in `Resources/studio` and `Resources/runtime`.

- macOS and Windows include URL handling and internationalization data under the Unicode License v3
  ([ICU4X](https://github.com/unicode-org/icu4x), [licence](https://www.unicode.org/license.txt)).
- The macOS app also includes [option-ext 0.2.0](https://crates.io/crates/option-ext/0.2.0) under the
  [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). The package includes its unmodified source
  and licence in `Resources/sources/option-ext-0.2.0`.

## CozyClay license scope

The CozyClay combined work in this repository is distributed under AGPL-3.0-or-later, subject to the transition details in `LICENSING.md`. That license does not replace or relicense Three.js, ARDY, ARDY model checkpoints, the bundled fonts, the character rigs, the scene kernel's third-party material and crates listed above, or any other third-party component.
