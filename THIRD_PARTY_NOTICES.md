# Third-Party Notices

CozyClay is an independent project. The names and licenses below apply only to their respective third-party projects and do not imply sponsorship, affiliation, or endorsement.

## Three.js

CozyClay's browser-based 3D studio uses [Three.js](https://threejs.org/) through `three`, `@react-three/fiber`, and `@react-three/drei`.

- Copyright (c) 2010-2026 three.js authors
- License: MIT
- Source: https://github.com/mrdoob/three.js
- License text: https://github.com/mrdoob/three.js/blob/dev/LICENSE

### Libraries inside the Three.js add-ons

A scene may import the add-ons of Three.js, so the editor ships them, with the
libraries some of them bring along in `dist/scene-node/three/addons/libs/`.
They are the files of the Three.js package, unchanged.

- Chevrotain (`chevrotain.module.min.js`): Copyright (c) 2021 the original author or authors from the Chevrotain project; (c) 2015-2020 SAP SE or an SAP affiliate company. License: Apache-2.0. Source: https://github.com/chevrotain/chevrotain
- Draco (`draco/`): Copyright (c) Google Inc. and other contributors. License: Apache-2.0. Source: https://github.com/google/draco
- Basis Universal (`basis/`): Copyright (c) 2016-2026 Binomial LLC. License: Apache-2.0. Source: https://github.com/BinomialLLC/basis_universal
- fflate (`fflate.module.js`): Copyright (c) 2026 Arjun Barrett. License: MIT. Source: https://github.com/101arrowz/fflate
- KTX-Parse (`ktx-parse.module.js`): Copyright (c) 2020 Don McCurdy. License: MIT. Source: https://github.com/donmccurdy/KTX-Parse
- lil-gui (`lil-gui.module.min.js`): Copyright (c) 2019 George Michael Brower. License: MIT. Source: https://github.com/georgealways/lil-gui
- meshoptimizer (`meshopt_clusterizer.module.js`, `meshopt_decoder.module.js`, `meshopt_simplifier.module.js`): Copyright (c) 2016-2026 Arseny Kapoulkine. License: MIT. Source: https://github.com/zeux/meshoptimizer
- WebXR motion controllers (`motion-controllers.module.js`): Copyright (c) 2019 Amazon. License: MIT. Source: https://github.com/immersive-web/webxr-input-profiles
- stats.js (`stats.module.js`): Copyright (c) 2009-2016 stats.js authors. License: MIT. Source: https://github.com/mrdoob/stats.js
- Tween.js (`tween.module.js`): Copyright (c) 2010-2012 Tween.js authors; easing equations (c) 2001 Robert Penner. License: MIT. Source: https://github.com/tweenjs/tween.js
- UTIF.js (`utif.module.js`): Copyright (c) 2017 Photopea. License: MIT. Source: https://github.com/photopea/UTIF.js
- zstddec, with Zstandard (`zstddec.module.js`): Copyright (c) 2020 Don McCurdy; Zstandard (c) 2016-present Yann Collet, Facebook, Inc. License: MIT AND BSD-3-Clause. Source: https://github.com/donmccurdy/zstddec
- potpack (`potpack.module.js`): Copyright (c) 2018, 2025 Mapbox. License: ISC. Source: https://github.com/mapbox/potpack
- MikkTSpace, a JavaScript port (`mikktspace.module.js`): Copyright (c) 2011 by Morten S. Mikkelsen. License: Zlib (its text is at the top of the file). Source: https://github.com/mmikk/MikkTSpace

The Apache License 2.0 is in `LICENSES/Apache-2.0.txt`. "Basis Universal" is a trademark of Binomial LLC.

The MIT License, for the libraries above that name it:

```text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

The ISC License, for potpack:

```text
Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
```

The BSD 3-Clause License, for Zstandard:

```text
Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

 * Redistributions of source code must retain the above copyright notice, this
 list of conditions and the following disclaimer.

 * Redistributions in binary form must reproduce the above copyright notice,
 this list of conditions and the following disclaimer in the documentation
 and/or other materials provided with the distribution.

 * Neither the name Facebook nor the names of its contributors may be used to
 endorse or promote products derived from this software without specific
 prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Mediabunny

CozyClay uses [Mediabunny](https://mediabunny.dev/) to mux recorded WebCodecs
video frames into MP4 files in the browser.

- Copyright (c) 2024-2026 Vanilagy
- License: MPL-2.0
- Source: https://github.com/Vanilagy/mediabunny
- License text: https://github.com/Vanilagy/mediabunny/blob/main/LICENSE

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

## CozyClay license scope

The CozyClay combined work in this repository is distributed under AGPL-3.0-or-later, subject to the transition details in `LICENSING.md`. That license does not replace or relicense Three.js, ARDY, ARDY model checkpoints, the bundled fonts, the character rigs, or any other third-party component.
