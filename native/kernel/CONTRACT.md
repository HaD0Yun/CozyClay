# Scene kernel contract (round 1: box projects)

Contract version 1 (`cc_kernel::CONTRACT_VERSION`). This file, the public signatures of the crates and the fixtures are
the shared ground of four lanes that work in parallel. A lane fills bodies. A lane that must change a shared signature,
a JSON shape or a sentence of this file says so in its handoff, names the section, and changes this file in the same
commit.

Round 2 (human projects: rig figures, installed takes, body facts, the motion request, threaded frames) is
CONTRACT-HUMAN.md beside this file; it adds crate `cc-body` and `fixtures-human/` and changes nothing below.

Contents: 1 Scope · 2 Who owns the scene · 3 Workspace and write scopes · 4 Document model · 5 The kernel block ·
6 Scene language · 7 Session API · 8 Observation · 9 Facts · 10 Camera model · 11 Render look · 12 Transactions and
journal · 13 Error model · 14 Determinism · 15 Surfaces · 16 Fixtures and proofs · 17 Open questions · 18 What the core
lane added and settled · 19 What the ui lane added and settled

## 1 Scope

One Rust kernel owns a project's scene: the document, a small declarative scene language, transactional snapshots that
outlive a turn and a restart, measurements computed from the document's data, and a CPU renderer. It ships as a native
binary (the agent and the tests need no browser) and as a WASM module (the same kernel inside the Studio page). The
Studio UI stays what it is and becomes a view and editor of the kernel's document.

Round 1 interprets box projects (`form: "box"`): objects made of plain boxes, box people with pins and postures, shots
with camera keys, the timeline. Everything else in a document (rig characters and their motion, other object kinds,
lights, follow and rail cameras, other scenes, workflow, assets) is carried through unchanged and in order, and the
kernel names what it did not measure (section 9, kind `notMeasured`).

The JavaScript language (`bin/agent/box-script.mjs`) and tools stay in the tree in this round: the old arm and the
regression need them, and the Rust language is proven equal to the JavaScript one script by script (section 16).

Root rules this contract leans on, by number: the kernel adds no word, record or code for one object, one motion or
one scene (1, 2); a fact is a neutral measurement and never an instruction (6); every answer names what was not done or
not measured, and a body that is not written answers `NOT_BUILT`, never an empty success (7); what worked on the base
still works, because the old path is untouched and the new one is compared with it on the same scripts (10). Strained:
rule 3 (the kernel is new pre-built machinery; it earns its place only where the page was needed before) and rule 4
(framing a shot from a size word is engine work the base already did; it moves, it does not grow).

## 2 Who owns the scene

- There is exactly one owner of a document at a time. The owner holds the truth, gives out revisions and deltas, and
  is the only writer.
- When a native kernel session exists for a project (the agent sidecar started `cozykernel serve` and opened the
  project), that session is the owner. A Studio page is then a follower: it holds a copy, applies deltas
  (`delta { since }`), and sends each of its own edits as a `patch` with the revision it was made on. A refused patch
  (`CONFLICT`, `INVALID_ARGUMENT`) leaves the page's copy to be put back from the next delta.
- With no sidecar, the WASM kernel inside the page is the owner; the page's UI edits are the same `patch` calls,
  made in-process.
- Ownership moves by handing over the document: the new owner `open`s `doc()` of the old one (and, where a journal
  is kept, its journal directory), and the old one is closed. Two owners of one project at once is a caller's error
  the kernel cannot see; the host lane keeps one owner per project.
- Human (rig) projects and rig characters keep the Studio's old path. In a box project that also holds a rig
  character, the page keeps drawing and editing that character as today and sends the row to the owner as a `patch`;
  the kernel stores it and does not interpret it.

## 3 Workspace and write scopes

```
native/kernel/
  CONTRACT.md  Cargo.toml  Cargo.lock
  crates/cc-doc      document, JSON, math, typed views, ops, store, journal, probe trait, error
  crates/cc-lang     the scene language: declare, eval, scene_as_script
  crates/cc-measure  facts, placements, rest heights, cameras
  crates/cc-render   CPU rasteriser, PNG
  crates/cc-kernel   Session and Kernel: the JSON protocol every surface calls
  crates/cc-cli      native binary `cozykernel`
  crates/cc-wasm     cdylib for wasm32-unknown-unknown
  fixtures/          shared ground truth (section 16)
  tools/             same-surfaces.mjs
```

Dependencies point one way: cc-doc <- cc-lang, cc-measure <- cc-render; cc-kernel uses all four; cc-cli and cc-wasm
use cc-kernel. cc-lang does not depend on cc-measure: it asks through `cc_doc::probe::SceneProbe`, which cc-measure
implements (`cc_measure::Probe`) and cc-kernel hands over. One outside crate, `libm` (MIT), pure Rust.

Write scopes of the lanes (disjoint):

| lane | writes | reads only |
| --- | --- | --- |
| core | `crates/cc-doc/src/{store,journal,ops}.rs` and new files beside them, `crates/cc-lang/**`, `crates/cc-kernel/**` | the rest |
| measure | `crates/cc-measure/**`, `crates/cc-render/**` | the rest |
| host | `crates/cc-cli/**`, `bin/agent/**`, the build scripts in `package.json`, new files of the measuring harness (outside this repository) | the rest |
| ui | `crates/cc-wasm/**`, `src/**`, `public/**` | the rest |

Owned by the contract and changed only with a note in the handoff: `CONTRACT.md`, `Cargo.toml`, `Cargo.lock`,
`fixtures/**`, `tools/**`, and in cc-doc `json.rs`, `math.rs`, `model.rs`, `probe.rs`, `error.rs`, `lib.rs`. A lane
that needs a new view field or a math function adds it there in its own commit and says so; additions are fine,
changes of an existing signature need the note. Each lane keeps its tests inside its own crates
(`crates/<crate>/tests/`). `.gitignore` already ignores `native/kernel/target/`. The committed `.wasm` file and where
it lives under `src/` or `public/` is the ui lane's; the `package.json` scripts that build it are the host lane's (the
two agree on the path: section 15).

## 4 Document model

The document IS the project file the Studio saves and loads (`.cclayproject`): `src/project.js:307`
`createProjectDocument` writes it, `src/project.js:362` `readProjectDocument` reads it. The kernel holds it as a
`cc_doc::json::Value` (objects keep their fields and order; numbers are written as JavaScript writes them), so
`Document::parse(text).to_json_pretty()` is byte for byte `JSON.stringify(JSON.parse(text), null, 2)` for every
document without integer-like keys (a JS engine moves such keys first; the kernel keeps them where they were written).
Typed views (`cc_doc::model`) are decoded on request and are read-only; every write goes through `cc_doc::ops` or the
language on the `Value`.

Accepted: project `version` 5, `scenes.version` 5, `shotDocument.version` 8 (or `shotDocument: null`). Older files are
migrated by the Studio's reader before they reach the kernel; newer ones are refused (`INVALID_DOCUMENT`).

### 4.1 Envelope (`src/project.js:324-336`)

| field | kernel | note |
| --- | --- | --- |
| `app` "cozyclay", `kind` "project", `version` 5 | checked | |
| `form` | read (`Document::form`) | "box" or "human" (`src/scene-form.js:8`); absent reads as "human"; never changed by an edit |
| `name`, `castStyle`, `savedAt`, `workspace`, `workflow`, `resources` | carried | `patch` op `project` may set `name` |
| `scenes.activeSceneId`, `scenes.scenes[]` | the active scene is interpreted (`src/scenes.js:366` activeSceneIndex: the named one, else the first); other scenes are carried | |
| any other field | carried, in place | |

A scene is `{ id, name, objects, shotDocument, stage }` (`src/scenes.js:334`).

### 4.2 Object record: `scene.objects[]` (`src/scene-objects.js:971` normalizeSceneObject, `:485` createSculptObject)

View: `cc_doc::model::ObjectRecord`. Metres and degrees.

