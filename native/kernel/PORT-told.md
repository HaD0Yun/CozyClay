# Porting the motion answer to Rust: cc-told

The told group of PORT-FULL.md ports what a motion ask is answered with: the writer's motion tool (every compile's
answer text, rows, pictures and clip file) and what is told after a motion (the writer's scene and request made from
the document, the install into the document, the fit, contacts and gaps on the drawn meshes, the facts, and the result
handed to the kernel's `fulfil`). The motion engine itself is cc-motion's (PORT-MOTION.md), and so are the engine's
own checks and told lines (`engine-simple/checks.js`, `air-told.js`, `legs-told.js`, `line-told.js`:
`cc_motion::m::{checks, air_told, legs_told, line_told}`); this crate calls them. When both lanes are in, a motion
ask is answered by the kernel with no JS engine code: the host keeps only the writer's model session.

This is a parity port: the JS of this tree is the specification. Nothing is improved; a behaviour that looks wrong is
ported as it is and listed under "Ported as it is".

## Call graph

```
 host (JS, kept)                         kernel (Rust, this crate)
 ----------------                        ---------------------------------------------------------------
 fulfilAsks loop  ---- ask, doc ---->   agent/human_kernel_motion  (note, people, toldOf, resultOf)
                                          |-- agent/human_kernel_install  editor: describe, invoke, ops, contactGaps
                                          |     |-- records/*  (Studio record functions an install reaches)
                                          |     |-- studio/tops, first_hit   drawn parts      <-- cc-shape meshes [Drawn]
                                          |     `-- studio/gaps              contact gaps     <-- cc-shape meshes [Drawn]
                                          |-- agent/motion_run   (runMotion: scene, request, install, report)
                                          |     |-- studio/scene, scene_pick, line_objects   the writer's scene
                                          |     |-- agent/motion_request, motion_left, motion_since, motion_kept, motion_leftovers
                                          |     |-- studio/install, take, attach              the install
                                          |     `-- agent/motion_props, motion_engine
                                          |-- agent/motion_fit, motion_sides, studio/contacts, carried   fit, contacts, sides
                                          |-- agent/motion_facts, motion_door (answerOf)                  facts, answer
 writer model session <-- request ---    `-- [Writer] --------------------------------------------.
   (pi/harness.mjs, kept)                                                                          |
   each tool call  ---- args ------->   pi/compile_tool  (one compile's answer)                   |
                                          |-- cc_motion buildClip, checks, air/legs/line told     |
                                          |-- pi/measure -> walk_told reach_why bodies inside gaps held_rows load_rows low_rows palm_rows, lowvis/jumps
                                          |-- pi/told, span, answer_parts, hush, balance, edit, placed, offender, scene_problems, manual_parts, shapes, prompt (features, manual parts)
                                          |-- pi/render, outline, figure     contact sheets (its own CPU rasterizer, PNG)
                                          `-- studio/figure, parts            look body, prop parts
```

The import lines of every module are kept with the map's working notes (outside the repository); the crate's files follow the JS folders: `src/pi`, `src/lowvis`, `src/studio`, `src/agent`, `src/records`.

## Not ported, and why

| JS | why |
|---|---|
| `src/lowvis/pi/harness.mjs` (runScene), `pi/wire.mjs`, `pi/audit.mjs`, `pi/run-counts.mjs`, `bin/agent/motion-writer.mjs` | the writer's model session: model calls, streaming, message cache shaping and the run record's counts. The host keeps the model's driver; the kernel answers each tool call (`Writer` in `src/types.rs`). |
| `pi/prompt.mjs` systemPrompt, specFormat, sectionsOf | the writer's system prompt (its manual), sent once by the host; not a tool answer. The prompt helpers the answers read (features, OFF, manualPart, seenFrames, BODY_SCALE) are ported. |
| `bin/agent/motion-door.mjs` except answerOf, `motion-job.mjs`, `motion-events.mjs`, `motion-telemetry.mjs`, `motion-tasks.mjs`, `motion-design.mjs`, `motion-draft.mjs`, `motion-refit.mjs`, `motion-files.mjs` | the page's tool plumbing: background jobs, turns, drafts, events, run folders on disk. The kernel arm runs a plain turn with no draft (human-kernel-motion.mjs). |
| `src/lowvis/studio/clip-load.js`, `skin.jsx`, `skin-pose.js` | the page's drawing of a clip on three.js: the view group (cc-view). |
| `human-kernel-motion.mjs` kernelMotionOn, useKernelMotion, writerDeps | the switch that sends buildClip to cc-motion from JS; with this crate the build is the kernel's own. |
| `src/lowvis/studio/figure.js` workerName, lookClash, launchValue; `tops.js` drawn | the launch environment and the page's frame clock. |
| the Studio record files (`src/scene-objects.js` 1,281 lines and others) beyond the 14 exports an install reaches | not reached by a motion's install. |

## The oracle (tools/oracle/told, Node 24, no dependency outside the tree)

| command | what |
|---|---|
| `node extract.mjs <recorded-runs dir> <sequences.jsonl>` | the motion tool's call sequences of the recorded writer runs (scene, spec, edit, look in order; a report, missing or install only as present), variant, off, body. No request text, no writer prose. |
| `node oracle-compile.mjs <sequences.jsonl \| pairs.jsonl> <out> [--images] [--shard i/n] [--trace <dir> --trace-every N --pool N]` | the JS motion tool over every call: `out/seq/<k>.json` (each call's answer less its timings and paths), `out/img/*.png`, `out/index.json` |
| `node oracle-answer.mjs <facts pairs.json> <out> --bin <cozykernel> [--set] [--shard i/n] [--trace ...]` | the JS answer of the kernel arm (fulfilAsks) per pair: the writer's request and scene, the fulfil ops and result, the kernel's answer text, the drawn parts and the contact gaps with the meshes they measured (`out/meshes/<sha256>.json`) |
| `node join.mjs <out> <shard out>...` | joins shard outputs |
| `node select.mjs <traces> <pool dir>... [--most 16]` | module traces from the pools: `<traces>/<folder>/<module>/<function>.json` (cc_motion::trace's form), round robin over the records |

Traces are taken by the motion oracle's tracer (`../trace.mjs`: each pooled call slimmed to what it read and replayed
alone before it is kept) in runs of their own (`--trace --trace-every N --traced-only`). A traced run's outputs are not
the oracle's: a replay may change a module's state (measured: on the answer corpus, 25 of the 94 traced pairs answered
other contacts and gaps lines, all through motion-fit.mjs's Maps), so motion-fit.mjs is not traced and every oracle
output below comes from a run without `--trace`.
| `node compare.mjs <out a> <out b> [--report f]` | record by record, "the same" below; exit 0 when all are the same |
| `node stubs.mjs crates/cc-told [--force]` | writes the module stubs, their trace adapters and `tests/traces.rs` (a module file that exists is kept) |

"The same" (compare.mjs): text a model reads (an answer's text, told lines, errors, refusals, the request and scene
text, the kernel's answer text) the same characters, after one mask: the build's wall time in a compile answer's first
line (`build 12.3 ms`); numbers within `1e-5 * max(1, |a|, |b|)`, NaN only with NaN; booleans, null, key sets and
array lengths exactly; images the same count and size and the same decoded pixels, or within the picture measure of
PORT-FULL.md 4 (counted apart); the clip file the same sha256 with its `stats.buildMs` written as 0. The answer
oracle writes its run's wall time (`tookSeconds`) and stamps (`YYYYMMDD-HHMMSS-xxxx` in run names) as `#`.

Corpora and oracle outputs live outside the repository (their folders are named in the lane briefs): see "Measured" at
the end.

## Crate layout and who writes what

| path | what | written by |
|---|---|---|
| `src/lib.rs`, `src/*/mod.rs`, `src/types.rs`, `tests/traces.rs`, `Cargo.toml` | modules, shared types (`Drawn`, `Writer`), the trace test | map, read only for the lanes |
| `src/<folder>/<module>.rs` | one JS module: typed stubs (`todo!`, JS values in, `Res<JsVal>` out), its trace adapters | the module's lane |
| `src/bin/told-compile-oracle.rs` | the Rust runner writing oracle-compile.mjs's files | told-compile |
| `src/bin/told-answer-oracle.rs` | the Rust runner writing oracle-answer.mjs's files | told-answer |
| `tests/<lane>_*.rs` | a lane's own tests | that lane |

Shared types: `cc_motion::js::JsVal` (JS values, key order kept), `cc_motion::types::{Res, Thrown}`,
`cc_motion::trace::{Call, Adapter, check_module, answer}`, and `src/types.rs`. Rules for a lane: write only its scope;
keep the signature of a function the other lane calls (below); a function only its own modules call may be retyped
(its adapter follows); transcendental math only through `cc_motion::math`; no new dependency (a need goes into
"Interface needs"). A stub of the other lane answers inside a trace check with what the JS call recorded
(`cc_motion::trace::answer("<module key>.<fn>")`), so neither lane waits for the other module by module.

Calls across lanes (keep these signatures): told-compile gives `studio/figure` figureOf lookBody bodyScale
standingHeight scaleOf takeScaleOf carriedOver scaleRoom; `studio/parts` mergeParts propParts atCentre;
`pi/shapes` sceneShapes withShapes shapedIds; `pi/placed` hasMissingLine fieldsOf; `pi/prompt` features OFF;
`pi/compile_tool` createCompileTool (the tool the writer calls). told-answer gives `studio/line_objects` lineBoxes
lineSegments studioLines (render.mjs draws lines with them); `studio/scene` studioScene (prompt.mjs reads it).

## Lanes

| node | title | scope (write only these) | JS (lines) | measure | depends on |
|---|---|---|---|---|---|
| told-compile | The writer's motion tool: compile answer, told rows, contact sheets | `native/kernel/crates/cc-told/src/pi/*.rs` except `mod.rs`, `src/lowvis/jumps.rs`, `src/studio/figure.rs`, `src/studio/parts.rs`, `src/bin/told-compile-oracle.rs`, `tests/told_compile_*.rs` | pi: compile-tool 261, measure 302, told 153, span 85, answer-parts 35, scene-problems 52, manual-parts 35, hush 46, balance 195, low-rows 60, inside 264, edit 75, shapes 44, placed 40, offender 53, bodies 258, gaps 91, walk-told 69, reach-why 65, held-rows 86, load-rows 56, palm-rows 26, instances 37, prompt 187 (less the system prompt), render 271, outline 39, figure 51; lowvis/jumps 57; studio/figure 91, studio/parts 77 = 3,161 | traces, then the whole: `node oracle-compile.mjs` JS vs `told-compile-oracle` on the sequences and the pairs, `compare.mjs` | none |
| told-answer | What a motion ask is answered with: scene, request, install, fit, gaps, facts, fulfil | `native/kernel/crates/cc-told/src/studio/*.rs` except `mod.rs`, `figure.rs`, `parts.rs`; `src/agent/*.rs` except `mod.rs`; `src/records/*.rs` except `mod.rs`; `src/bin/told-answer-oracle.rs`, `tests/told_answer_*.rs` | studio: scene 228, scene-pick 37, line-objects 53, take 57, attach 98, install 287, contacts 262, carried 42, gaps 137, tops 130, first-hit 126; agent: motion-fit 271, motion-sides 57, motion-facts 83, motion-props 72, motion-request 45, motion-left 17, motion-since 55, motion-leftovers 66, motion-kept 72, motion-engine 40, motion-run 308, human-kernel-install 235, human-kernel-motion 281 (less the engine switch), motion-door answerOf (1 of 302); records: the 14 reached exports (about 400 of 2,254 lines) = about 3,500 | traces, then the whole: `node oracle-answer.mjs` (plain and --set) JS vs `told-answer-oracle`, `compare.mjs`; meshes and parts read from the oracle's files ([Drawn]) until cc-shape | none (its whole run calls told-compile's tool only through the recorded writer: the oracle records the compile it replays) |

Commands (from `native/kernel`, `T` the traces folder select.mjs wrote):
- a module: `CC_TOLD_TRACES=$T cargo test -j 2 -p cc-told --test traces -- --exact <folder>_<module>` prints
  `<key>: F traced functions, N of N samples pass`;
- the whole (lane): run its Rust oracle into a fresh out dir and
  `node tools/oracle/told/compare.mjs <JS out> <Rust out> --report <file>` on the same machine as the JS out.

## The pass line

1. Each lane: every module of its scope passes its traces (functions not traced are checked by the whole).
2. Each lane: its whole oracle against the JS one on the full corpus, `missing 0`, and every record the same by the
   rule above, except records whose first difference is traced back to a cc-motion difference (a clip that differs:
   PORT-MOTION.md's 32 of 1,788 last-bit pairs) or, for images, a pixel difference within the picture measure; each
   such record is listed with its cause. The floor beside it: the same JS on the Mac and on the box (to be measured
   by the lanes on their machines: `compare.mjs` of two JS outs).
3. Text a model reads: byte for byte (the build's wall time masked).

## Ported as it is (found at the map)

- The compile answer's first line holds the build's wall time (`build 275.6 ms`), and the clip file `stats.buildMs`:
  the port writes its own time there; the comparer masks it.
- `pi/render.mjs drawSheet` returns its own wall time (`ms`); the sheet's pixels and PNG are the output.
- The PNG of a sheet is deflated by Node's zlib at level 3: the port's PNG bytes may differ (no deflate crate is
  permitted yet); the pixels are compared.
- The run name `agent-<stamp>-<4 hex>` and `tookSeconds` are wall clock and random.
- Rule 1 and 2 items in the JS, kept: compile-tool.mjs `MOVERS` (carry, hold, release, place: the verbs that set
  `moves`), `NO_ASSIST` (a fixed sentence), manual parts told on use (manual-parts.mjs, prompt.mjs manualPart: the
  manual's detail per verb), the per-kind told rows of measure.mjs (walk, reach, hold, load, lift, inside, balance).

## Interface needs

- cc-shape: per scene object row, the triangle soups the Studio draws (buildSculptGroup; a sphere 0.5 m of 28 x 18
  segments and a 1 m box for stand-ins are three.js primitives the answer lane makes itself) and the drawn parts
  (tops.js objectParts runs on them here). `src/types.rs` `Drawn` is the seam; the last lanes give it cc-shape.
- PNG deflate: `miniz_oxide` (MIT OR Zlib OR Apache-2.0) would give compressed PNGs; until it is added the port may
  write stored (uncompressed) deflate blocks, which decode to the same pixels.
- Kernel wiring (last lanes): a kernel method for the writer's tool calls (one compile tool per writer session), and
  `fulfil` answered by cc-told (today the JS hands `told` and `ops`); `bin/agent/human-kernel-motion.mjs` then calls the
  kernel for each step (a harness patch goes to the notes of the lane that needs it).
- frame.rs: none (this group draws no frame; the contact sheets have their own rasterizer in render.mjs, ported as it is).

## Measured (2026-12-08, JS of this tree, commit 42fbf925)

Corpora (outside the repository; request texts and writer prose never read or kept):

| corpus | from | size |
|---|---|---|
| compile sequences | every recorded writer run's motion tool calls (`extract.mjs`): 2,326 logs, 189 runs from a kept motion left out, 476 duplicates, 3 with no call | 1,658 sequences, 8,343 calls (scene 3,527, spec 3,339, edit 7,132, look 5,514, report 663 arguments) |
| compile pairs | the motion map's 1,788 (def, spec) pairs, one first compile each | 1,788 calls |
| answer pairs | the 024c facts corpus, 281 (scene, spec) pairs, plain and `--set` | 2 x 281 asks |

JS outputs (oracle-compile.mjs on the box, Linux x86_64, Node 24.22.1; oracle-answer.mjs on the Mac, arm64, Node 24.22.3):

| output | records | what is in it |
|---|---|---|
| compile sequences | 1,658 sequences | 8,343 answers: 7,719 ok, 623 rejected, 1 placed; 21,458 contact sheet PNGs |
| compile pairs | 1,788 | 1,783 ok, 5 rejected (the 5 engine refusals of PORT-MOTION.md) |
| answer plain | 281 | 281 installed with told fields, 4,894 install ops, 262 contact gap queries, 2,781 mesh files |
| answer --set | 281 | 281 installed, 4,894 ops, 262 gap queries, drawn parts of 1,068 objects, 3,691 mesh files |

Self-proof, the same JS run twice on the same machine, compare.mjs: answer plain 281 of 281 the same and answer
`--set` 281 of 281 (and byte-equal files, `diff -r`: 0); compile pairs 298 of 298 (a second run of shards 0 and 6 of
12); compile sequences 56 of 56 (a second run of every 30th sequence, with pictures: every image the same pixels); and
8 of 8 sequences (25 calls) on the Mac. The second compile runs are a part of the corpus, not all of it: a whole
sequence run took 50 min on six box cores.

Traces (select.mjs, at most 16 samples a function): 1,568 samples of 98 of 110 exported sync functions.
told-compile: 68 of 74 functions, 1,088 samples; not traced: `pi/edit applyEdit`, `pi/offender compile` and
`offender` (their replay alone does not give the recorded result), `pi/render drawSheet` (its result holds its wall
time), `encodePng` and `stackSheets` (over 6 MB): the whole oracle checks them (answers, images). told-answer: 30 of 36,
480 samples; not traced: `agent/motion-fit` (module state, above) and `studio/contacts auxOf` (no call in the corpus);
async functions (install.js, motion-run.mjs runMotion, human-kernel-*.mjs) have no trace: the answer oracle checks them.
Before the lanes start every stub is `todo!`: 0 of 1,568 samples pass (`cargo test -p cc-told --test traces`
reports each module "not ported").

## Lane told-compile: the writer's motion tool (written by that lane)

What is ported (crate `cc-told`): every module of the lane's scope (`src/pi/*.rs` but `mod.rs`, `src/lowvis/jumps.rs`,
`src/studio/figure.rs`, `src/studio/parts.rs`), and `src/bin/told-compile-oracle.rs`, which writes oracle-compile.mjs's
files (`seq/<k>.json`, `img/*.png` with `--images`, `index.json`; `--threads N` runs sequences side by side, `--ks`
picks records, `--keep` keeps the tool's own scratch folder, `TOLD_TIMES=1` prints each call's timings). The motion tool
is `pi::compile_tool::CompileTool` (`new(options)`, `call(args)`, `prepare()`, `set_shapes(next)`); `create_compile_tool`
keeps the stub's signature and answers the JS object's method names (a JS value cannot hold the tool's state).
`pi/jsx.rs` (declared from `pi/instances.rs`, the module lists being the map's) holds what the modules share to read
JS values as the JS does: a stable sort with a JS comparator, String sorting, strict equality, JSON text.

Read from the JS tree at build time, as the JS reads it at run time: `src/lowvis/engine-simple/engine.js` (the ON USE
paragraphs, manualPart), `src/lowvis/looks/drawn-solids.js` (the looks' solids, inside and body rows),
`src/motion-v4/render/font.js` (the label font) and, for where an engine refusal is thrown, the `new Error` templates of
ten `src/lowvis/engine-simple/*.js` files (offender.rs `where_of`). A copy of the tree must keep these paths.

Ported as it is (lane told-compile):
- The JS answer names the JS file and line an engine error was thrown at (`engine error: <words> (src/lowvis/...:<line>)`,
  read off the JS stack). The port has no JS stack: a refusal is matched to the `new Error` template of the engine
  source it reads as (the one with the most literal text), and gets that file and line; a JS TypeError (no template)
  gets none, and its words are cc-motion's own (PORT-MOTION.md), so such an answer differs.
- The offender search stops at 3 s of wall time or 60 builds (offender.mjs): on the same input a faster or slower build
  can try more or fewer actions, and the line differs.
- The first answer line and the clip file's `stats.buildMs` hold the build's wall time; `drawSheet` gives its own `ms`.
- The PNG of a sheet is written with stored (uncompressed) deflate blocks (no deflate crate is permitted): the bytes
  differ from Node's level 3 stream, the decoded pixels are the same.
- `checkLines` and the compile's spikes compare told rows by identity in the JS (`before.includes(t)`,
  `checks2.hushed.includes(t)`); the port compares by value (two told rows of equal value are treated alike).
- `bodies.mjs` writes `cut` on the build's ride entries (`r.cut ??= heldFrom(...)`); the port writes it too (on the
  answer's own copy of aux), so a later ride row of the same aux reads it as the JS does.
- Rule 1 and 2 items, kept: compile-tool `MOVERS` (carry, hold, release, place) and `NO_ASSIST`; manual parts told on
  use (manual-parts, prompt manualPart); the per-kind told rows of measure (walk, reach, hold, load, lift, inside, gap,
  body, balance, low, palm, jump, ride, seat, cut, release); the figure's box parts (pi/figure.rs FIGURE_PARTS: a visor,
  a nose, toe caps and knuckles); prompt's `BODY_SCALE` limits (0.2 to 3, copied from src/studio-elements.js).

Interface needs (lane told-compile):
- render.rs draws a clip's lines with told-answer's `studio::line_objects::line_boxes`; while that is a stub (it panics)
  it computes the same boxes itself (`render.rs line_boxes`, the JS of line-objects.js lineBoxes). After the join the
  stub answers and the local copy is not reached; the last lanes remove it.
- A kernel method for the writer's tool calls (one CompileTool per writer session): the host sends each call's args
  and gets the record and its PNGs (`CompileTool::images`).

Review (lane told-compile): the runner also reads a record's `kept`, `bodies` and `shapes` (the tool's options of those
names), so generated records reach the kept motion, Studio bodies and Studio drawn shapes, which the recorded corpus never
gives. Measured over the recorded corpus and two generated sets (every other variant, each switchable flag off, kept,
bodies, shapes): every remaining difference comes from cc-motion (aux last bits, the clip it builds, its error words and
its TypeErrors with no JS throw site) or from the offender search's wall-time limit; with that limit lifted on both sides
the offender answers are the same.

## Interface needs (told-answer lane)

- cc-shape: the answer lane draws its own stand-in soups (three.js box and sphere primitives, ported in
  `agent/human_kernel_install.rs`) and takes every other object's triangle soup and drawn parts through the `Drawn`
  seam. The runner fills `Drawn` from the JS record (`OracleDrawn`); the last lanes give it cc-shape. `studio/tops.rs`
  (objectParts, objectTops) and `studio/first_hit.rs` (firstHit, with the three.js 0.187 math and Mesh.raycast it
  reads) are ported over an object's three.js tree as a plain value (the node form is in `tops.rs`'s head); cc-shape
  hands that tree (meshes with their positions, index, draw range, groups, material sides, local transforms, names
  and sculpt part ids). Checked against generated traces (sculpt recipes of the objects corpus and three.js
  primitives, random places, turns, scales, options and node flags): 476 of 476 samples, and 182 of 182 on trees up
  to 1.5 M floats. The whole answer oracle does not reach them yet: its drawn parts come in whole through `Drawn`.
  withTops and firstHit answer functions and have no trace: a host calls `object_tops` / `object_parts` per row and
  `FirstHit` per mesh set.
- told-compile: figure, parts, missing-line and scene-shape calls go through `jsx::other_lane`: the told-compile
  function first, its trace answer next, and the local copy in `studio/told_compile_local.rs` last. That file goes
  once told-compile lands.
- Writer: a writer reports each compile in its `compiled` list; `final.clip` is the parsed clip. The runner's replay
  writer rebuilds the clip with cc-motion (`m::engine::build_clip`), so a cc-motion last-bit clip difference shows as
  a differing `motionTake` track.
- Kernel wiring: `fulfil` answered by cc-told (`agent::human_kernel_motion::fulfil_asks_v` over the `Kernel` trait,
  which today speaks the `cozykernel serve` JSON-line protocol), so `bin/agent/human-kernel-motion.mjs` can call the
  kernel per step instead of handing `told` and `ops`.
- Number text: `cc_doc` number formatting rounds a last-digit tie up, where JS `Number#toString` picks the even
  digit; `jsx::js_num` does the JS rule. A shared formatter should take it.
- Gaps: contact gaps emulate three-mesh-bvh 0.9.16 (MIT) build and shapecast order, because the JS reads a triangle's
  normal by its tree slot (a JS bug kept as it is); a kernel-side gap query must keep this order or the bug's fix must
  land in both.

## Bound in the kernel (lane told, round 5)

The kernel answers what this group ports; the host keeps only the motion writer's model session.

```
 host (Node)                                   kernel (cozykernel serve, crate cc-kernel src/told.rs)
 eval -> fulfilAsks ---- answer {words, ...} -> fulfil_asks_v (cc-told) over the session itself
                    <--- writer {ask, args} ----   (stops where the writer would run: WRITER_PENDING)
 runScene (model) -- compile.call {args} ------>  CompileTool (cc-told) -> cc_motion build, checks, told, sheets
                  <-- answer, state ------------
                    ---- answer {writer: {ask, name, result}} -> same steps again, writer = the record,
                                                    install, fit, gaps/parts on cc-shape meshes (ShapeDrawn),
                                                    facts, the session's own fulfil
                    <--- answered [{ask, answer}] -
```

- `Drawn` is answered by crate cc-shape (`told.rs` `ShapeDrawn`): `buildSculptGroup` in its flat mode, the group
  read as tops.js reads it (parts) and as gaps.js partsOf reads it (soups, float32, the three.js matrix order).
- `fulfil_asks_v` passes `memoryKey` as the JS does (`key`, the session's name when none is given; before, a missing
  key reached runMotion as none, which no oracle run met). `run_motion_v` takes the first step's run name
  (`motion_run::name_next`). `CompileTool::state` gives the host the JS tool's `state` fields.
- Removed with the binding: `bin/agent/human-kernel-install.mjs`; in `human-kernel-motion.mjs` the JS answer path
  (runMotion, the door, the install editor, toldOf, peopleOf, noteOf, afterNote, writerDeps) and the switch
  `COZYCLAY_KERNEL_MOTION` with the JS engine fallback (`useKernelMotion`); the host's JS recipe path
  (`prepareSculpt`, `readRecipeText`, `refusedText`, the JS branch of `prepareRecipes`) and `COZYCLAY_JS_SHAPES`.
  `src/lowvis/pi/harness.mjs` takes `compileTool` and loads the JS tool only without it.
- Still JS and still imported (the Studio page's motion tool, not the kernel arm): `bin/agent/motion-door.mjs`
  (agent-routes.mjs), `motion-run.mjs` (motion-door, lowvis-turn, motion-refit), `motion-fit.mjs`, `motion-facts.mjs`,
  `motion-request.mjs`, `motion-engine.mjs`; `src/lowvis/pi/compile-tool.mjs` (harness.mjs without a tool,
  motion-refit.mjs); `src/lowvis/studio/install.js`, `gaps.js`, `tops.js` (src/App.jsx, motion-run.mjs). The writer's
  system prompt (`pi/prompt.mjs`) is still made in the host and loads engine-simple constants (no build).
- Oracles on the bound kernel: `crates/cc-kernel/src/bin/told-answer-kernel.rs` (the answer oracle's files, with
  ShapeDrawn, in process or `--via-kernel`) and `told-compile-kernel.rs` (each sequence through `compile.*` and in
  process, call by call). `tools/oracle/told/oracle-answer.mjs` runs the removed JS with `--tree` at commit 7ce50923.

Changed, not equal (THE POLICY of the round; each text stays true):
- A half of a UTF-16 pair in a recipe answer (a `\u` escape of one, a text cut inside a pair, a JSON error quoting one)
  is U+FFFD; a quoted half the JS writes as the six characters `\udXXX` is U+FFFD too, so a text cut at 900 units runs
  5 units further. Measure: the answer is well-formed Unicode; every other character the same.
- A JS TypeError's refusal names no JS file and line (the kernel has no JS stack): `engine error: Cannot read
  properties of undefined (reading 'body')` without `(src/lowvis/engine-simple/engine.js:270)`.

Measured on the bound kernel (2026-12-09; detail outside the repository):

| measure | result |
|---|---|
| answer, 281 pairs plain / --set, through `answer` | 281 / 281 and 281 / 281 the same as the JS; --set in process with ShapeDrawn: 281 / 281 with parts and gaps |
| writer's tool, pairs 1,788 / sequences 1,658, against the JS of the Mac (review: box run, 7 + 4 threads) | 1,787 / 1,788 and 1,584 / 1,658; the 74: the offender search's 3 s wall-time limit 39 (machine and load dependent on both sides), a TypeError's JS file:line left out 31 (9 of them also the offender limit), a null hip read through air.js keyed 1, clip bytes only 2, rope sag 1 |
| writer's tool through `compile.*` against in process | pairs 1,788 / 1,788; sequences 8,267 / 8,343 calls, the rest the offender time limit under load |
| recipe needs 28,658 | none left to the host; 28,108 byte for byte, 550 the U+FFFD change only |

cc-motion, ported where the JS throws first (review of lane told; each the JS's own words, without its file:line):
- `mass.moveInside` reads `inward` only when the point is less than the margin inside, as the JS: a NaN point answers
  [0, 0] (the build then fails "non-finite value" as in the JS) in place of the earlier `mass.moveInside: no edge`.
- A pose's `tilt: null` throws reading `o.tilt[0]`; an array field's key of value null (`hip: null`) throws in mixV;
  a foot target with no `at` throws in qRotate; a prop event of a prop the scene lacks names the field the JS reads
  first (`grips`, or `holder` for a place, `setting 'grips'` for a carry from every hand).
- Left: `hip: null` read first through air.js `keyed` (the lowering of the hips): the Rust callback cannot carry a
  throw, so the build ends on "non-finite value" where the JS throws (1 sequence).

## Lane lowvis-page: the callers of src/lowvis/studio bound to the kernel

The files of `src/lowvis/studio/` keep their names and exports as glue; each export is one call of the viewport module
(`crates/cc-viewport/src/lowvis_studio.rs`, over this crate's `studio/*.rs`; page and Node glue
`src/kernel/lowvis-studio.js`, values in the tagged JSON of cc-motion `js.rs`, so Map, Set and typed arrays keep their
shape).

| JS file | now | kernel |
|---|---|---|
| `install.js` | glue | `lowvis.install`, `lowvis.addStandIn` (the host runs each editor action the kernel names: every call runs the install again with the receipts so far and answers the next step or the result), `lowvis.standInOf`, `lowvis.placeSetLater` |
| `scene.js` | glue | `lowvis.studioScene`; `POINT` from `lowvis.studioTables` |
| `contacts.js` | glue | `lowvis.contacts` { fn, args }; `auxOf` rebuilds with cc-motion's engine, not engine-simple |
| `parts.js`, `line-objects.js` | glue | `lowvis.parts`, `lowvis.lines` (`studioLines` answers row indices, the glue makes the Set of rows) |
| `figure.js` | launch reads in JS (environment, handed value, worker name); body reads glue | `lowvis.figure` { fn, args }; `standingHeight` takes the launched look (`figure.rs` `standing_height_in`) |
| `clip-load.js` | fetch in JS; check and frame glue | `lowvis.clipUsable` (lowvis_viewer.rs `clip_usable`), `lowvis.clipFrame` |
| `tops.js`, `gaps.js` | glue already (cc-measure page.rs) | unchanged |
| `carried.js`, `scene-pick.js` | deleted (only contacts.js and scene.js imported them) | `studio/carried.rs`, `studio/scene_pick.rs` |
| `src/motion-v4/render/font.js` | deleted; `src/lowvis/pi/render.mjs` imports `src/kernel/font-kernel.js` | wasm export `paint_label` (web.rs) over `font.rs` |