| field | type | meaning |
| --- | --- | --- |
| `id` | string | unique among objects; kernel-made: `sculpt-k<n>` |
| `name` | string | the script name for a thing a script declared |
| `renderer` | string | "sculpt" is the only kind interpreted |
| `x` `y` `z` | number | the object's origin: for a thing, the middle of its underside. Limits +-240 (`src/world-scale.js:15`) |
| `rot` `rotX` `rotZ` | degrees | yaw, pitch, roll, applied as an XYZ Euler turn (`src/box-person-probe.js:12` recordMatrix). Yaw 0 faces +z and grows toward +x. Stored wrapped into [-180, 180), so 180 is stored -180 (`src/scene-objects.js:53` wrapAngle) |
| `scaleX` `scaleY` `scaleZ` | number | multiply the recipe; a script writes 1 |
| `color` | "#rrggbb" | the record's tint; a part's own `color` wins. A script writes "#c2c6c8" |
| `parent`, `path`, `attach` | id / object / object or null | group parent, travel route, bone carrier: not null means placed per frame; the object is carried and not interpreted |
| `hidden` | bool | a hidden object is not in the set and not drawn |
| `recipe` | `{ version: 1, parts: [...] }` | `src/sculpt-recipe.js:135` normalizeSculptRecipe; at most 48 parts, a size from 0.001 to 240 (`:26`) |
| `recipe.parts[]` | `{ id, shape, size [w, h, d], position [x, y, z], rotation [rx, ry, rz], color, roundness }` | `position` is the part's MIDDLE in the object's frame; a script writes `id` "b1", "b2", ..., `shape` "box", `rotation` [0, turn, 0], `roundness` 0.1 (the Studio's default, `src/sculpt-shapes.js:97`) |
| `footprint { width, depth }`, `height` | number | the recipe's standing box (`src/sculpt-recipe.js:316` sculptStandingBox); the Studio measures them again on load, the kernel writes them from the same rule |
| anything else | carried | |

Interpreted (`ObjectRecord::interpreted`): renderer "sculpt", every part a plain box (`shape` "box" and no field beyond
id, shape, size, position, rotation, color, roundness), no parent, route or carrier. The kernel treats a plain box as
its declared flat box: `roundness` is not interpreted. Today's page measures the drawn mesh, whose edges are rounded by
`roundness x min(size) / 2`; within that radius of an edge a JS fact and a kernel fact may differ. This is the one
place where "from the document's data" and "from what the page drew" part; the measure lane reports each difference
it finds on the fixtures.

### 4.3 Cast row: `scene.stage.characters[]` (`src/scenes.js:131` createCharacterEntry)

View: `cc_doc::model::CharacterRecord`.

| field | type | meaning |
| --- | --- | --- |
| `id` | string | kernel-made: `character-k<n>` |
| `model` | string | "proxy-figure" is a box person (`src/scenes.js:49`), the only kind interpreted |
| `posture` | "stand" / "sit" / "lie" | at frame 0 |
| `x` `z` | metres, +-240 | the pin spot at frame 0 |
| `y` | metres, 0..240 | height of the pin over the floor at frame 0; a sitting or lying person given no height rests on what carries most of it (section 6.3) |
| `rot` | degrees, wrapped as an object's | facing at frame 0 |
| `scale` | 0.2..3 | multiplies the box |
| `tint` | "#rrggbb" or null | the box's colour |
| `hidden` | bool | not measured, not drawn |
| `layer.waypoints[]` | `{ id, frame, x, z, heading, posture?, y? }` | the pins, sorted by frame (`src/domains/cast.js:432`). `heading` degrees or null (faces the way it arrives); `posture` holds from the pin on; `y` the pin's height. At most 32 (`src/timeline-defaults.js:5`); x and z within +-11 (`src/domains/cast.js:332`) |
| `parent`, `pose`, `identityImage`, `subject`, `ikEdits`, `motionTake`, `look`, `placementKeys`, anything else | carried | a kernel-made row writes the defaults createCharacterEntry writes, in its field order |

The box of a person, metres at scale 1, in its own frame (x to its right, +z the way it faces, y over the pin):
stand `[-0.25, 0, -0.11]..[0.25, 1.7, 0.11]`, sit `[-0.25, 0, -0.11]..[0.25, 0.9, 0.11]`, lie
`[-0.25, 0, 0]..[0.25, 0.22, 1.7]` (`src/proxy-figure-shape.js:7-21`). World point of a local (lx, ly, lz) at yaw a:
`(x + lx cos a + lz sin a, y + ly, z - lx sin a + lz cos a)`, each local length times `scale`
(`src/character-kind.js:24-27`).

### 4.4 Shot document: `scene.shotDocument` (`src/shot-authoring.js:278`)

`{ version: 8, frameCount, waypoints: [], shots: [...] }`. `frameCount` 24..28800; a scene with `shotDocument: null`
is 360 frames long (15 s at 24 fps, `src/timeline-defaults.js:2-3`) and has no shots. The kernel writes a shot document
with an explicit `frameCount` the first time it adds a shot or changes the length.

A shot (`src/shot-authoring.js:133` repairShots, `src/cuts.js:67` createShot), view `cc_doc::model::ShotRecord`:

| field | type | meaning |
| --- | --- | --- |
| `id` | string | kernel-made: `shot-k<n>` |
| `name` | string | the script name for a shot a script declared (the base stores "Shot N": a change, see section 17) |
| `startFrame`, `endFrame` | whole frames | INCLUSIVE both; shots are sorted by start and never overlap; inside [0, frameCount - 1] |
| `cameraKeys[]` | `{ id, frame, ease?, framing { pos {x, y, z}, yaw, pitch, fovDeg, rollDeg? } }` | sorted by frame, one per frame, inside the shot. yaw and pitch in RADIANS, `fovDeg` the vertical field of view in degrees (section 10). ids `camera-key-k<n>` |
| `camera` | `{ mode, followCam, cameraRail, railFollow, craneHeight, dollyTiming }` | `src/camera-block.js:113`. Only `mode: "keys"` is interpreted; the kernel writes the block createCameraBlock writes for an empty input |
| `subjectIds` | [character id] | who the shot is about; absent when empty |
| `targetModel`, `optics`, `review`, anything else | carried | |

### 4.5 Stage envelope: `scene.stage` (`src/scenes.js:259` createSceneStage)

Read: `shotAspect` (key of `src/shot.js:26`, default "16:9") and `sensorId` (`src/shot.js:15`, default "fullFrame"):
`Document::filmback`. Written by the kernel: `characters`, `kernel` (section 5). Everything else is carried.

### 4.6 Limits the kernel keeps

The Studio drops or clamps on load what breaks its limits (`normalizeSceneObject` returns null for a recipe it
refuses). So the kernel refuses, at the script line or the patch op, what the Studio would drop, and under `strict`
also what it would clamp; without `strict` a clamped value lands and the observation says so. The limits are the ones
named in the tables above plus the language's own (a box at most 60 x 30 x 60 m, a person's scale 0.2..3).

## 5 The kernel block: `scene.stage.kernel`

The kernel's own state lives in the document, so it travels with the project file and with every snapshot:

```json
{ "version": 1,
  "counters": { "sculpt": 4, "character": 2, "waypoint": 3, "shot": 1, "camera-key": 2 },
  "names": [ { "name": "table", "kind": "thing", "id": "sculpt-k1", "source": "table = box(0.7, 0.74, 0.7)", "value": { } } ],
  "vars": [ { "name": "n", "value": 4 } ],
  "macros": [ { "name": "seat", "source": "def seat(x, z, f=0) = group(...) | at(x, z) | turn(f)" } ] }
```

- Ids: the next id of a collection is `<collection>-k<counter + 1>`; a counter never goes down, so an id is never
  given twice, also after a delete, an undo or a rollback of the document (the counters are part of the document and
  go back with it; ids made after a rollback may repeat ids of the abandoned future, which no snapshot on the branch
  still holds). No clock, no randomness.
- `names` is in declaration order; `value` is the declared value (section 6.2), `source` the statement as last
  written. `vars` and `macros` are what later evals read. A macro is stored as source and parsed again when read.
- Why the stage: the Studio's loader keeps unknown stage fields (`src/scenes.js:269-274`); unknown project and scene
  fields are dropped by it. A document last saved by a Studio without the kernel has no block (`src/App.jsx:2033`
  rebuilds the stage from known fields): the kernel then knows no names, lists every record as "not from a script"
  in `inspect`, and starts each counter above the highest `-k<n>` id it finds in the scene. The ui lane makes the
  Studio carry the block through its save.
- The records are the truth; `value` is what the script last declared. When a `patch` edits a record a name binds,
  the kernel updates `value` where the edit maps to the value (a moved or turned thing, a moved person, a changed
  pin) and otherwise marks the name `"edited": true`; `inspect` shows such a name with the comment
  `# edited outside the script` (rule 7). A removed record removes its name.

## 6 Scene language (cc-lang)

### 6.1 Grammar and words

The language of `bin/agent/box-script.mjs`, unchanged: tokens (`:16-54`), statements and expressions (`:57-184`),
values and built-ins (`:186-626`). The instruction a model reads stays `bin/agent/box-script-spec.mjs` (host lane; it
may change only the sentences about tools). `cc_lang::declare(source, before)` is `runScript(source, state)`: same
declarations, same order, same error text and line for the same input. Notes for the port:

- Numbers are doubles. `round`, `floor`, `ceil`, `abs`, `sqrt` and trigonometry in DEGREES come from
  `cc_doc::math`; `%` is `((a % b) + b) % b`; `==` compares the JSON text of the two values.
- A bare name nothing defines is a word. An argument of `person`, `pin` and `shot` that is a vocabulary word stays
  that word even where a thing has that name (`:342-345`).
- Limits: a list or range of at most 2000 items, 64 nested macro calls.
- Known behaviour of the base that the port keeps and section 17 lists: a name that is also a math function (`tan`,
  `round`, `min`, ...) is the function, so `color=tan` is an error though `tan` is in the colour table.

### 6.2 Declared values (the JSON form in `names[].value` and in `fixtures/*.decls.json`)

```
thing   { "kind": "thing", "at": { x, y, z }, "turn": deg, "blocks": [ { w, h, d, x, y, z, turn, color } ] }
          a block's (x, y, z) is the middle of its underside in the thing's frame; color "#rrggbb" or null
person  { "kind": "person", "posture", "at": { x, z }, "face": deg, "color", "scale", "pins": [ { frame, x, z, posture?, face?, y? } ] }
shot    { "kind": "shot", "start", "end", "subjects": [name] | null, "keys": [ { frame, position {x,y,z}, lookAt {x,y,z}, focalMm } ],
          "exact": { position, lookAt, focalMm }  |  "intent": { size, view?, level?, side?, focalMm? }, "over"? }
          "end" is NOT included in the shot (the record's endFrame is end - 1)
```

### 6.3 From declarations to records (`cc_lang::eval`)

What `bin/agent/box-script-tools.mjs:63` `apply` does through Studio actions on the base, written straight into the
document. Order: deletes; things; people; shots in start order; shots framed from subjects again. A name declared
again with the same value writes nothing (`same`). Errors carry the line of the name's statement.

Thing -> object record (`src/commands/object-sculpt.js:82-87`): `x y z` = the thing's `at` rounded to 0.01, `rot` =
`turn` rounded to 0.01 and wrapped; parts from `thingRecipe` (`bin/agent/box-script.mjs:629`): size rounded to 0.001,
`position` = [x, y + h / 2, z] rounded to 0.001, `rotation` [0, turn, 0] when the block is turned; `name` = the
script name; the other fields as `createSculptObject` writes them. A thing declared again keeps its id and record
fields the script does not own.

Person -> cast row (`src/commands/cast.js:87`, `src/domains/cast-form-look.js:22-31`): model "proxy-figure",
`posture`, `x`, `z`, `rot` = `face`, `tint` = `color`, `scale`. A person that sits or lies at frame 0 gets
`y = rest_height(posture, x, z, rot, scale).y`; a standing one 0. Each pin -> a waypoint
(`src/domains/cast.js:404-437`): `heading` = `face` or null, `posture` when named, and
`y` = the pin's own `y` rounded to 0.01, else the rest height of the posture that holds at the pin, at the pin's
spot, facing the heading it has there (`src/box-person-path.js:222` pinRest). Refused with the base's sentence: a pin
outside frames 1..frameCount - 1, two pins on one frame, a pin less than 8 frames after the one before, a leg faster
than 3 m/s (`src/motion/waypoints.js:27` judgeNextWaypoint with `slowLegs`: a slow leg is legal for a box person).
A person declared again keeps its id; its pins are written anew.

Shot -> shot record: range [start, min(end, frameCount) - 1]; `subjectIds` = the people among `subjects` (all people
when `subjects` is not given); a thing among the subjects is left out and a note says so; no person to frame is an
error. Shots may not overlap: the base places a new shot in free frames and then sets its range
(`src/commands/shot.js:67`, `:123`), and a range that meets another shot is silently not taken there. The kernel
refuses an overlap at the line instead (section 17). Camera keys:

- `exact` (eye, look, lens): one key at `start` with `pos` = eye, `yaw = atan2(-dx, -dz)`,
  `pitch = atan2(dy, hypot(dx, dz))` for d = look - eye (a straight up or down sight line keeps yaw 0), and
  `fovDeg` from the lens (section 10). Each `key(frame, ...)` adds a key the same way.
- `intent` (size, view, level, side, lens): the framing solver of `src/studio-agent-commands.js:386-416`, on the
  subjects' boxes at frame `start` (`SceneProbe::person_bounds`): with `bounds` the box round all subjects and
  `height` its y extent, `lookAt = (mid x, min y + height x 1.3 / 1.8, mid z)`;
  `distance = max(height, width / aspect) / (2 x fraction x tan(fov / 2))` with `width` = the horizontal diagonal of
  `bounds` for two or more subjects and 0 for one; camera `y = min y + height x level`; horizontal reach
  `sqrt(distance^2 - (y - lookAt.y)^2)` (not real: the error "The exact lens cannot satisfy both requested size and
  level."); direction angle = the FIRST subject's `rot` (its record value, frame 0) + side x view angle, side "right"
  = -1, else +1; `position = lookAt + (sin angle, 0, cos angle) x reach` at height `y`. Tables
  (`src/studio-agent-commands.js:319-321`): fraction ECU 3.4, CU 2.2, MCU 1.375, MS 0.975, MWS 0.66, WS 0.41, EWS
  0.2; level ground 0.3/1.8, low 0.7/1.8, hip 1.1/1.8, eye 1.65/1.8, high 2.1/1.8, overhead 2.8/1.8; view front 0,
  front three-quarter 40, profile 90, rear three-quarter 140, back 180. Defaults: view front, level eye, side left.
  Lens: the intent's, else 45 degrees vertical (the Studio's default shot lens, `src/stage-startup-defaults.js:15`);
  a field of view outside 14..90 degrees is refused.
- A shot with `intent` is framed again (`reframed`) when a person among its subjects or any thing changed in the
  eval, as on the base (`bin/agent/box-script-tools.mjs:151-154`).
- `over=shot | travel` on the base reads an installed take, which a box person never has, so the base answers
  `TARGET_NOT_READY` and the whole eval goes back. Section 17 asks the core lane to settle what the kernel does.

`del(name)` removes the record and the name. `facts(name)` and `gap(a, b)` become `queries` of the observation.

## 7 Session API

A surface sends one JSON object per call and gets one back (`cc_kernel::Kernel::handle`):

```
request   { "id": any?, "method": "eval", "session": "name", "params": { ... } }
response  { "id": <the same>, "ok": true, "result": { ... } }
          { "id": <the same>, "ok": false, "error": { "code", "message", "line"?, "path"? } }
```

Kernel methods (no open session needed):

| method | params | result |
| --- | --- | --- |
| `version` | | `{ "kernel": "0.1.0", "contract": 1 }` |
| `sessions` | | `{ "sessions": ["name", ...] }` sorted |
| `new` | `{ "form": "box" \| "human" = "box", "journal"?: dir }` + `session` | the summary below |
| `open` | one of `{ "document": {...} }`, `{ "text": "..." }`, `{ "path": "file" }` (native), plus `"journal"?: dir` | the summary below. With a journal directory that already holds lines, the session continues from them and the given document is ignored unless the journal is empty |
| `close` | | `{ "closed": "name" }` |

Summary: `{ "revision": 1, "branch": "main", "form": "box", "counts": { "objects", "boxes", "people", "shots", "frames" }, "notMeasured": [ { "what", "id", "reason" } ], "session": "name" }`.

Session methods:

| method | params | result |
| --- | --- | --- |
| `eval` | `{ "script": text, "strict"?: false }` | an observation (section 8). One transaction: any error leaves document and revision as they were |
| `inspect` | `{}` or `{ "topic": "script" }` | `{ "script": text }`: vars, defs and names as last written, then `# not from a script: ...` lines |
| | `{ "name": "ana" }` | `{ "name", "kind", "id", "source", "edited"?: true, "facts": [...] }` |
| | `{ "facts": true }` | as `measure {}` |
| | `{ "topic": "names" }` | `{ "names": [ { "name", "kind", "id" } ] }` |
| | `{ "topic": "unmeasured" }` | `{ "notMeasured": [...] }` |
| `tx` | `{ "action": "checkpoint", "name"?: text }` | `{ "name", "revision", "branch" }` |
| | `{ "action": "rollback", "name"?: text }` | `{ "revision", "branch", "to": name, "counts" }` |
| | `{ "action": "undo" }` / `"redo"` | `{ "revision", "branch", "undone" \| "redone": label, "counts" }`; nothing to undo is `NOT_FOUND` |
| | `{ "action": "branch", "name": text }` / `"switch"` | `{ "revision", "branch", "counts" }` |
| | `{ "action": "list" }` | `{ "branch", "branches": [...], "checkpoints": [ { "name", "revision", "branch" } ], "undo": n, "redo": n }` |
| `patch` | `{ "ops": [...], "base"?: revision }` | `{ "revision", "delta": {...} }`. With `base`, a revision that is not current is `CONFLICT`. One transaction. Does not change what counts as told |
| `doc` | | `{ "revision", "document": {...} }` |
| `delta` | `{ "since": revision }` | a delta (below) |
| `revision` | | the summary |
| `measure` | `{ "frames"?: [n, ...] }` | `{ "revision", "facts": [...], "notMeasured": [...] }`: every fact now; does not change what counts as told |
| `render` | `{ "view"?: "shot" \| "plan" \| "sheet", "shot"?: name or id, "frame"?: 0, "frames"?: [1..8 frames], "width"?: 640, "height"?: 360 }` | `{ "width", "height", "png": base64 }`. Without `view` and `shot`: the shot that owns `frame` |
| `frames` | `{ "shot"?, "view"?, "from", "to", "width"?, "height"?, "dir" }` | `{ "files": [path, ...] }` named `frame-000000.png` by frame number; native only (`UNSUPPORTED` in WASM) |

A word that names a record in a request (`shot`, `name`) is a script name first, else a record id.

### 7.1 patch ops (`cc_doc::ops::Op`, parsed today; applied by the core lane)

```
{ "op": "set",    "in": "objects" | "characters" | "shots", "id": "...", "fields": { ... } }
{ "op": "unset",  "in": "...", "id": "...", "keys": ["field", ...] }
{ "op": "add",    "in": "...", "record": { "id": "...", ... }, "before": id | null }
{ "op": "remove", "in": "...", "id": "..." }
{ "op": "stage",    "fields": { ... } }        stage fields other than characters and kernel
{ "op": "timeline", "frameCount": 24..28800 }
{ "op": "project",  "fields": { ... } }        top-level fields other than app, kind, version, form, scenes
```

`set` replaces whole fields (a character's `layer`, a shot's `cameraKeys` are set whole). The kernel validates what
it interprets (section 4: ids, finite numbers, limits, pin order and gaps, shot ranges and overlap, key frames inside
their shot) and stores other fields as given. All ops of a call land or none; the error names `$.ops[i]`. A page may
add records with ids of its own making (`character-<time>-<n>`); the kernel only requires them to be new.

### 7.2 delta

```json
{ "from": 3, "to": 5,
  "changes": [
    { "in": "objects", "id": "sculpt-k1", "record": { } },
    { "in": "shots", "id": "shot-k2", "record": null },
    { "in": "characters", "order": ["character-k1", "character-k2"] },
    { "in": "stage", "fields": { "kernel": { }, "shotAspect": "16:9" } },
    { "in": "shotDocument", "fields": { "frameCount": 240 } },
    { "in": "project", "fields": { "name": "Kitchen" } } ] }
```

A record change carries the whole record as it now is (`null`: removed); `order` is sent for a collection whose ids
were added, removed or moved; a field removed from stage, shot document or project is sent as null. `since` equal to
the current revision gives `"changes": []`. When the store cannot tell the changes since `from` (before its history,
another branch, another scene made active), the delta is `{ "from", "to", "document": {...} }` and the follower
replaces its copy.

## 8 Observation (what `eval` answers)

Delta first and compact; what was told before is counted, not repeated.

```json
{ "revision": 4,
  "changed": { "added": ["table", "ana"], "changed": ["s1"], "removed": [], "reframed": [], "same": 3 },
  "counts": { "things": 4, "boxes": 6, "people": 2, "shots": 1 },
  "notes": ["a shot frames people only: stand left out of its subjects"],
  "facts": [ { "kind": "support", "subject": "character-k1", "name": "ana", "frames": [112, 116], "text": "...", "posture": "sit", "y": 0.45 } ],
  "standing": 2, "gone": 1,
  "queries": [ "gap(a, b) = 0.4 m", "ana f112-116 sitting at y 0.45: base on sculpt-k3 \"a\" 100%" ],
  "notMeasured": [ { "what": "character", "id": "char-rig", "reason": "..." } ],
  "text": "ok: +table +ana ~s1 (3 unchanged) | 4 things (6 boxes), 2 people, 1 shots\n..." }
```

- `facts`: the facts whose identity (`cc_measure::Fact::identity`: kind, subject, frames, text) was not in the last
  observation of this session, in the order of section 9. `standing`: how many facts told before still hold; `gone`:
  how many told before no longer hold. The first observation after `open` tells every fact. `clear` facts are never
  told (no fact about a person means nothing was found); `size` facts are told for shots the eval added, changed or
  reframed; a `view` fact is told as every other fact is, when it was not told before (a person moved in one shot
  changes what each shot that shows the person tells). What was told is part of the session and is journaled with it.
- `text` is the same content as the model reads it, written by the kernel so the native tools and the page show the
  same words: a head line `ok: <+added ~changed -removed reframed x> (<n> unchanged) | <counts>`, one line per note,
  one line per new fact as `<name or id> f<first>-<last> <text>` (a `parts` fact, which has no time, as
  `<name or id>: <text>`), one line per query, then `<n> earlier notes still stand; <n> earlier notes gone` (each
  part only when its count is above 0, as the base writes it; no line when both are 0), then one
  `not measured: <what> <id>: <reason>` line per entry. No time in it (the base's head line has seconds; a clock
  would break determinism).
- An error is the error envelope with `code: "SCRIPT"`, the `line`, and the message; the document is unchanged and the
  host says so in the words the base uses ("Nothing ran." before any record was written is always the case here:
  an eval is one transaction).

## 9 Facts (cc-measure)

A fact is `{ "kind", "subject": record id, "frames": [first, last], "text", ...fields }`. `text` is one neutral
sentence with record ids (and names in quotes as the base writes them), without the subject and without frames.
Lengths in metres rounded to 0.01, angles in whole degrees, shares 0..1 rounded to 0.01, frames whole.

Person facts are `src/box-person-path.js` with the same constants (`:15-23`: TOUCH 0.03 m, REST_REACH sit 0.9 / lie
1.2 m, BEHIND 1 m, FRAME_STEP 4, at most 10 facts per person, INSET 0.03 m), the same samples (`:38` bodySamples: 3
across, `max(3, ceil(length / 0.4) + 1)` along; `:142` sampleFrames: frame 0, every 4th up to the last pin, each
pin's frame and the frame before it), the same grouping into spans (`:157` figureFacts) and the same sentences
(`:112` observations), over the root path sampled exactly as `src/root-path.js:54` sampleRootPath (24 fps, 0.5 s
transitions, hips eased between postures, posture switched at the transition's middle).

| kind | fields | text (after the frames) |
| --- | --- | --- |
| `support` | `posture`, `y` | `sitting at y 0.45: base on sculpt-k2 "bench" 100%` / `base sunk into ... 56%, 0.38 m over the floor 44%`; a walking person's shares are left out |
| `inside` | `objectId`, `depthM` | `walking: overlaps sculpt-k1 "wall", up to 1.7 m of the box's height` |
| `facing` | `objectId`, `angleDeg` (or null), `backGapM` (or null) | `sitting on sculpt-k2 "bench": its front is 90 deg from sculpt-k2's front (local +z); nothing of sculpt-k2 within 1 m behind its back` |
| `travel` | `distanceM`, `posture` | `moves 1.1 m while sitting` |
| `clear` | | `on the floor, and no object overlaps the box` |

The set is the interpreted, not hidden objects as oriented boxes: `column(x, z)` gives each box's [bottom, top] on the
vertical line (a turned or tilted box by intersecting the line with it; touching boxes of one object are separate
intervals as on the base, where each part is its own mesh), `along` the level ray hits, `front(id)` the yaw of the
object's local +z (`src/box-person-probe.js:59-95`).

Object facts, kind `parts` (`src/sculpt-report.js:56`: the "Box check" of the base's sculpt receipt, on the recipe
alone, so a hidden object's recipe is checked too):
`{ "floating": [part ids], "hidden": [part ids], "below": [part ids], "lowestM"? }`, text
`floating (touch nothing): b1, b2` / `hidden inside another part: b2` / `below the floor: b1` /
`lowest point 0.43 m over the object's base (y 0)`, joined with `; `; more than five ids end in `+N more`. The last
clause is the base's `lowest point is 0.43 m above the base (y 0): lower the parts so it stands` without its
instruction (rule 6). An object with none of them has no fact.

Shot facts, per shot over its sampled frames, each subject through the shot's camera at that frame (section 10):

| kind | fields | meaning (base: `src/studio-agent-commands.js:324-377`, `src/studio-geometry-facts.js:70-145`) |
| --- | --- | --- |
| `size` | `derivedSize`, `screenFraction: [least, most]` | over a run of sampled frames with one size word: the subjects' boxes take `screenFraction` of the frame height (half the y extent of their projected corners in normalised device units); the size word by thresholds 2.8, 1.6, 1.15, 0.8, 0.52, 0.3. Text `reads as wide shot`. (The base tells one word per shot, that of the last sampled frame; a shot whose camera or subjects move has more than one run.) |
| `cut` | `subjectId`, `inFrame: [least, most]` (share of the subject's outline points inside the picture over the run) | a point of the subject's outline is outside the frame. Text `ana clipped` |
| `behind` | `subjectId` | a point of the subject's outline is not in front of the camera. Text `ana behind camera` |
| `hidden` | `subjectId`, `share: [least, most]`, `by: [{ id, share }]` (shares at the run's first frame) | at least half of the subject's points are behind objects seen from the camera: the sight line crosses a box's surface (entering it, or leaving it when the eye is inside) more than 0.02 m before the point (`src/solid-shape.js:26` SURFACE_M); each hidden point counts for the object entered nearest the camera. Text `ana occluded by sculpt-k1 "wall"` |
| `view` | in the frame: `of` (record id), `inFrame: true`, `share: [least, most]`, `heightShare: [least, most]`, `cut: ["left" \| "right" \| "top" \| "bottom" \| "camera"]`, `hiddenShare: [least, most]` (or null), `by: [{ id, share: [least, most] }]`; out of it: `inFrame: false`, `where: "outside" \| "behind" \| "around"`, `things: [record ids]` | for EVERY visible box person and every interpreted object whose `name` is not its id, what the picture shows of it at the shot's sampled frames: `share` of its outline inside the frame (exact polygon areas for one box; for an object of several parts, sample points on a grid over EACH part's outline, 64 / sqrt(parts) a side and at least 12, a point counted for the first part whose outline holds it and weighed by its cell, so thin parts far apart are sampled as closely as wide ones), `heightShare` its outline's height over the frame height (the part in front of the 0.05 m near plane; may exceed 1), the frame edges its outline crosses (`camera`: part of it is behind the lens plane), `hiddenShare` the share of its in-frame outline whose rays (a 40 x 40 grid over a box's outline in the frame; for several parts 40 / sqrt(parts) a side and at least 8 over each part's, a ray counted for the part that is nearest on it and weighed by its cell) meet another object's or person's front face before its own, as the picture's depth test decides, each hidden ray counted for the nearest. One fact per RUN: neighbouring sampled frames at which the thing is in the frame and cut by the same edges; each number is rounded as told and kept as least and most over the run, a blocker's least being 0 when a frame of the run lacks it. Text `ana: 100% in frame, 0.62 of the frame height; cut by the left edge; 40% of what faces the camera hidden (30% by wall, 10% by bob)`; a number that changes over the run is written `31% to 100%` or `0.79 to 1.54`, a blocker's share that changes `up to 30% by wall`, a share in the frame that rounds to 0 `under 1%` (a run is in the frame at each of its frames). What is out of the frame is listed together, one fact per run of sampled frames and per way of being out: `not in frame: door, lamp` (`outside`: in front of the lens plane, all of it outside the frame), `behind the camera: rug` (`behind`: nothing of it is in front of the lens plane), `the camera is inside: room` (`around`: the camera is inside one of its boxes and the picture shows nothing of it; a box is drawn from outside, so it hides nothing either). A person or object is written by its script name when the kernel block binds one, else an object by its id and record name (`sculpt-k2 "bench"`), a person by its id. Every number is computed again from rendered pixels by `crates/cc-render/examples/check_views.rs` |

Sampled frames of a shot: `src/studio-contact-sheet.js:12` (all frames when the shot is at most 6 long, else 6 spread
evenly from first to last), plus the request's `frames` that lie in the shot. Consecutive sampled frames (neighbours in
that list, however far apart) with the same text join into one fact whose `frames` span them (`view` joins by its own rule, above). The subject's points are
the box person's core lines with their radius turned into the four outline points across the view
(`src/character-kind.js:38` proxyFigureCore, `src/studio-geometry-facts.js:111` outlinePoints) for `cut` and
`behind`, the 8 corners of its world box for `size`, and the core points one per 1/20 of its height for `hidden`, as
the base reads them (`src/studio-agent-commands.js:351` framingChecks). The camera is the shot's at that frame with
its roll (the base's check looks through a lookAt camera without roll; with roll 0 both are the same). A subject that is
no box person is left out of these checks (it is listed in `notMeasured`). In a text a subject is written by its script
name when it has one, else by its id.

`notMeasured`: one fact per entry of `Document::uninterpreted()`, `subject` the record id, text the reason (a keyed
shot that has no camera key is one: no camera can be sampled for it, so it has no shot fact and no picture). Facts
order: people in document order (each earliest first), objects in document order, shots in document order (size, then
per subject cut, behind, hidden, then view: each thing's in-frame runs, then what is out of the frame), then notMeasured.

## 10 Camera model

A framing is `{ pos, yaw, pitch, fovDeg, rollDeg }` in the Studio's YXZ free-look convention
(`src/camera-move.js:39-48`): the camera looks along `(-sin yaw cos pitch, sin pitch, -cos yaw cos pitch)`, yaw and
pitch in radians, +y up, roll in degrees about the lens axis (positive turns the camera's top toward screen left).
`fovDeg` is the VERTICAL field of view of the delivered frame. Lens and field of view (`src/shot.js:47-61`):
`used = min(sensor height, sensor width / aspect)`, `fov = 2 atan(used / (2 focal))`, `focal = used / (2 tan(fov / 2))`;
sensors super16 12.52 x 7.41, super35 24.89 x 18.66, fullFrame 36 x 24, 65mm 52.63 x 23.01 mm. The picture's aspect
is the stage's `shotAspect`.

The camera of a shot at a frame (`cc_measure::camera_at`; mode "keys" only):

1. No key: `NOT_FOUND`. At or before the first key: the first key's framing; at or after the last: the last's.
2. Between keys a and b (`src/camera-move.js:289` cameraMoveAt, `:117` interpolateFraming): `k = ease(t)` with
   `t = (frame - a.frame) / (b.frame - a.frame)` and the ease named on key a (`easeInOut` when none:
   `t < 0.5 ? 4t^3 : 1 - (-2t + 2)^3 / 2`; `linear`; `easeIn` t^3; `easeOut` 1 - (1 - t)^3).
3. Each key is decomposed around its anchor (`:80`): `r = max(hypot(dx, dz), 1e-6)`, `azimuth = atan2(dx, dz)` for
   d = pos - anchor, `height = pos.y`, `aim = pos + forward x max(hypot(r, pos.y - 1.3), 1e-6)`, focal from fovDeg.
   The blend: r, height, aim and focal linear in k; azimuth the short way round; the anchor itself linear between the
   two keys' anchors; `pos = anchor + r (sin azimuth, 0, cos azimuth)` at `height`; yaw and pitch look from pos at
   aim (`yaw = atan2(-dx, -dz)`, `pitch = atan2(dy, hypot(dx, dz))`); fovDeg from the blended focal; roll linear. A
   key that looks straight up or down blends yaw (short way) and pitch directly.
4. The anchor of a key is where the shot's subjects stand at that key's frame (`src/sample-at.js:113-119`,
   `src/camera-direction.js:126` shotSubjectTrack): the mean x and z of the shot's visible `subjectIds` at that frame
   (a box person: its root-path placement); none visible: (0, 0). A shot that names no subject is anchored in the
   Studio on the character selected in the page, which no document holds: the kernel anchors it on the first visible
   cast row and `inspect` says so for that shot (a shot a script declares always names its subjects).

`fixtures/*.facts.json` holds three sampled cameras per shot from the base for comparison.

## 11 Render look (cc-render)

The box-project look, drawn from the same boxes cc-measure reads, at one frame through `camera_at` (or the plan view):

- Perspective projection with the vertical field of view and the picture's aspect; near plane 0.05 m, no far clip
  inside 500 m. A requested `width x height` of another aspect than the stage's shows the stage's frame letterboxed
  in a darker surround, so what is in the picture is exactly what is in frame.
- Every interpreted, not hidden object box and every not hidden box person is a flat solid colour: a part's `color`,
  else the object's; a person's `tint`, else "#c2c6c8". People are drawn at their placement of the frame in the
  posture's box.
- Ground: a plane at y = 0 in a neutral grey with a 1 m grid, so depth and scale read. Background a lighter flat
  grey above the horizon.
- Shade so depth reads, with no light source to place: each face's colour is multiplied by a fixed factor of its
  world normal (top 1.0, +x / -x 0.82, +z / -z 0.7, bottom 0.5; a turned face blends by the normal's components).
  No shadows, no textures, no transparency.
- Hidden surfaces by a per-pixel depth buffer; edges may be anti-aliased by fixed 2 x 2 supersampling. Integer and
  IEEE arithmetic only: the same pixels natively and in WASM.
- `plan`: straight down as a camera above the floor sees it, +x to the right and +z toward the bottom of the
  picture (the Studio's top view), fitted to the set and cast at the frame with a 10 % margin on each side (at least
  2 m); a person's facing shown by the lighter front tenth of its box's top. `sheet`: 1 to 8 frames as tiles left to right, top to bottom, the frame
  number in each tile's corner in a built-in pixel font.
- Output: 8-bit RGBA PNG, rows top to bottom (`cc_render::encode_png`: the Sub filter on every row, one deflate
  block with the fixed codes and a greedy LZ77 search; a 1280 x 720 frame is 75 to 210 KB). `cc_render::coverage`
  gives which record each pixel shows, for checks.

Whether this look is good enough to judge a scene by is the owner's call (rule 0); the lane makes it legible, not
pretty, and tunes nothing to one scene.

## 12 Transactions and journal (cc-doc `store`, `journal`)

- Every change of the document is one transaction (`Store::transact`): an eval, a patch, an undo, a rollback, a
  switch. The revision counts committed changes and never goes down. A transaction that changes nothing keeps the
  revision.
- `checkpoint` names the document as it is (`cp-<n>` when unnamed); `rollback` returns to a checkpoint (the newest
  when unnamed) as a new transaction, so it can be undone; `undo` / `redo` step through the branch's transactions;
  `branch` starts a named line from here and moves to it, `switch` moves between lines. Snapshots share unchanged
  records (copy-on-write); the lane picks the structure, the behaviour above is the contract.
- Checkpoints, branches and the undo history outlive a turn (they are the session's, not a tool call's) and, with a
  journal, the process.

Journal: a directory per session with one append-only file `journal.jsonl`, one JSON object per line, flushed before
the call answers:

```
{"journal":"cozykernel","version":1}
{"n":1,"kind":"open","revision":1,"branch":"main","document":{...}}
{"n":2,"kind":"commit","label":"eval","revision":2,"branch":"main","changes":[...],"undo":[...],"told":[...]}
{"n":3,"kind":"checkpoint","name":"before-move","revision":2,"branch":"main"}
{"n":4,"kind":"undo","revision":3,"branch":"main"}
{"n":5,"kind":"branch","name":"alt","revision":3,"branch":"alt"}
```

`changes` and `undo` are delta changes (section 7.2) forward and back; `told` the fact identities the observation
told. `Store::replay` rebuilds document, revision, branches, checkpoints, undo history and told facts from the whole
lines; a cut last line is dropped. A journal may be compacted by writing a new `open` line with the current document
(history before it is then gone, and `tx list` shows what is left). In the page the lines go to the host through
`cc_doc::store::JournalSink` (the ui lane decides where they are kept, or that the page keeps none).

## 13 Error model

`cc_doc::KernelError { code, message, line?, path? }`. No kernel function panics on input; a body not written
answers `NOT_BUILT`.

| code | when |
| --- | --- |
| `NOT_BUILT` | the function is in the contract and its body is not written yet |
| `INVALID_DOCUMENT` | not JSON, or not a project document of the accepted versions |
| `INVALID_ARGUMENT` | a request field is missing, mistyped or out of range; `path` names it (`$.params.frame`, `$.ops[2]`) |
| `SCRIPT` | a scene script failed; `line` is the 1-based line; the document is unchanged |
| `NOT_FOUND` | no such session, name, record, checkpoint, branch; nothing to undo |
| `CONFLICT` | a patch's `base` is not the current revision |
| `UNSUPPORTED` | the record is carried and not interpreted in this round, or the call does not exist on this surface |
| `IO` | a file or the journal could not be read or written |

Messages are plain sentences that say what is wrong and, where the base has one, use the base's sentence.

## 14 Determinism

- The same script on the same document gives the same document bytes and the same facts natively and in WASM, on
  every machine. No hash-ordered container on any path that reaches output (`BTreeMap` or `Vec`), no clock, no
  randomness, ids from the document's counters.
- Transcendental functions only from `cc_doc::math` (the `libm` crate): `f64::sin` and friends differ between a
  platform's C library and WASM. `+ - * /` and `sqrt` are exact everywhere.
- PNG bytes of cc-render are the same natively and in WASM.
- Against the JavaScript: declarations, documents and facts are compared after rounding numbers to 9 decimal places
  (a JS engine's sin, cos, atan2 and hypot may differ from `libm` in the last bit), and ids are compared by role (the
  base's ids carry a clock).

## 15 Surfaces

Native binary `cozykernel` (crate cc-cli): `serve` reads request lines on stdin and writes response lines on stdout,
in order, until stdin closes; `call <request>`, `roundtrip <file>`, `summary <file>`, `version` are one-shot. Exit
codes 0 / 1 (the kernel answered an error) / 2 (command line). The host lane adds one-shot subcommands it needs
(`eval`, `measure`, `render`, `frames` over a file) as thin calls of `Kernel::handle`.

WASM module (crate cc-wasm): `cargo build --release -p cc-wasm --target wasm32-unknown-unknown`, no bundler tool, NO
imports (the page instantiates it with `{}`). Exports `memory`, `cc_alloc(len) -> ptr`, `cc_free(ptr, len)`,
`cc_handle(ptr, len) -> ptr`: the request is UTF-8 JSON at `ptr`; the result points at a little-endian u32 length
followed by the UTF-8 response, valid until the next `cc_handle`. The built file is committed, as
`src/motion3/compiler/pose-rs.wasm` is: the ui lane picks the path under `src/` or `public/` and the host lane's
`package.json` script copies the build there (`build:kernel-wasm`, beside `build:pose-wasm`).

Toolchains: plain cargo, edition 2021; builds with cargo 1.96 (the measuring machine) and 1.100 (checked here with
1.95.0 and 1.100.0).

## 16 Fixtures and proofs

`fixtures/` (made by `fixtures/generate.mjs` from the base's own JavaScript in Node; `fixtures/README.md` says how):

| name | holds |
| --- | --- |
| `01-sit-walk` | a walk by pins into a seat, a person seated from frame 0, a framed shot |
| `02-lie` | a person lying, one that walks, sits on the floor and lies; a placed and a framed shot |
| `03-multi-shot` | four shots: framed, placed with two keys, two subjects from the right, close |
| `04-stacked-nested` | `on()`, a box inside another, list rows, a def, a turned group, pins with heights |
| `05-overlap-gap` | a walk through a wall, a seated slide off a bench, a seat faced backwards, hidden and behind-camera subjects |
| `06-human-carried` | a box scene beside a rig character with pose, IK edits and unknown fields |
| `07-empty` | nothing declared |

Per fixture: `scripts/<name>.script`, `<name>.decls.json` (the base's declarations), `<name>.cclayproject` (the
document the Studio's own functions build), `<name>.facts.json` (the base's person facts, box checks, sampled
placements, per-shot cameras and framing checks).

What each lane proves on them:

- core: `declare` equals `<name>.decls.json`; `eval` of the script on `new { form: "box" }` gives the fixture
  document up to ids, the project's `name`, `name` of shots, `savedAt`, `figureBody` and the kernel block; every `tx` action; a journal
  replay after a kill; `patch` and `delta` round trips.
- measure: placements, rest heights, person facts, box checks, cameras and framing checks equal the facts files
  (within the rounding of section 14, and with each roundness difference of section 4.2 listed); the same picture
  bytes natively and in WASM.
- host: the agent's four tools (`eval`, `inspect`, `tx`, `render`) over `cozykernel serve` with no browser;
  `test/lowvis/verify-box-script.mjs` still passes on the JavaScript path.
- ui: a page that follows a native session shows its document; a UI edit arrives as a patch; with no sidecar the
  WASM kernel owns the document; a human project behaves as on the base.
- all: `node tools/same-surfaces.mjs` (92 calls today, native against WASM): 0 different. It prints how many calls
  are still `NOT_BUILT`, so equal is never read as built.

Today (core lane, measure lane's bodies still `NOT_BUILT` in its tree): `cargo test --workspace` passes;
`same-surfaces` 92 calls, 0 different, 34 not built yet (all in cc-measure and cc-render, reached through `measure`,
`render` and the rest heights of an `eval`). Three of the core lane's tests compare nothing while cc-measure is
`NOT_BUILT` and say so in their output (`own_measure`, the second half of `incremental` and of `determinism`); with
cc-measure built they run on the kernel's own measurement.

## 17 Open questions a lane settles (and says how in its handoff)

1. core: `over=shot | travel`. The base fails it for box people (no take). Fit it from the root path (a held camera
   that keeps the subjects' boxes in frame over the shot's sampled frames; a camera that travels with them as keys),
   or refuse it at its line with a sentence that says the box form has no such camera yet. Not silently ignored.
2. core: overlapping shots. The base leaves a shot at the free range it got; this contract refuses the overlap at the
   line. If equality with the base matters more for a fixture-like script, say so.
3. core: a shot record's `name` is the script name (the base stores "Shot N"); the Studio's timeline then shows the
   script name. Keep or revert, with the ui lane.
4. core: how far a `patch` on a bound record updates the declared `value` (section 5), and whether the first person a
   script declares takes an unbound box person already in the stage, as the base does
   (`bin/agent/box-script-tools.mjs:112-115`).
5. core: the base quirk that a colour name equal to a math function (`tan`) is refused. Kept in round 1 for equality;
   fixing it is a language change on both sides.
6. measure: the roundness gap (section 4.2): report the differences on the fixtures; if a fixture fact differs, keep
   the flat box and list the fact. Settled: the flat box is kept. On the fixtures 4 of 57 person facts differ, each
   listed with its cause in `crates/cc-measure/tests/fixtures.rs` (ROUNDNESS): one rounded edge, two 32-bit vertex
   heights at exactly the touch distance, one sample exactly on a box face. Over 600 random documents the kernel
   equals the base's own logic on flat boxes in every person fact; every difference against the drawn page goes
   when the same documents are drawn with roundness 0 (`crates/cc-measure/tools/compare.mjs`), except ties at a
   rounding or reach boundary.
7. measure: `hidden` on the base reads the drawn solid of each object (`src/solid-shape.js`) and falls back to its
   box; the kernel reads the boxes. Compare on `05-overlap-gap`. Settled: every framing check of the fixtures is
   equal (05 included); over 600 random documents the hidden shares differ only by the rounded edges (none when
   drawn with roundness 0).
8. host: the tool descriptions and the answer text for a model come from the kernel's observation `text`; the spec
   (`bin/agent/box-script-spec.mjs`) changes only where a tool's behaviour changed (`tx` gains redo, branch, named
   checkpoints; `render` gains a frame). Nothing in it may claim what the kernel does not do yet.
9. ui: the Studio's save must carry `stage.kernel` (`src/App.jsx:2033` rebuilds the stage from known fields today),
   and where the page keeps journal lines, if anywhere.
10. ui + host: one owner per project (section 2): how the page learns that a native session exists and stops being
    the owner, and how it takes ownership back when the sidecar ends.

## 18 What the core lane added and settled

Additions (no existing signature changed except `cc_lang::Declarations`, which gained a field):

- cc-doc: `snapshot` (copy-on-write `Snap`, `diff`, `exact_diff`, `apply`, `change_to_value`, `change_from_value`);
  `store::MemoryJournal`, `UNDO_LIMIT` 256 states per branch, `DELTA_LIMIT` 256 revisions; `Store::start_journal`,
  `transact_told` (an edit that also answers the fact identities its observation told), `rollback_to`, `undo_label`,
  `redo_label`, `compact`, `snapshot`, `told`; `Delta::to_value`.
- cc-lang: `parse`, `run`, `value` are public; `after_patch(before, doc)` (section 5); `Declarations::same_as`
  (name, earlier name): a name whose value is the very value an earlier name holds (`b = a`).
- cc-kernel: trait `Measure` (facts) and `KernelMeasure`; `Session::with_measure`, `with_store`, `with_journal_dir`,
  `with_journal_lines`, `store`; `Kernel::set_measure_factory` (tests hand a double; no surface calls it).
- Kernel block (section 5): a `names` row may carry `"sameAs": name` (see above) and `"edited": true`. A var's value is
  JSON, with a tag where JSON has none: `{ "kind": "word" | "fn" | "math" | "undefined" | "number" | "ref", ... }`; a
  `ref` names the declared value a list held by reference, so the next eval reads the same value (as the JavaScript
  keeps it between evals).
- Journal (section 12): line kinds `open`, `commit` (`label`, `revision`, `branch`, `changes` and `undo`, or
  `document` when the changes cannot be told exactly; `told`; `to` on a rollback), `told` (the told facts changed and
  the document did not), `undo`, `redo`, `checkpoint`, `branch`, `switch`. `Store::replay` runs the lines again; a
  line's revision that does not match is `IO`. `FileJournal::open` cuts a cut tail off the file.
- Delta (section 7.2): order shot document fields, stage (with the kernel block whole), records and orders of
  objects, cast, shots, then project. The whole document is sent also when an envelope field was removed or the
  fields' order changed, when the shot document was removed, or when a scene-level field changed; every delta is
  checked by applying it before it is sent.
- Observation (section 8): the head line writes `1 thing (1 box), 0 people, 1 shot` (singular for one); a fact line's
  frames are `f<first>` when first and last are one frame. When the measurement fails (not built), the observation
  says `facts not measured: <reason>` in `notes` and in the text, leaves out `standing` and `gone`, and changes
  nothing of what counts as told.
- Errors (section 13): an error while the records are written is `SCRIPT` at the name's line with the message
  `<name>: <sentence>`; a measurement that is not built keeps its code `NOT_BUILT` (with the line), so it is never
  told as a mistake of the script.

Settled (section 17):

1. `over=shot | travel` is refused at its line: "over=shot is not built for box people yet: write the shot without
   over= (a camera held from its start), or place a fixed camera with eye=, look= and key()".
2. Overlapping shots are refused at the line ("frames a-b meet shot s (frames c-d); shots may not overlap").
3. A shot record's `name` is the script name (kept; the ui lane may revert with a note).
4. A `patch` on a bound record updates the declared value where the edit maps to it (place and turn of a thing;
   place, facing, posture, tint, scale and pins of a person; a shot's range) and always marks the name `edited`, so
   `inspect` says its line is no longer what the record holds; declaring the name again clears the mark. A removed
   record removes its name. The first person a script declares takes a box person (`proxy-figure`) of the stage no
   name binds; a rig character is never taken (it is carried, section 2).
5. `color=tan` stays refused (equality with the base).

Added by the lane's review (one pass, on the same branch):

- Subjects follow the names (section 6.3). After every eval each declared shot's `subjectIds` are the ids of the
  people its declaration names, in the declarations' order (all people when it names none): a person deleted and
  declared again in a later eval has a new id, and a shot of everyone gains a person declared later. A shot whose
  record a page edited keeps the page's subjects until its name is declared again. (The base left the old ids in the
  record and looked the names up again for its checks; the kernel's measurement reads the record.)
- A person removed (`del`, or its name declared as another kind) is a change of the people a shot is framed from:
  shots framed from subjects are framed again, as for a person moved or added. A shot left with no person keeps its
  camera and its record, and the eval that removed its last person says `<shot>: no person to frame` in its notes
  (the base's sentence). The base failed the whole eval when it framed again and found such a shot.
- Evals one after another write what one eval of all their scripts writes (records by script name, declared values,
  vars, defs), proven on scripts made by rule (`crates/cc-kernel/tests/incremental.rs`). The one exception, the
  same as on the base: a person who sits or lies is rested when the person is written, so a later eval that changes
  the set under it leaves its height where it was, and the facts say what then carries it.
- Observation (section 8): facts of kind `size` and `view` (a shot's picture as a whole; the kinds are read by
  name) are told for the shots the eval added, changed or framed again; what a shot cuts, hides or has behind the
  camera is told whenever it is new. The line of earlier notes and of a `parts` fact are written as the base wrote
  them (section 8).
- Journal (section 12): a journal that holds only its header (a process killed before the first document was
  written whole) is started again by the next process (`Store::continue_journal`); a replay skips a header that is
  not the first line.

Also settled by the eval (section 6.3): a person declared again is written whole from its value: `tint` = its colour
(null without one; the base's `character.set` left the old tint), `scale` = its scale or 1, and a sitting or lying
person rests again at its spot (the base's `character.set` sends `position.y` 0, bin/agent/box-script-tools.mjs:121). A value past the Studio's limits (an object's x, z beyond +-240 or y below 0,
a pin beyond +-11 m) lands clamped with the note `<name>: <field> <value> is outside the Studio's limits lo..hi;
stored as <value>`, or is refused under `strict`.

## 19 What the ui lane added and settled

- cc-wasm (the page's module) answers every Session API request through `Kernel::handle` unchanged
  (`tools/same-surfaces.mjs`: 92 calls, 0 different) and adds two things only the page calls: a session whose journal
  the page keeps (`open` / `new` with `"pageJournal": true, "lines": [...]`; `journal {}` hands out the lines written
  since the last call), and `page.measure { document, ask: "rest" | "people" }` (cc_measure::rest_height and
  person_facts on a document the page sends: the records as authored now; each answer also carries `notMeasured`,
  the rows of `Document::uninterpreted` for that document). cc-wasm depends on cc-doc and cc-measure for them
  (Cargo.lock changed).
- `npm run build:kernel-wasm` bundles the C interface and viewport in `src/kernel/viewport/cc_viewport_bg.wasm`.
  Both project forms share its compiled code. The document and viewport have separate instances and memory.
  The standalone editor (`npm run build:core:wasm`) keeps the byte interface without a renderer or imports.
- Measurement in the page (`src/kernel/kernel-probe.js`): a box project's box person probe is the kernel's, standing
  in front of the drawn-scene probe the page installs for every form. The kernel answers for what it read; a call
  whose records hold something it leaves out (a shown object that is not interpreted, a box person with placement
  keys or a parent) or whose document it refuses is answered by the drawn-scene probe, as on the base, and so is
  every call before the module has loaded or when it does not load. Nothing is told as measured that the kernel did
  not measure (rule 7).
- 17.9: the page keeps its journal lines in the browser's storage beside its scenes (`cozyclay.kernel.v1:<scene id>`,
  `{ lines, at }`): at most 2,000,000 characters for all scenes together, and no more than what twice the page's own
  keys leave of 5,000,000 (what a browser gives one site), so the page's own save never finds the room taken. Other
  scenes' journals go first, oldest first; a journal that alone does not fit starts again from the document as it
  is; a document that alone does not fit keeps no journal (its history lives until the page is closed). The
  Studio's save and autosave carry `stage.kernel` (src/document-mirrors.js): the block the page's kernel holds, else
  the block the scene was loaded with, so a project written by a kernel session keeps its names through a page that
  opens and saves it.
- Undo and redo in the page (owner): the user's undo steps the page's own history first, exactly as on the base
  (scene names, task guards and the redo line included), and the kernel takes the same step of its own history when
  that arrives at the page's scene (a patch otherwise). The kernel's history answers where the page has no step
  left (after a reload: the kept journal) or where the page's next step is a scene the kernel showed
  (`src/kernel/scene-kernel.js` `leads`).
- 17.10: the channel between a page and a sidecar's session is written in `src/kernel/kernel-link.js`, in two forms,
  and the page follows whichever a sidecar speaks. Form A: hub commands `kernel_attach`, `kernel_delta`,
  `kernel_detach`, `kernel_answer` to the page; events `kernel.request`, `kernel.hello` from it (history steps are
  asked of the owner; `kernel_detach` hands the document back). Form B, the agent sidecar's own
  (`bin/agent/box-kernel-session.mjs`): events `kernel.document`, `kernel.delta`, `kernel.patched`, `kernel.refused`
  to the page; events `kernel.patch`, `kernel.hello` from it (no history steps: the page's own undo reaches the
  owner as a patch; no hand-back). The page is the owner until a sidecar's document arrives and again after
  `kernel_detach`, or when the owner leaves a patch unanswered (30 s in form A, 10 s in form B): the page then owns
  the owner's last document and keeps the unanswered edit.
- Section 2, follower: an owner whose scene holds nothing yet (a session just started as a new project) is sent what
  the page's scene holds as the page's first patch, so a scene made in the page is not lost to an empty one; an
  owner whose scene holds records is shown as it is. A delta that arrives while the user holds a gesture is shown
  when the gesture ends, and the edit of that gesture goes to the owner as its difference from the scene the user
  saw. The page shows the owner's active scene in the scene it has open, whatever the two scenes' ids.
- Section 2, owner mode only: a page edit the Studio's stores took and the kernel's patch check refuses
  (INVALID_ARGUMENT; seen: a timeline made shorter than a pin's frame, which the Studio keeps) is not put back. The
  page's whole document goes into the kernel's history as one commit line with `document` (label `page`), so the page
  shows what the base showed and undo, redo and checkpoints go on across it. A follower is put back as section 2 says.
- Shot names: kept as the core lane settled (17.3); the Studio's timeline shows whatever name the record holds.

Added by the lane's review, outside the ui lane's write scope (cc-measure, section 3; said here as section 3 asks):

- `cc_measure::Set::column` tells the ends of an interval to the nanometre. Where a vertical line leaves a box is
  found with a matrix inverse whose last bits depend on the box's other sides, so a 0.9 m box on the floor ended at
  0.9000000000000001 for some widths and a sitting figure given no height was not rested on it (`top <= reach`,
  section 6.3; fixture 03's counter). Now a top the records put at the reach is within it whatever the other sides
  (`crates/cc-measure/tests/from_data.rs`, 1944 boxes; `tools/reach-edge.mjs` counts the base's page beside it: of
  972 boxes with a top at exactly 0.9 m the base's page, whose vertex heights are 32-bit, rests a sitting figure on
  486, the kernel on 972). `tools/corpus.mjs` mirrors it; on its 600 documents the kernel's rest heights equal the
  port's in 7200 of 7200 (7190 before) and the drawn page's in 7055 (7053 before).

## 20 Which view facts an answer tells (round 3, view lane)

An `eval` or `fulfil` answer tells the `view` facts (section 9) of a shot only for the things the shot is about.
`measure`, `inspect { facts: true }` and `inspect { name: <shot> }` are unchanged: they give every view fact.

A thing's `view` facts in shot S are told (when they are new, as section 8 says) when the thing is, by one measure
over the document and S's sampled frames (`cc-kernel` `observe.rs` `kept_things`; no name, kind or size decides):

- a person (any cast row) or a subject of S;
- a record this step added or changed (the script's `+` and `~` names; for `fulfil`, the cast rows whose take it set
  and the objects its records added or changed);
- named in the `by` of a person's or subject's in-frame `view` fact of S, or of a `hidden` fact of S (it hides one);
- listed in an S `view` fact `the camera is inside`;
- the `objectId` of a fact about a person (what it overlaps, sits on, has a hand or foot on);
- around the camera or on its sight line (`cc_measure::shot::sight_things`): at a sampled frame of S, the world box of
  all its parts holds the camera's eye, or meets the segment from the eye to the middle of a shown person or rig
  figure or of an object subject of S. A gap between its parts counts as part of it (a doorway, a room's walls).

Any other thing's facts are left out of the answer. An in-frame run of such a thing is not told. A list of things out
of the frame (`not in frame`, `behind the camera`) keeps its kept things in its order and is told under the whole
list's identity (section 8), so it stands as long as the measured list does; a list with no kept thing is not told.
A left-out fact is not counted as told: a later answer tells it when its thing is kept then.

When something is left out the answer adds the field `viewsLeftOut: [ { "shot", "name"?, "things": n } ]` (after
`facts`) and one text line after the fact lines:
`view notes left out: s1 9 things, s2 1 thing (unchanged by this step, no person or subject, hiding no person or
subject, named in no person's notes, neither around the camera nor on its sight line to a person or subject);
inspect(s1) and inspect(s2) give them all` (each shot named, as `inspect` of a shot gives that shot's facts only; one
shot: `inspect(s1) gives them all`). A left-out thing may still hide another left-out thing. `n` counts the
distinct things of that shot whose view facts this answer left out. Nothing else in an answer changes; `standing` and
`gone` count what was told, so after an answer that left facts out they count fewer.

Measured on the recorded kernel-arm sessions of rounds 024 and 024b (180 answers replayed at their recorded state):
every answer equal but for the view facts and the new line; view text 543,210 to 393,850 bytes, answer text 772,910 to
645,703 bytes (later evals 334,798 to 233,512); a step that adds the whole scene keeps everything (every thing is changed by it).

## 21 Things that move over time (lang lane, Stage 1)

Words, general only (root rules 1, 5): any thing may be given places at frames, and a thing (in a box project also a
person) may go with any thing. No word names a kind of thing or a kind of path. Stored in the fields the Studio already
plays; nothing new in the document.

| word | declared value (6.2, written only when said) | document field the Studio plays |
| --- | --- | --- |
| `t \| pin(frame, (x, z) or (x, y, z) or a thing or a person, face=travel \| keep)` | thing `pins: [{ frame, x, y, z }]`, `face: "keep"` | the object's `path` (`src/object-path.js` createObjectPath form) |
| `a \| with(b)`, b a declared thing | thing or person `with: "b"` | the object's or the cast row's `parent` = b's id (`src/object-travel.js`, `src/props.jsx` ObjectCarrier) |

- `pin` on a thing (the base refused it: the one corpus script that tried is counted as a meant difference): (x, z)
  keeps the height before, (x, y, z) sets the underside's height, a thing or a person gives its spot on the floor plan
  (height kept); no place holds the place before; `pin(0, place)` moves the thing's own spot. Places are kept to 0.01 m.
- The route (`cc_lang::moving::route_of`): points = the spot then each new place; `speed` = route length x 24 / the last
  place's frame (so the travel window ends there); `timing.cuts` = for each place between the first and the last
  `{ t: frame / last frame, d: arc length to that place / route length }` with flat envelopes (each segment at its own
  steady speed); a wait before the first move is one more cut at the wait's end with `d` = 1e-6 (the thing has gone a
  millionth of the route by then); `faceTravel` = not face=keep; `marks` [], `loop` and `extend` false. After the last
  place it stays (the window has ended). The value is written exactly as createObjectPath returns it, so the Studio's
  loader keeps it byte for byte.
- Refused at the name's line, never dropped (rule 7): a stop between two moves (a route has one travel window; the
  sentence says to declare a second thing), a place outside x, z +-240 or a height outside 0..60, a pin past the
  timeline's last frame, more than 64 places, an average speed (counted from frame 0) outside 0.01..50 m/s, two
  places closer than a millionth of the route in time or distance, face= anything but travel or keep, a group made of
  a thing that has pins or with() (group first, then pin), with() of an unnamed thing, of itself, of a person, a loop
  of with(), and with() on a rig figure of a human project (cc-body does not read a parented rig, CONTRACT-HUMAN.md
  2.3, so it would be neither measured nor drawn; the sentence says to ask the ride with motion()).
- A thing that has pins and goes with another: its route is in the other thing's frame as that thing is declared
  (the Studio composes the carrier's motion with the route); the note says "route on b as b is declared".
- A person that goes with a thing: its row's `x`, `z`, `rot` and pins are where it stands by the thing as the thing is
  declared; the Studio moves it by the thing's travel (carry = where the thing is drawn against where it was authored).
  A sitting or lying rider rests at frame 0 on what the static set carries (a routed thing is not in it, so the
  floor); a later pin may give its height with `y=`.
- What the eval tells (rule 6), one note per moving name the eval touched, read back from the written records with
  `cc_doc::route`: `c: route 14.3 m: f0-f24 (0, 0, 0) turn 90 -> f72 (6, 0, 0) turn 45 -> f120 (6, 0, 8) turn 0; still
  after f120, faces its way of travel` (a held place more than 5 mm from the asked one adds `(asked (x, y, z))`);
  `load: goes with cart (sculpt-k1) over the whole timeline: its spot f0 (...) -> f24 (...) -> ...`;
  `ana: rides cart (sculpt-k1) over the whole timeline, its pins on cart as cart is declared: its spot f0 (x, z) -> ...`.
- Facts (cc-measure `travel`, kind `travel`): for each placed object that moves (`on its route` or `goes with <id>`)
  and each rider of a moving object (`rides <id>`): its origin (the middle of its underside) or its spot at the frames
  its routes are pinned at (0, each cut, the arrival), with its turn, and the distance travelled; `keys: [{ frame, x,
  y, z, turn? }]`. Support, overlap and shot facts still measure the set without these objects, and `notMeasured`
  says so with a new reason (`cc_doc::model` uninterpreted): "placed per frame by its route or the route of the object
  it goes with: drawn there and told in a travel fact; no other fact reads it", and for a rider "rides an object (its
  parent): drawn, and told in a travel fact, where the object's travel carries it; its other facts are measured where
  its own numbers put it, without that travel". An object on a character's bone (`attach`) keeps the old reason.
- Drawn (cc-render `scene_at`, one added call): each object with a route or a group parent, made of plain boxes (in a
  human project also one read by its bounding box), where `cc_doc::route::Placer::world_at` puts it at the frame
  (`src/object-travel.js` sceneObjectTravelMatrixAt without take tracks); each rider's drawn boxes carried rigidly.
- Not in the document, so no word (said, not invented): a span of time for with() (`parent` and `attach` last the
  whole timeline); a stop between two moves; leaning (`marks`), `loop`, `extend`, a speed curve other than one steady
  speed per leg; an object on a body part (`attach { characterId, bone }`: a box person has no bones, and a rig
  figure's bones are the motion writer's, which already puts what a body holds on it). A compiled take's object
  tracks are not read by `cc_doc::route` (cc-body reads them).
- The instruction (`bin/agent/box-script-spec.mjs`, last section): BOX_KERNEL_SPEC and HUMAN_KERNEL_SPEC gain two lines
  after the `read:` line (the human one offers with() for things only); the page path's BOX_SCRIPT_SPEC does not.
- Repaired in review: in a human project a thing read by its bounding box that has a route or goes with a routed
  thing is drawn and told, so its not-measured reason now says "drawn there as its bounding box ... and told in a
  travel fact" (it said "not measured, not drawn"); `cc_doc::route::travel_placed` is the one test both read.
  `del(b)` while a name that stays goes with b is refused at the del line (it was refused at line 0).
- Proof: `node native/kernel/fixtures-moving/measure.mjs <cozykernel>` (generated scripts: every word alone and with
  the words it meets, values at both ends; the Studio's loader, `sceneObjectsAt`, `placementAt` + `carriedPointAt`
  the distance a fact states summed over the Studio's frames, the turns in the notes, what the not-measured list says
  of each mover, and cc-render frames against copies placed by the Studio); `cargo test -p cc-kernel --test moving`.
## 22 The motion method (cc-motion on both surfaces)

`motion { scene, spec, demo?, balance? }` needs no session and keeps no state: one build of the motion engine,
crate cc-motion (the port of `src/lowvis/engine-simple`, PORT-MOTION.md), as `buildClip(spec, scene)` makes it.
`scene` is buildClip's def (frames, characters, props), `spec` the motion spec, `demo` the clip's name (left out:
the spec's own `demo`, as the JS clip has it, and none where the spec has none), `balance` the balance assist on
or off for this build (left out: `LOWVIS_BALANCE_ASSIST=1` of the native process's environment; the WASM module
has none, so off). Answer: `{ clip, aux }` in the value forms of `tools/oracle/js-value.mjs` (typed arrays as
`{"$": "f32", "v": [...]}`, NaN, infinities, -0 as `{"$": ...}`), or `{ thrown: "refusal" | "other", message }`
where the JS engine throws: a refusal carries the engine's own words (`engine-simple: ...`), "other" a failure the
JS engine would answer with its own error (a host builds such a spec with the JS engine). Fields of the wrong kind
are INVALID_ARGUMENT with their path. The native binary and the WASM module answer alike. Where the answer can
differ from the JS engine: `sin cos tan asin acos atan atan2 exp log pow` come from `libm`, whose last bit differs
from the JS engine's on 0.1 to 10 percent of calls (measured on one machine; `x ** 3` the most); where a branch turns on such a value the clips part (PORT-MOTION.md).
`crates/cc-kernel/tests/motion.rs`.

## 23 The pose method (cc-pose, pose and IK editing)

`pose { action, args, active?, frame? }` (session method) runs one motion bus action of the Studio's pose and IK
editing on the session's document, as the Studio's action path runs it (`window.__cozyclay.runStudioAction`):
`ik.setKey`, `ik.removeKey`, `ik.clearKeys`, `ik.moveKey`, `ik.applyPose`, `motion.rangePin.apply`,
`motion.rangePin.remove`, `motion.cut`, `motion.setSegmentSpeed`, `motion.removeSegment`, `motion.trim`,
`motion.resetTiming`, `motion.clear`, `character.setIkKey`, `character.removeIkKey`, `character.clearIkKeys`.
`args` are the action's arguments without its id; `active` is the Studio's selected character (default the first of
the cast), `frame` the playhead (default 0). The motion domain (cc-pose, the port of `src/domains/motion.js` and
`src/commands/motion*.js`) is built over the active scene's cast and each character's rig (rig-model.js, the bind pose
primed, placed on the stage as the Studio places it at `frame`, the take played at the frame).

Answer: `{ receipt, revision, changed }`. `receipt` is the JS's `{ ok, code, message, output }` (a refusal is
`ok: false` with the Studio's code and words, not a kernel error); `changed` the ids of the cast rows the action
changed. A changed document is one transaction labelled with the action id: the rows are written as the project file
saves them (`ikEdits`, `motionTake` with its timing `edit` and merged fixes `baked`; document-mirrors.js), and the shot
document follows a timing edit (cast.js syncTimeline: shots that ended with the take end with it, the length grows to
the content). `tx undo` / `tx redo` step it like every kernel edit. An action the kernel does not run yet answers
`ok: false, code: "NOT_BOUND"` with the part it waits for in `message` (today: the drag's solves and clamps, the
finger gestures), never a receipt as if it had run. A refusal whose code the Studio's receipt schema does not allow
(a range pin's `OUT_OF_RANGE`) answers as the Studio's bus answers it: `INVALID_RECEIPT`, the schema's words.

Gesture form (a drag): `pose { gesture: "begin" }` opens a gesture on the current document; `pose { gesture:
"update", action, args, ... }` runs the action on the document the gesture began from and answers its receipt (the
document does not change yet); `pose { gesture: "commit" }` commits the last update as one transaction
(`{ revision, committed }`; `CONFLICT` when the document changed since begin); `pose { gesture: "cancel" }` drops it.
One open gesture per session.

`crates/cc-pose/tests/sessions.rs` (the recorded actions, step by step) and `tools/oracle/pose/replay-port.mjs` (the
recorded sessions through `cozykernel serve`) measure it against the JS (PORT-pose.md, "pose-bind").

## Lane plan-picture: section 11 superseded

Section 11 ("Render look (cc-render)") and the cc-render rows above describe a crate that is deleted. Every picture
the kernel answers is drawn by the pictures the binary installs (cozykernel: cc-viewport's picture chain on cc-gpu):
the plan from above, a shot, a sheet's tiles, a given camera, frames and video. The sheet's layout and the PNG writer
are `cc-kernel/src/sheet.rs` and `png.rs` (same bytes). A build without the pictures refuses `render` and `frames`
with UNSUPPORTED. The view facts are no longer re-checked against a CPU drawing (`check_views` went with the crate);
`cc-measure/tests/views.rs` keeps their tests. See PORT-BIND.md, "Lane plan-picture".

## 24 The pose method's panels (pose-rest)

The drag form of `pose` (`drag: { solves, end?, apply?, fixMode?, targets?, after? }`, page-pose) takes three more
things, so that every pose and IK edit the Studio page makes runs on the kernel:

- A solve of `kind: "finger"`: `{ kind: "finger", track: <finger id>, curl }` bends the whole finger (the finger panel,
  0 straight to 1 fully bent), `{ kind: "finger", track, target: [x, y, z] }` reaches the fingertip toward a world
  point (motion/fingers.js solveFingerGesture on the live rig). The finger's three joints are keyed on the drag's end.
- A solve of `kind: "poser"`: `{ kind: "poser", bones: [{ name, quaternion: [x, y, z, w], position: [x, y, z] }] }`
  writes Auto Pose's answer (parent-relative locals of the named bones, found as motion/find-bone.js finds them; a
  name the rig lacks is skipped) and touches the tracks Auto Pose keys (`hips`, `spine`, `chest`, `neck`, `head`, the
  shoulders, hands and feet); `track` may be left out.
- Panel presses in `after`, beside `"key"` and `{ breakdown }`: `{ rangePin: draft }` (the range pin panel's Apply:
  the target captured on the rig at the draft's first frame, then `motion.rangePin.apply`), `{ rangePinPreview: draft }`
  (its preview: conflict frames, overlap, where the target is; edits nothing), `{ removePin: pinId }` (its delete),
  `{ moveKey: [from, to] }` (the timeline's key move). A drag of presses that need no Pose mode (key moves only) does
  not open Pose mode, so it runs on a capsule figure's cast too.

The receipt's `output` adds `rangePinPreview` (the panel's preview after the presses, or null) and
`rangePinSelection` (the pin the panel selects, or null), and `told` now carries every toast the domain gave
(`appContext.notify`), each `[en, ko, zh]` with `zh` null where the Studio has no Chinese text of its own (the page's
table answers it). A press the domain refuses is a toast, not a refusal: the receipt is `ok: true`, the document does
not change and `told` says why, as the Studio's panels do.

Section 23 names the finger gestures among the parts an action waits for: since pose-rest they are bound (the solves
above), and no recorded action answers `NOT_BOUND` (PORT-pose.md, "pose-rest").

## 25 The pose method's object pin rebuild (md-pick)

`pose { rebuildPins: true, active?, frame? }` runs the motion domain's object pin rebuild (domains/motion.js
useMotion's effect after the active character's take or the active character changed) on the session's document:
the active character's range pins on an object that is gone lose their keys and get an empty residual list; every
other object pin is baked again on the object as it stands now (its transform, path and carrier at each frame), into
the live IK state only. The pins run in the layer's order and each bake starts again from the saved layer, whose
state replaces the live one (the Studio's order): a pin on a gone object that comes before a pin that is baked gets its
saved keys and residuals back. It edits nothing: no transaction, `changed` is empty, the revision stays. The receipt is
`{ ok: true, output: { live } }` with the live IK state it left, in the saved form of motion-intent-codec.js:
`{ keys: [{ frame, tracks }], pins: [...], pinResiduals: [...], tracked: [track ids], reset }`. `reset` is true when a
pin was baked: the Studio's bake assigns the whole range pin state (createIkState's empty chains, targets and plants
included) to the live state, and the page does the same before it takes the fields. A refusal (no scene, the port
stopped) is `{ ok: false, code, message }`; the page then keeps its live state, as the Studio's bake skipped a pin
that failed. The pose pick over a take is no new form: the page runs it as the motion bus command `ik.applyPose` at the
playhead, so one undo reverts it.

## 26 The motion3 plain-data methods (lane tr-m3core)

`motion.v3.<name> { ... }` needs no session and keeps no state; the native binary and the WASM module answer alike
(cc-kernel `motion_v3.rs` over cc-motion `src/v3`, the port of src/motion3). The page and Node reach it through
`src/kernel/motion-v3.js`, which keeps the JS names: `help` (MOTION_ACTION_HELP, byte-equal), `applyPatch` (a refusal is
INVALID_ARGUMENT whose message is the JS's `MOTION_SPEC_INVALID: ...`; `lenient: true` answers `notes`), `autoSpec`,
`authoredOf`, `installVerdict`, `hybridHint`, `patchTooBroad`, `smallKeyPatch`, `keptFill`, `delta`, `resolveBone`,
`carryEdit`. Other v3 lanes add their methods to the same prefix.
## 27 The MotionBricks fill (cc-motion v3/bricks) and Pose mode's Fill hand-over (tr-m3bricks)

The fill that generates the motion between authored key poses of a motion3 spec (src/motion3/bricks until now) runs in
the kernel. Two parts stay with its host, because the kernel has neither: the motion3 compile (the JS compiler) and the
network's forward pass (onnxruntime on the dev server). The fill asks for them, one at a time, and needs no session:

- `bricks.fill { start: { policy, spec, skeleton, ...options } }` starts a fill. `policy` is `"fill"` (fill.js
  fillSpec; options `at`, `auto`, `targets` 1 or 4, `footLock` "channel" or "speed") or `"native"` (fill-native.js
  fillSpecNative; options `at`, `timing` exact, free, retime or playground, `gate`). `skeleton` is the compiler
  skeleton's `{ model, index, restWorldPos, restWorldRot, landmarks: { sole } }`.
- `bricks.fill { job, answer }` hands the job the answer to its last ask; `bricks.fill { job, cancel: true }` drops it.
- Each call answers `{ job, need: { compile: spec } }` (answer `{ baked, frames: [{ P, R }], groups: [{ kind, subject,
  first, last, worstFrame, count }] }`: the compile's out.baked, out.frames[f].s and qa.groups), `{ job, need: { run:
  feed } }` (the seven input tensors `{ name: { data, dims, type } }`; answer `{ out, tokens, ms }`), `{ done: answer }`
  (the fill's answer, the JS's fields and words) or `{ thrown: { code, message } }` (the JS's error words; code
  TARGET_NOT_READY on an adapted rig, null otherwise).

A job runs the fill from its start on every step and answers the asks it has answers for (the fill is deterministic), so
the host computes each compile and each network call once. `bricks { op, args }` runs one function of the fill's data
side on plain values (somaFK, toCozyPoint, toSomaPoint, somaPose, poseAt, encodePoses, decodeMotion, correctMotion,
frameChannels, unwrapSeries, roundChannels, saneChannels, sparseKeys, joints) for the Smart Primitive runner. The
dev server's host is `mcp/motionbricks/bricks-kernel.mjs`.

`pose { fillSpec: true, frameCount?, active?, frame? }` answers Pose mode's Fill hand-over (motion/pose-fill.js
poseKeysSpec until now) in the receipt's output: `{ spec, frames, keyed }`, the active character's keyed frames read
off its rig posed at each frame, a gap over 46 frames given a middle pose. It edits nothing.
## Document store record functions (lane tr-docstore)

- `doc.constants` (no session): the exported tables and constants of the translated record modules by their JS
  names (OBJECT_LIBRARY, OBJECT_MENU_ENTRIES, SCENE_ATTACH_BONES, MATERIAL_LOOKS, KIT_CATALOGUE, ...).
- `doc.call { fn, args, undefined?, held?, world? }` (no session): the function `fn` of src/scene-objects.js,
  src/material-presets.js, src/light-blockers.js or src/kits/index.js (translated to cc-kernel `doc/`, the JS files
  deleted) for `args`. `undefined` lists argument indices passed as undefined; `held` the ids the page's objects
  document has held (fresh ids skip them); `world` `{ position, scale }` of the page's world scale. A list answer
  holds `i` for input record `i` unchanged and `{ of: i, set }` for `{ ...records[i], ...set }`; null is "the same
  array". A non-finite number travels as `{ number: "NaN" }`. The page and Node call it through
  src/kernel/doc-store.js.

## The motion bus reads (lane m3-bus)

`motion.v3.*` gains the reads the agent bus's motion commands (src/commands/motion3*.js, shot-held.js,
domains/motion/take-source.js, mcp/motionbricks/service.mjs) made of src/motion3, each the cc-motion v3 port of the
JS function it replaces, sessionless and synchronous like section 26: `specId { spec }` -> `{ id }`, `isFillKey { key }`
-> `{ fill }`, `expandPoses { spec, sk? }` -> `{ spec }` (sk `{ hips, ankle }`: the rig's standing Hips and LeftFoot
heights, the only part of a rig poses.js reads; a refusal is INVALID_ARGUMENT with the JS's "MOTION_SPEC_INVALID: ..."
text), `blockingOf { groups }` -> `{ groups }`, `blockingCount { qa }` -> `{ count }`, `blockingSay { qa }` -> `{ say }`,
`fitOutput { answer, budget? }` and `fitFlagged { answer, budget? }` -> the fitted answer, `reportPage { parts, specId,
part, from?, budget? }` -> the page, `motionScene { objects }` -> the compile scene, `specRefusalPath { message }` ->
`{ path }`, `repairOfUse { message }` -> `{ path, shape, example }` or null, `describeTopics {}` -> `{ topics }`.
The page and Node call them through src/kernel/motion-v3.js under the JS names.

## m3-page: motion3 reads of the page's plain modules (lane m3-page)

`motion.v3.motionScene { objects }` answers src/motion3/scene.js motionScene (cc-motion `v3::scene`), and
`motion.v3.entryKinds { entries }` answers carried.js isCarried, isFollow, isSwitch and movesRecord for each
`spec.objects` entry (cc-motion `v3::carried`), both through `src/kernel/motion-v3.js`. The viewport module's
`motion.placedTake { raw, placement?, meta? }` answers motion-v4/track/literal.js placedTake over cc-view's port
(`scene::character_playback::placed_take`), through `src/kernel/motion-kernel.js` placedTake.
