# Scene kernel contract, round 2: human projects

Contract version 2 for human projects; CONTRACT.md (round 1, box projects) stays in force and is not repeated. This
file, the public signatures of the crates and `fixtures-human/` are the shared ground of four lanes that work in
parallel (body, lang, draw, host). A lane fills bodies. A lane that must change a shared signature, a JSON shape or
a sentence of this file says so in its handoff, names the section, and changes this file in the same commit.

Contents: 1 Scope · 2 Document model · 3 Language additions · 4 Motion request flow · 5 Body facts · 6 Video ·
7 Session API additions · 8 Workspace and write scopes · 9 Fixtures and proofs · 10 Open questions · 11 Rules ·
12 What the body lane added and settled

## 1 Scope

A human project (`form: "human"`: people are rig figures that a motion writer animates) runs end to end on the
kernel structure, rough but real:

- the agent writes the set, the cast, the timeline's length and the cameras in the kernel's scene language, in few
  evals;
- it asks for body motion in words; the host runs the motion writer and the lowvis engine that exist today, in
  Node, with no page, from the kernel's document, and installs the result into the kernel's document as the records
  `src/lowvis/studio/install.js` writes today, so today's Studio opens the document and plays it;
- the kernel holds the truth (the document with the installed takes), reads the bodies from the document's data
  (crate `cc-body`), tells body facts and counts the bodies in the camera facts, and draws the figure;
- the video is drawn by the kernel on several threads, or by the Studio from the kernel's document.

The kernel makes no motion. Rust reads installed takes; it never poses a body. The UI stays as it is; the old human
path (the page, the Studio agent's tools, `bin/agent/motion-run.mjs` over a page) is untouched and is the old arm.

Interpreted in this round: rig figures of model `x-bot-tpose` in their jointed-box look, with a raw take or none;
set objects made of plain boxes as in round 1; other sculpt shapes by a bounding shape, said as such; objects a
take's track moves. Carried and named as not measured: imported rigs, edited takes, everything of section 2.5.

## 2 Document model

The document is the project file (CONTRACT.md 4). What round 2 reads beyond round 1:

### 2.1 Rig cast row: `scene.stage.characters[]` (`src/scenes.js:131-174` createCharacterEntry)

| field | type | kernel |
| --- | --- | --- |
| `id` | string | kernel-made `character-k<n>`; a body a motion adds is `lowvis-<writer id>` (`src/lowvis/studio/install.js:251`) |
| `model` | string | `x-bot-tpose` is the rig figure (`src/scenes.js:45`, `src/lowvis/studio/take.js:10`). `y-bot-tpose` and `rig-...` ids: carried (2.5) |
| `posture` | "stand" | written "stand"; not read for a rig figure (its posture is its take) |
| `x` `y` `z` | metres | where the row stands: the rig root's place (`src/motion3/playback.js:1-4`). x, z within +-240, y 0..240 |
| `rot` | degrees, wrapped | the rig root's yaw: 0 faces +z, grows toward +x |
| `scale` | number | times the look's body (`src/lowvis/studio/figure.js:60` bodyScale): the body's size as a share of the rig's own is `scale x look body` |
| `tint` | "#rrggbb" or null | the figure's colour; null: the look's own |
| `look` | "slab" or null | `src/scenes.js:172`. null (the launch look) is read; "slab": carried, 2.5 |
| `hidden` | bool | not measured, not drawn |
| `layer.waypoints` | [] | a rig figure with a take has none (`install.js:267` clears them); a row with a take AND waypoints: 2.5 |
| `motionTake` | object or null | the saved take, 2.2 |
| `parent`, `pose`, `identityImage`, `subject`, `ikEdits`, `adaptedRig`, `rigImport`, anything else | | carried; some make the body not read (2.5) |

A kernel-made row writes the fields `createCharacterEntry` writes, in its order, with `model: "x-bot-tpose"` and
`look: null` (`src/commands/cast.js:87-99`, `src/scene-form.js:25` lookForForm of a human project).

The look and its body: `scene.stage.figureBody` (`src/scenes.js:262-277`) is the body the rows' scales are of: 0.943
for the cube look (`figure.js:18`), absent for the rig's own body (the block look). `cc_body::look_of` reads it; a
kernel-made human project writes `figureBody: 0.943` (the cube look is the Studio's default, `figure.js:26`). The
look's drawn parts are data (`crates/cc-body/data/body-data.json`, from `src/lowvis/looks/solids.js` through
`src/lowvis/engine-simple/body-parts.js` bodyParts): per joint the box round what the look draws on it. Hands are
not drawn in it (the looks' solids leave them out); a body's hand is measured from its wrist and tip (section 5).

### 2.2 Saved take: `characters[].motionTake` (`src/domains/motion/take-source.js:29-48`)

```
{ "schema": "cozyclay.take.v3", "rig": "x-bot-tpose",
  "spec": { "schema": "cozyclay.motion-spec.v1", "fps": 24, "frames": F, "label"?: text,
            "raw": { "schema": "cozyclay.raw-track.v1", "rig": "x-bot-tpose", "fps": 24, "frames": F,
                     "bones": [65 names], "rot": base64, "hips": base64,
                     "objects": { "<object id>": { "pos"?: base64, "quat"?: base64, "vis"?: base64 } },
                     "scale"?: s },
            "lowvis"?: { "name", "scene", "spec", "given", "as", "attached": [...], "ties": { "<prop id>": "<object id>" } } },
  "placement": { "position": [x, y, z], "yaw": degrees },
  "scene": { "objects": { ... }, "others"?: { ... }, "people"?: { ... } },
  "takeId"?: text, "edit"?: { ... }, "baked"?: { ... } }
```

- `spec.raw` (`src/motion-v4/track/codec.js:1-8`, `:74-100`): `rot` is F x 65 x 4 little-endian Float32, the local
  turn [x, y, z, w] of each bone of `native/kernel/crates/cc-motion/rigs/x-bot-tpose.json` in rig order, the Hips one its WORLD turn
  as installed; `hips` is F x 3, the Hips joint's world place as installed divided by `scale`; `scale` (1 when
  absent) is the body size the track is of. An object track's `pos` (F x 3) is the object's base pivot (the middle
  of its underside) in the world and `quat` (F x 4) its turn; `vis` is F bytes, 1 shown, 0 hidden.
- `placement`: where the row stood when the take went in (`src/motion-v4/editor/install-action.js:40`).
- `spec.lowvis` (`install.js:282`): the motion run's name, the writer's scene and spec, `as` (the id the writer
  gave this body), `ties` (which object each prop of that scene is), `attached` (what the install put on a bone).
- `scene`: the set as a compile saw it (`src/motion3/scene.js:48` motionScene): carried, not read.
- `takeId`: a page writes a random id; the host writes `take-<ask id>-<character id>` (section 4).

### 2.3 What cc-body reads (`cc_body`, the single source of where each body part is)

World place of the 65 bones of a row at frame f (f past the take's last frame holds the last):

1. Forward kinematics in the world as installed: the Hips at `hips[f] x scale` with turn `rot[f][Hips]`; every other
   bone `world = parent world x rot[f][bone]`, at `parent place + parent world turn (localPos x 0.01 x scale)`
   (the rig file is in centimetres).
2. Carried to where the row stands now: `p -> row place + Ry(row.rot - placement.yaw) (p - placement.position)`, and
   each turn times that yaw. The Studio plays a take in the rig root's frame, and the root holds the row's place
   (`playback.js:1-4`, `src/motion-v4/track/literal.js:56-73` placedTake).
3. A joint of the 17 (`src/lowvis/rig17.js`) is the bone of its name; its turn from rest is the bone's world turn
   over the bone's bind world turn (`take.js:45-46`).
4. A drawn part: centre `joint place + joint turn (part centre x size)`, turn = the joint's, half sizes `x size`
   (`src/lowvis/pi/render.mjs:141-143`), with `size = row.scale x look body`.

`fixtures-human/generate.mjs` `documentJoints` is this rule in JavaScript; on the fixtures it lands within 0.00002 m
of the engine's own joints.

`cc_body::BodyState` of a shown row of model `x-bot-tpose` without `adaptedRig`:

| state | when | told |
| --- | --- | --- |
| `Posed` | `motionTake` holds a raw track of rig `x-bot-tpose`, 65 bones, and no `edit`, no `baked`; the row has no `ikEdits`, no `pose`, no waypoint, no parent, `look` null; the track's `scale` equals `row.scale x look body` within 1e-6 (`install-action.js:36-37`) | body facts (section 5) |
| `NoTake` | `motionTake` is null and none of the fields above is set | `notMeasured`: `no take: the document holds no pose of this body; the kernel counts it as a box W x H x D m at its place` (the sentence speaks of the kernel's facts; its pictures draw that box by 6.1, and the Studio draws such a row its own way). The box: the look's standing height `x scale` (`figure.js:23`, `:65`) by the box person's width and depth scaled with it (0.5 and 0.22 at 1.7 m, `src/proxy-figure-shape.js:7-21`), on the row's place, turned by `rot` |
| `NotRead(reason)` | anything else: a take without `spec.raw` (a compiled spec), a timing edit, baked fixes, IK edits, a pose, waypoints beside a take, a parent, look "slab", a track of another size | `notMeasured` with the reason; not counted in a shot, not drawn |

Objects a take moves: `cc_body::object_pose_at` gives, for an object id that is a key of a `Posed` body's
`raw.objects`, its base pivot and turn at a frame and whether it is shown, in the world as the track holds them:
the Studio draws an object track there (`src/object-travel.js:73` trackMatrix), so a row moved after its take
carries its body (step 2) and not the objects its take moves. Such an object is measured and drawn where its track
puts it at that frame; without a track, where its record puts it.

### 2.4 Set records a human project's agent writes

Object records are CONTRACT.md 4.2. Round 2 adds:

- Sculpt shapes (`src/sculpt-shapes.js:136`): blob, box, cylinder, torus, frame, lathe, tube, extrude, loft, convex,
  scatter. A part of another shape than `box`, or a box with keys beyond the plain ones, is written by the host's
  prepared recipe (section 3.2): `recipe` exactly as `normalizeSculptRecipeKeeping`
  (`src/sculpt-recipe-partial.js:35`) answers, `footprint` and `height` as `sculptStandingBox`
  (`src/sculpt-recipe.js:316`) gives them, the other fields as `createSculptObject` (`src/scene-objects.js:485`).
- Bounding shape of an object that is not all plain boxes (`ObjectRecord::interpreted()` false, renderer sculpt, no
  parent, route or carrier): one box `footprint.width x height x footprint.depth`, its underside's middle on the
  object's origin, under the object's place, turn and scale. It is measured and drawn as that box, and every fact
  text that reads it names the object with `(its bounding box)`; `notMeasured` lists it once:
  `the kernel measures and draws it as its bounding box W x H x D m: its parts are not plain boxes`. A lane that reads a part's
  true shape replaces the sentence for that shape in this file.
- `made { by, motion, prop }` on a stand-in a motion added (`src/object-made.js`, `install.js:71`): carried.
- `attach { characterId, bone }` (`src/scene-objects.js:272`, `:897`): an object on a bone. Carried, not measured,
  not drawn (CONTRACT.md 4.2); the host writes it when a motion's install attaches a prop (`install.js:274`).

### 2.5 Carried, not interpreted (each named in `notMeasured` with its reason, rule 7)

An imported character (`adaptedRig`, `rigImport`, model `rig-...`: `src/character-rig.js:59-70`); a `y-bot-tpose`
row; a rig row in state `NotRead`; objects of another renderer than sculpt (lights, effects, meshes, cutouts,
primitives made by `object.add`), with a route, a parent or a bone; follow and rail cameras; a take's `scene`;
`stage.keyLight`, `stage.lighting`, `workflow`, assets; other scenes. A box person (`proxy-figure`) in a human
project is read as in round 1.

### 2.6 Timeline length

`scene.shotDocument.frameCount` (24..28800; a scene without a shot document is 360 frames, CONTRACT.md 4.4). The old
human path sets it with `shot.setTimeline { frameCount }` (`src/commands/shot.js:40`, `:170`), and a take's install
grows it to the take, never shrinks it (`src/domains/cast.js:688-694`). The kernel: the language's `timeline`
(section 3.3) and the `timeline` patch op; a motion's install carries a `timeline` op when its longest take is
longer than the timeline.

## 3 Language additions (cc-lang)

Everything of CONTRACT.md 6 holds in a human project. Three words are added (`cc_lang::human::HUMAN_WORDS`), all
general (rules 1, 2, 5): none names a thing, a motion or a scene. In a box project they are not words (a script
that uses the names stays what it was, so the 798 box scripts stay equal to the JavaScript).

### 3.1 People in a human project

```
ana = person(at=(x, z), face=deg, color="#rrggbb", scale=s)
```

A person of a human project is a rig figure row (2.1). `stand` may be written; `sit`, `lie`, `pin(...)` and `y=` are
refused at their line: `ana: a rig figure's posture and travel are body motion: ask with motion("...")`. Declared
value: `{ "kind": "person", "figure": "rig", "at": { x, z }, "face", "color", "scale" }`. A person declared again
keeps its id and its take; when its place or facing changed, the take goes with the row (2.3 step 2) and a note
says `ana: moved with its motion`. `del(ana)` removes the row and its take.

### 3.2 Parts of any shape

```
part(shape, size=(w, h, d), at=(x, y, z), turn=deg | (rx, ry, rz), color=, round=r, <key>=<value> ...)
```

One part of a thing; `box(w, h, d, ...)` stays and is `part(box, size=(w, h, d), ...)`. `shape` is a word; every
named argument beyond `size`, `at`, `turn`, `color`, `round` is written into the recipe part under its own name
with its value (a number, a word, a text, a list or tuple of numbers or of such lists): the shape's own keys, which
the kernel does not know and does not check. `at` is the middle of the part's underside as for a box; `group`,
the ops and the reads of CONTRACT.md 6.1 work on parts as on boxes (a part's box is its `size`).
Declared block: `{ "shape", "w", "h", "d", "x", "y", "z", "turn", "color", "round"?, "keys"?: { ... } }`.

A thing whose parts are all plain boxes is written as in round 1. Any other thing needs the Studio's own recipe
functions, which stay JavaScript: the host asks `prepare { script }` (section 7), gets each such thing's recipe as
written (`parts[]` with `id` "b1", "b2", ..., `shape`, `size`, `position` = the part's MIDDLE, `rotation`, `color`,
`roundness`, and the keys), runs `normalizeSculptRecipeKeeping` and `sculptStandingBox` on it, and hands the answer
to `eval { script, recipes }`. The kernel writes that recipe, footprint and height into the record. A refused
recipe is a `SCRIPT` error at the thing's line with the Studio's sentence; a thing that needs a recipe none was
prepared for is `UNSUPPORTED` at its line. One eval is still one transaction.

### 3.3 The timeline's length

```
timeline(frames)        timeline(seconds=s)
```

A statement, not a name. Sets `frameCount` (seconds x 24, rounded; 24..28800). Refused at its line when a declared
shot, a pin or an installed take would end past the new length (the base cuts or moves shots,
`src/commands/shot.js:170-176`; the kernel refuses and names what is in the way). `inspect` writes it first:
`timeline(240)`. The spec a model reads says the clip's length is in the context and can be set.

### 3.4 Body motion asked in words

```
m1 = motion("the request, in any language", who=[ana, bo], frames=n)
```

Declares a motion ask. `who` names people (all rig figures when absent); `frames` is the clip's length from frame 0
(the timeline's length when absent). A take plays from frame 0 of the timeline and fills its body's whole motion
(`install-action.js:43` replaces the row's take), so an ask has a length and no start frame. Declared value:
`{ "kind": "motion", "words", "who": [name] | null, "frames": n | null }`.

The eval writes no record. It adds an ask to the kernel block (section 4) and the observation lists it. Declaring
the name again with other words, people or frames is a new ask (a change to a motion is another request whose
words say what to change and keep; the writer starts from the motion its takes keep, `bin/agent/motion-kept.mjs`);
the same value again writes nothing. `del(m1)` removes the name and the ask's entry; installed takes stay with
their people. `inspect` shows an ask with its state: `m1 = motion("...", who=[ana])  # motion-k1 installed, 216 frames`.

### 3.5 Shots, queries

- A shot's subjects may be rig figures. Framing from a size word reads `SceneProbe::figure_bounds` (section 12),
  which for a rig figure is `cc_body::bounds_at` at the shot's first frame. `over=shot | travel` stays refused with round 1's
  sentence, "box people" replaced by "this kernel" (section 10.4).
- `facts(ana)`: the body facts of section 5. `gap(a, b)` with a rig figure reads its box at frame 0.

## 4 Motion request flow

```
agent            host (Node, bin/agent)                    kernel                         writer + engine (Node)
  | eval(script with m1 = motion(...))  ->  eval  ------->  ask motion-k1 "asked"
  | <- observation: asks [motion-k1]   <------------------  (one transaction)
  |                 doc  -------------------------------->  the document
  |                 describe = rows of the document
  |                 runMotion(describe, invoke)  ------------------------------------->  scene, spec, clip, report
  |                 installClip(clip, run) collects ops
  |                 fulfil { ask, ops, result }  -------->  ops + ask "installed" (one transaction)
  | <- facts of the installed bodies   <------------------  observation
```

1. The ask, in the kernel block (`stage.kernel.asks[]`, counter `motion`):
   `{ "id": "motion-k1", "name": "m1", "words": text, "who": [character ids], "frames": n | null, "status": "asked" | "installed" | "notInstalled", "revision": r, "result"?: { ... } }`.
   The observation of the eval gains `"asks": [ { "id", "name", "words", "who": [ { "name", "id" } ], "frames" } ]`
   for the asks it wrote, and its text one line each: `asked: m1 (motion-k1) for ana, bo: not made yet`.
2. The scene. The host reads `doc` and builds what the page's `describe` command answers, as far as
   `studioScene` (`src/lowvis/studio/scene.js:123`) and `keptTakes` (`bin/agent/motion-kept.mjs`) read it:
   `{ "characters": <stage.characters rows>, "objects": <scene.objects rows>, "document": { "activeSceneId", "scenes": [...] }, "figure": <look name> }`.
   Rows are the document's records unchanged (they hold `footprint`, `height`, `motionTake`). `parts` (the drawn
   shape of an object, `src/lowvis/studio/tops.js:78`) is given for every shown sculpt object, measured as the page
   measures it and with the same functions, in Node: `objectParts` over the meshes `buildSculptGroup`
   (`src/sculpt-geometry.js:137`) makes of the object's recipe, under the object's scale. An object of another
   renderer has no `parts`, so the writer is told its box alone (`scene.js:223`, `ids.unmeasured`). People outside
   `who` are left out of `characters` the writer may animate.
3. The run. `runMotion` (`bin/agent/motion-run.mjs:141`) unchanged in what it does: `hub.command("describe")` is
   answered from step 2, `words` is the user's message of the turn, `note` the ask's `words` and two fixed
   sentences the host makes from the document: `The clip is <n> frames long (<s> s at 24 fps).` (the ask's frames,
   or the timeline's length when it names none, 3.4) and, where the script's names of the people are not the ids
   the writer's scene lists them under, `The people this note names, by their ids in the Studio scene below: ana =
   character_k1, bo = character_k2.`; `invoke(action, args)` is step 4. No draft (`drafting` not given). The
   writer, its manual, its tool and the engine are not changed; of the request the base builds, the one sentence on
   what the Studio agent does after the writer (it gives the writer's props a look and adds the rest of the set,
   `bin/agent/motion-request.mjs`) is left out, because here the set is made before the motion and a prop the
   writer adds stays the plain solid it is.
4. The install. `installClip` (`install.js:176`) runs editor actions; the host answers each by building patch ops
   (CONTRACT.md 7.1) with the Studio's own record functions, and returns `{ affectedIds, authored: true }`.
   `fixtures-human/generate.mjs` `editor()` is the reference for the first six rows:

   | editor action (`install.js` line) | ops | made with |
   | --- | --- | --- |
   | `object.sculpt { name, placement, recipe, made }` (72) | `add` in objects | `createSculptObject`, `updateSceneObject`; id `sculpt-<ask id>-<n>` |
   | `object.update { id, patch }` (75, 198, 204, 211) | `set` in objects | `updateSceneObject` |
   | `character.add { character }` (259) | `add` in characters | `createCharacterEntry`, `look` of the form; id `lowvis-<writer id>` |
   | `character.update { characterId, patch }` (263, 266) | `set` in characters | `createCharacterEntry` |
   | `character.clearWaypoints` (267) | `set` `layer` | |
   | `motion.v4.install { characterId, raw, label, lowvis }` (283) | `set` `motionTake` | `decodeRawTrack`, `placedTake`, `takeSource`, `normalizeTakeSource`; `takeId` `take-<ask id>-<character id>` |
   | `object.add { kind: sphere | cube }` (73) | `add` in objects | `createSceneObject` (`scene-objects.js:299`) |
   | `object.attach`, `object.detach` (274, 198) | `set` `attach` | `setSceneObjectAttach` (`scene-objects.js:897`) |
   | `object.remove`, `character.remove` (177-178, 236, 248) | `remove` | |

   plus `{ "op": "timeline", "frameCount": F }` when the longest take is longer than the timeline (2.6).
5. `fulfil { "ask": "motion-k1", "ops": [...], "result": { "name", "installed": true, "report", "missing", "frames", "clipSeconds", "tookSeconds", "compiles", "characterIds", "objectIds", "used", "writer"? } }`:
   the ops and the ask's new state in ONE transaction (label `motion`), so one `tx undo` takes the motion back.
   Ops are applied as `patch` applies them; a refused op refuses the whole call and the ask stays `asked`.
   `fulfil { ask, "result": { "installed": false, "notInstalled": text, "report"?, "missing"? } }` with no ops marks
   it `notInstalled`. The answer is an observation (CONTRACT.md 8): the head line `motion m1 installed: <n> frames
   on ana, bo | <counts>` or `motion m1 not installed: <text>`, then the facts not told before (the bodies'), and
   `result.report` and its Missing line word for word. `asks { "status"?: "asked" }` lists the asks.

Nothing a model reads says a motion exists before `fulfil` answered `installed: true` (rule 7). How the agent's
tools wait for a motion (the eval answers at once and a later call answers the result, or the eval waits) is the
host lane's, section 10.1.

## 5 Body facts (cc-measure `body`, from cc-body)

A fact is CONTRACT.md 9's shape. Subject: the cast row's id. Metres to 0.01, degrees whole, frames whole. Every
number comes from the document: the take's joints, the look's parts, the set's boxes (and bounding boxes, 2.4).
Constants are `cc_measure::body`'s, each with the line it keeps.

| kind | fields | text (after the frames) | keeps the meaning of |
| --- | --- | --- | --- |
| `pose` | `at: [ { frame, hips: [x, y, z], facing: deg \| "up" \| "down" } ]` | `f0 hips [0.02, 0.97, -0.01] facing 86; f72 hips [...] facing 74; ...` (every place with its frame, the line `motion-facts.mjs` writes) | `bin/agent/motion-facts.mjs:24-28` hipsAt (facing = the Hips joint's forward on the floor plane, 0..359; up or down when its level part is under 0.5), `:49` the frames: 0, the first frame of each action of the body's kept spec (`spec.lowvis.spec[<as>]`), the last; at most 8 (`:8`, `:31`). No kept spec: frame 0, the last, and 6 spread between |
| `travel` | `distanceM`, `seconds`, `speedMps`, `verbs`? | `walk: 2.03 m in 6.1 s (0.33 m/s)` / `moves 2.03 m in 6.1 s (0.33 m/s)` | `src/lowvis/pi/measure.mjs:280-298`: the Hips joint's path on the floor plane over the frames it moves faster than 0.05 m/s; one fact per run of walk, run or push actions of the kept spec (`:257`, `:283-289`), else one over the take. Steps and cadence need the engine's foot contacts, which no document holds: not told |
| `floor` | `lowestM` (negative: under), `part`, `atFrame` | `right foot 0.03 m under the floor at f77` | `measure.mjs:65` (lowest joint), `:75-76` (toe tip and sole of each foot, `solve.js:41-42`), told past 0.01 m under (`:89-90`); one fact per body and run of frames |
| `inside` | `objectId`, `part`, `depthM`, `atFrame`, `frameCount` | `RightFoot 0.18 m inside sculpt "post" at f77, deeper than 0.024 m on 24 frames` (the part by its joint's name, as inside.mjs names it; the limit to the millimetre) | `src/lowvis/pi/inside.mjs:58`, `:177`: a drawn part deeper than 0.025 m x the body's size inside an object's box; one fact per body and object over the frames it holds, at its deepest |
| `contact` | `objectId`, `part` ("left hand", "right hand", "left foot", "right foot", "seat"), `at: [x, y, z]` in the object's frame from the middle of its underside; the fact that counts the rest: `more`, `longestFrames` | `seat meets sculpt "bench" at [0, 0.45, -0.13] of its own frame`; `meets sculpt "ground" at 7 more places, each for 21 frames or fewer` | `src/lowvis/studio/contacts.js:30-34`, `:58-72`, `:97` with no engine facts: a hand (wrist to tip, 5 points), a foot's sole (heel, middle, toe) or the seat (the Hips less 0.13 m x size, over the box's footprint) within 0.03 m x size of a box, or in it, for 3 frames in a row; a place that moves over 0.1 m starts a new fact; of one body on one object the 6 longest are told and one more fact counts the rest (`:35` ROWS, `:194` cut, as `:199` contactLine tells an object's rows). "meets" is on the box, within that distance of it, or in it |

- A fact against an object read by its bounding box ends `(its bounding box)`.
- Nothing is told as a hold, a reach or a miss of a target: those are the engine's own facts of a compile; the
  writer was told them while it wrote, and its report carries what is missing. The kernel tells geometry.
- Camera facts (CONTRACT.md 9): a rig figure is a subject and a thing of `view`. Its outline is the union of its
  drawn part boxes at the frame (a `NoTake` body: its box); `size` reads the 8 corners of `cc_body::bounds_at`;
  `cut`, `behind`, `hidden` read the corners of its part boxes as round 1 reads a box person's outline points. The
  camera anchor of a key (CONTRACT.md 10.4) is the mean x and z of the subjects' Hips at that key's frame.
- Order: per person in cast order `pose`, `travel`, `floor`, `inside`, `contact`, each earliest first; then round
  1's order. `clear` is not told for a rig figure.
- Ground truth: `fixtures-human/<name>.facts.json` (`agent.bodies`, `travel`, `bodies[].frames[]`, `inside`,
  `contacts.fromClipAlone`). The JavaScript measures against the motion's own props; the kernel measures against
  every set object, so it may tell more (the wall of `h03`), never less.

## 6 Video

### 6.1 Drawn by the kernel, on several threads (cc-render)

`cc_render::render_frames_threaded(doc, view, from, to, width, height, dir, threads)`: the frames of
`render_frames`, each byte the same whatever `threads` is (0: one per core; 1: one by one). `std::thread` only, no
outside crate; a frame is drawn whole by one thread from a shared read-only document and the decoded takes. The
`frames` request takes `"threads"` (wired; absent: 1). WASM stays single-threaded: `frames` is native only.
The figure: `cc_render::figure::figure_boxes(doc, frame)` gives each shown rig figure's part boxes (2.3 step 4);
they are drawn as round 1's boxes are (CONTRACT.md 11), in the row's `tint`, else the look's white (`#f4f4f2`,
`src/lowvis/looks/cube.js:30`), the right side's limbs 0.72 as bright so left and right read
(`src/lowvis/pi/render.mjs:143`); a `NoTake` body as its one box. `cozykernel frames ... --threads n` (cc-cli).

### 6.2 Drawn by the Studio from the kernel's document

The project file the kernel wrote (`doc`, two-space JSON) is opened by a Studio of the same tree in a headless
browser and exported as the page exports today (`export.shotVideo`, scope timeline: `src/commands/export.js:17`),
so the picture is the existing one. A new harness file beside `harness/box-run.mjs` does it (draw lane):
`--project <file> --tree <dir> --out <mp4> --port-base <n>`; it answers the frames, the seconds the export took,
the renderer string, and fails loud when the page refuses the document. The measuring arm of this round uses 6.2
for the human arm and reports 6.1's time beside it (the host lane's switch names which).

## 7 Session API additions (cc-kernel)

| method | params | result |
| --- | --- | --- |
| `new` | `"form": "human"` | a human project: no cast, `figureBody` 0.943; the summary's `counts` gain `"takes"` |
| `prepare` | `{ "script" }` | `{ "recipes": [ { "name", "line", "recipe" } ] }`: what the host must make before the eval (3.2); writes nothing |
| `eval` | `"recipes"?: { "<name>": { "recipe", "footprint", "height" } \| { "error" } }` | the observation, with `"asks"` (section 4) |
| `asks` | `{ "status"?: "asked" \| "installed" \| "notInstalled" }` | `{ "asks": [...] }` |
| `fulfil` | `{ "ask", "ops"?, "result" }` | an observation (section 4.5) |
| `frames` | `"threads"?: 0..256` | as before |
| `measure`, `inspect { facts }` | | body facts among the facts |

`prepare`, `asks`, `fulfil` answer `NOT_BUILT` in the skeleton. cc-wasm answers them through `Kernel::handle`
unchanged.

## 8 Workspace and write scopes

```
native/kernel/
  CONTRACT.md  CONTRACT-HUMAN.md
  crates/cc-body     new: rig tables, saved takes, joints, drawn parts, object tracks
  fixtures-human/    shared ground truth (section 9)
```

Dependencies: cc-doc <- cc-body <- cc-measure <- cc-render; cc-lang as before (it asks through `SceneProbe`).

| lane | writes | reads only |
| --- | --- | --- |
| body | `crates/cc-body/**`, `crates/cc-measure/**` | the rest |
| lang | `crates/cc-lang/**`, `crates/cc-kernel/**`, `crates/cc-doc/src/{store,ops,journal,snapshot}.rs` | the rest |
| draw | `crates/cc-render/**`, `crates/cc-cli/**`, new files of the measuring harness for the Studio-drawn video (outside this repository) | the rest |
| host | `bin/agent/**`, `package.json` scripts, `test/**` (new files), the measuring harness's run switches (outside this repository), `crates/cc-wasm/**` and `src/kernel/**` only if the page must change to follow a human project | the rest |

Owned by the contract, changed only with a note in the handoff: both contract files, `Cargo.toml`, `Cargo.lock`,
`fixtures/**`, `fixtures-human/**`, `tools/**`, `crates/cc-body/data/**`, and in cc-doc `json.rs`, `math.rs`,
`model.rs`, `probe.rs`, `error.rs`, `lib.rs` (additions are fine with a note). Each lane keeps its tests in its
own crates or folders. Where a lane needs another lane's body before the merge, it tests against the fixtures:
the draw lane draws `facts.json` `bodies[].frames[].parts`; the lang lane frames from a measurement double (as
round 1's core lane did); the host lane installs with `patch` in its tests until `fulfil` is merged (its product
code calls `fulfil`).

## 9 Fixtures and proofs

`fixtures-human/` (README.md there says how each file is made): `h01-stand`, `h02-walk` (a body through a post),
`h03-sit` (a bench built before the motion), `h04-two` (a body and a block the install adds; a tracked object),
`h05-imported` (an imported row carried). Per case the document before and after the motion, the hand-written
scene and spec, and the facts today's JavaScript computes.

- contract (now): `cargo test --workspace` green with `cc-body` in it; the ten fixture documents come back byte
  for byte through `Document::parse`; the JavaScript kernel tests pass unchanged.
- body: joints and part boxes equal `bodies[].frames[]` within 0.0001 m at every sampled frame, lowest points
  equal; `pose` texts equal `agent.bodies`; `travel` distance, seconds and speed equal `travel`; `inside` equals
  `inside` (part, deepest frame, frame count, depth within 0.005 m: the JavaScript reads the look's true solids, the
  kernel their boxes; each difference listed); `contact` equals `contacts.fromClipAlone`; the box facts of round 1
  unchanged on `fixtures/`.
- lang: the three words; `prepare` and `eval { recipes }` write the record the Studio's functions give for every
  shape of `src/sculpt-shapes.js:136`; asks through `eval`, `fulfil`, undo, a journal replay; the 798 box scripts
  still equal.
- draw: the same PNG bytes for `threads` 1, 2 and 0 and against round 1's `render_frames`; frames a second at 1280
  x 720 and 1920 x 1080 on this machine and on the measuring machine; a fixture's figure on the picture where its
  part boxes project; the Studio-drawn video of `h03-sit` and `h04-two`.
- host: a human turn with no browser from a hand-written spec in place of the writer (`runMotion`'s `deps`), whose
  document equals the fixture's up to ids and takeIds; one real turn with the measuring model; the old human path
  unchanged (`git diff` of its files empty).

## 10 Open questions a lane settles (and says how in its handoff)

1. host: how the four tools wait for a motion. Today the motion tool answers `started` and `motion_result`
   collects it, and the agent is told to ask for motion before it builds the set (`MOTION_TOOL_PARAGRAPH`,
   `bin/agent/studio-prompt-lowvis.mjs:44`). Keep that order of work with general sentences only; nothing in the
   spec may claim what the kernel does not do.
2. body: the pose the Studio draws for a rig figure with no take. If the document determines it, replace the
   `NoTake` box by that pose and the sentence in 2.3; if not, the box stays and stays said.
3. body + lang: a document changed while a motion was written (the set moved under an installed body). The facts
   are measured on the document as it is; the kernel does not refuse the edit as the Studio's motion door does.
4. lang: `over=shot | travel` for rig figures. Takes are in the document now, so a held or travelling camera can
   be fitted from `cc_body::bounds_at` over the shot's sampled frames; or keep refusing with the sentence.
5. lang: a shorter `timeline` than a shot or a take: refused here; say if the base's cut-and-move is wanted.
6. draw: how the Studio opens the kernel's file with no user gesture (round 1's review of the host lane opened
   22 kernel documents in a Studio of the base's `src/`; fixture `06-human-carried` crashes the base page at
   `project.open`, `src/domains/motion/motion-intent-codec.js:65`: check that the human fixtures open).
7. host: `describe`'s `parts` for objects read by their bounding box (none today, section 4.2), and whether the
   Studio agent's own body facts (`used`, `motionFit`, `gaps`) are still told beside the kernel's.
8. all: the page. In a human project the page keeps its old path and does not load the kernel module; whether it
   should follow a native session is not in this round.

## 10a What the lang lane added and settled

(Placed before section 11 so that each lane's notes merge without meeting another lane's at the end of the file.)

Additions (no shared signature changed except the ones noted):

- `cc_lang::EvalOptions` gained `revision` (the revision the eval's transaction makes; written on the asks it adds).
  `cc_lang::EvalOutcome` gained `asks` (the asks the eval wrote, as the observation lists them).
- `cc_lang::declare_human`, `cc_lang::human::{MotionAsk::to_value, set_asks, take_id, live_takes,
  reframe_after_install, Reframed}`; `cc_lang::eval` writes a human project's document as `eval_prepared` with no
  recipe (a thing that needs one is `UNSUPPORTED` at its line).
- cc-doc `probe.rs`: `SceneProbe::figure_bounds(doc, character, frame)`, the default method the body lane added,
  written here in the same words so the two lanes merge without a difference. The language frames a shot from a
  size word and answers `gap(a, b)` through it (3.5).
- Declared value of a part (3.2): a block of `box(...)` and of `part(box, size=...)` with nothing else is round 1's
  `{ w, h, d, x, y, z, turn, color }`; any other part is `{ shape, w, h, d, x, y, z, turn, color, round?, keys? }`
  with `turn` three numbers when the part turns about more than the vertical. `round` is 0 to 1. A key's value is a
  number, a word, a text or a list of them; a word that names a function of the script (`item=box`) is that word;
  `true` and `false` are 1 and 0, as everywhere in the language. A key named `id`, `position`, `rotation` or
  `roundness` is refused (the kernel writes them). Roundness is written for a box (0.1 unless `round=`) and only
  with `round=` for another shape (the Studio refuses it on a cylinder).
- `prepare`'s recipe numbers are to 0.001 (size, middle, turn), as box-script.mjs thingRecipe rounds a box. The
  prepared answer may carry the Studio's `skipped` list (`[{ id, error }]`); each is told as a note
  `<thing>: part <id> left out: <error>`.
- Observation of a human project (section 4.1): it starts with `"form": "human"` (the sign: a run's step log names
  `kernel.eval.human` when the observation it logs carries it), `counts` writes `parts` for `boxes` and the head line
  `<n> things (<m> parts)`, the parts the records hold; `asks` follows `notes`. Text lines after the notes:
  `asked: m1 (motion-k1) for ana, bo[, <n> frames]: not made yet` per ask written (`for every person` when it names
  none), then `motion asks not made yet: m1 (motion-k1), ...` for the asks still waiting that the eval did not write.
  A changed timeline adds the note `timeline: <n> frames (<s> s)`. The line of `facts(<thing>)` counts `parts`.
- An ask's `who` is the cast ids it names; empty when it names none (the host reads that as every rig figure).
  Declaring the name again with other words, people or frames: an ask still `asked` is replaced (so a host never
  runs a stale one); an answered one stays in `asks` as the record of what was asked and made.
- An ask still `asked` follows the names, as a shot's subjects do (CONTRACT.md 18): after every eval its `who` is
  the ids of the people its declaration names that are in the scene. A person deleted and declared again has a new
  id, and the ask holds it. A named person who is not in the scene is left out with the note `m2: ana is not in the
  scene: its ask (motion-k2) now names bo`; an ask left with none of the people it names goes with its name:
  `m1: its ask (motion-k1) is removed: ana is not in the scene, and it names no one else`.
- `del(m1)` removes the name and its ask's entry and says so in a note: `m1: its ask (motion-k1) is removed`, with
  `; the take it installed stays on ana` when a person still holds a take this ask set.
- A motion declared again with the same request writes nothing (3.4). When its ask was answered, the eval says how
  it stands, so a motion that was not installed is not taken for asked again: `m1 (motion-k1): not installed:
  <text>; the same request again asks nothing new` (or `installed, <n> frames`, or `installed, its take since
  replaced or removed`, the states `inspect` writes). One that still waits is named by the waiting line.
- `fulfil`: `ask` is the ask's id or its script name; only an `asked` ask is answered (`INVALID_ARGUMENT`
  `motion-k1 is installed already: a change of a motion is another ask`); `installed: true` needs ops that set a take
  on at least one cast row (else `INVALID_ARGUMENT`, nothing written), so no answer says a motion exists without a
  take; `installed: false` takes no ops. The head line's `<n> frames on <names>` is read from the document: the
  longest take among the rows whose take the ops changed, those rows by script name. `<counts>` is the head's counts
  and `<n> takes`. The answer carries `"ask"` (the ask as stored) first.
- The stored ask (4.1) gains `"took": [ { "id": <cast id>, "takeId": text | null } ]` once installed: the rows whose
  take the answer set and each take's `takeId`, read from the document in the install's transaction. What the
  kernel later says of that motion's takes is read from it and the records: a row holds the ask's take while its
  take carries that `takeId` (a take without one: while no later installed ask set a take on the row).
- `fulfil` frames again the shots framed from a size word whose subjects include a row the answer set a take on:
  from the shot's own declared intent, at its first frame, on the body as the take puts it there (an installed take
  is a change of the people a shot is framed from, as a person an eval moved is, CONTRACT.md 6.3). In the same
  transaction, so one undo takes take, ask and cameras back. A shot with a fixed camera and a shot whose record a
  page edited keep their camera. The answer lists them in `changed.reframed` and in the line after the head:
  `reframed s1, s2: framed again from their subjects where the installed motion puts them at each shot's first
  frame`; a shot that could not be framed keeps its camera and says `s1: not framed again, its camera stays:
  <reason>`. After an install the `size` and `view` facts of EVERY shot are told where they are new (an installed
  motion changes what each shot shows of its bodies), not only of the shots framed again.
- `inspect` of a human project starts with `timeline(<frameCount>)`; a motion name's line ends
  `# motion-k1 asked, not made yet`, `# motion-k1 installed, <n> frames` (n: the longest take among the rows that
  still hold a take this ask set), `# motion-k1 installed, its take since replaced or removed` (no row holds one:
  a later motion for the same person replaced it, or the person is gone), or `# motion-k1 not installed: <text>`
  (the text on one line). `inspect { name }` of a motion adds `status`.
- `revision` (the summary) of a human project counts rig figures among `people` and adds `takes`.
- `gap(a, b)` with a rig figure is answered in the observation (`gap(ana, table) = 1.14 m`, the body's box at frame
  0 through `SceneProbe::figure_bounds`, or `gap(...): not measured: <reason>`); in the script its value is null.
- A person declared again at another place carries its take; the note is `ana: moved with its motion`, and when
  the take moves objects, `ana: moved with its motion; what its motion moves (crate) stays where the motion puts it`
  (an object's track is in the world, section 2.3).
- The kernel block of a box project is round 1's: no `asks`, no `motion` counter.

Settled:

- 10.3: the facts are measured on the document as it is; `eval` does not refuse an edit under an installed body, and
  a person declared again at another place carries its take.
- 10.4: `over=shot | travel` stays refused at its line: `over=shot is not built for this kernel yet: ...`.
- 10.5: `timeline(n)` refuses at its line what the scene holds past it (a declared shot's end, a shot record, a box
  person's pin, an installed take: `timeline(100): shorter than what the scene holds: shot s1 ends at frame 199;
  the timeline needs at least 200 frames`). The `timeline` patch op (CONTRACT.md 7.1, a page's edit and the
  install's op) does what the Studio does: a shorter length moves a shot that starts past it to the last frame, of
  shots on one start frame the one stored later stays, each end is cut before the next start and the last frame,
  camera keys move into their shot (src/shot-authoring.js repairShots, repairKeys); a box person's pin past it stays
  (round 1 refused both; CONTRACT.md 19's owner-mode note no longer needs the page's whole-document commit for it).
- A page's edit of a rig figure's row marks its name `edited` only when a field its line says changed (`x y z rot
  tint scale model hidden`): an installed take or cleared pins leave the line true.

Not done by this lane, and what a tree shows before the lanes meet: in this lane's own tree `cc_measure::Probe`
does not answer `figure_bounds` for a rig figure yet (the body lane's crate does), so there a shot framed from a size
word on a rig figure is refused with cc-measure's sentence, and `crates/cc-kernel/tests/human_own_measure.rs` says
`NOT RUN` in its output and compares nothing; with the body lane's crate it runs the whole turn on the kernel's own
measurement. The committed `src/kernel/cc-kernel.wasm` is the skeleton's build (rebuild with the host lane's
`build:kernel-wasm`; the page loads it only in a box project, where the one change is the `timeline` patch op).
A row a Studio made has no script name: `motion(who=...)` and a shot's `subjects=` cannot name it (an ask that
names no one is for every rig figure). In a shot framed from a size word, `view=` turns from the first subject's
row facing (`rot`), not from where its body faces at that frame.

## 10b What the host lane added and settled

- 10.1 settled: the eval waits for its motions. `bin/agent/human-kernel-tools.mjs` eval: `prepare`, the Studio's
  recipe functions for what it names (3.2), `eval { script, recipes }`, then every ask the session holds as `asked`,
  oldest first and one after another (a later writer reads the scene the earlier install left), each made by
  `runMotion` and answered by `fulfil` (`bin/agent/human-kernel-motion.mjs`). The tool's answer is the eval's
  observation text and then each `fulfil` observation's text, so the first line that says a motion exists is the
  kernel's head line after the install (rule 7). The order of work the base asks for (`MOTION_TOOL_PARAGRAPH`: the
  motion first, then the set) is not carried over: the writer here reads the scene as the eval leaves it, which the spec
  says in those words and nothing more (`HUMAN_KERNEL_SPEC`, `bin/agent/box-script-spec.mjs`: the box kernel's text
  where the language is shared, edited where the kernel's human project differs; no tip, no per-motion word).
- 10.7 settled: `parts` in the describe answer for every shown sculpt object, measured on the Studio's own meshes
  of its recipe (section 4.2); on 14 documents (6 made by the kernel, three of them with cylinder, blob, torus and
  frame parts and parts turned about three axes, and 8 of `fixtures-human/`) the writer's first prompt and its drawn
  shapes are byte for byte the base page's on 14. A ball or a box under 0.05 m tall that an earlier motion added (a
  sphere or cube object, not a sculpt) is told by its box with no shape. `used`, `motionFit`, `gaps` and `contacts`
  of the Studio agent's motion answer are not told (installFit reads the page's drawn looks): the kernel's body facts
  are told instead, and `used` is kept in the ask's `result`.
- The writer's note (4.3): the ask's words, the clip's length (the timeline's when the ask names no frames, so "the
  whole clip" is what the writer is asked for), and each person's script name beside the id the writer's scene lists
  it under (the cast rows have no name, and the writer reads `character_k1` where the agent wrote `ana`).
- The writer's request is the base's but for one sentence (4.3): found as what `requestOf` adds for a note, so it
  follows the base's wording, and taken out in the `runScene` the flow is handed (`human-kernel-motion.mjs`
  `afterNote`, `writerDeps`); the old path's files are not touched.
- The `fulfil` result's `report` ends with the writer's Missing line and `missing` is not given beside it: the kernel's
  answer tells `report` and then `missing`, which told the same words twice.
- A motion whose install an editor action refused is answered not installed with that action and its reason
  (`the motion was made, but its install was refused at <action>: <code>: <message>`); the base's sentence for it names
  a later call that installs the kept motion, which this path has not. What stops the motions after the script ran (the
  kernel, the Studio's record modules) is told after the eval's own answer, never in its place:
  `not every motion ask was made: <reason>. An ask not answered above still waits, and the next eval makes it.` An ask left `asked` (its motion undone, its eval stopped) is made by the next eval, whatever its script;
  the spec says so, and that `del(m)` removes the ask.
- The install (`bin/agent/human-kernel-install.mjs`): each editor action of section 4.4 runs the Studio's own record
  function on a copy of the scene; ids `sculpt-<ask id>-<n>` and `object-<ask id>-<n>`; a new object is stamped
  `made.by: "agent"` as the page stamps an agent's write, without the page's turn number; `object.attach` writes the
  install's local place (the install always gives one); `object.sculpt` with `edits` and an attach without a local
  place answer `UNSUPPORTED`, which stops the install and answers the ask not installed with that reason. The ops are
  the difference between the kernel's scene and the copy (removes, whole-field sets and unsets, adds in order, a
  `timeline` op when a take is longer). On `h02`, `h03`, `h04` the installed rows equal the fixtures up to ids, names,
  takeIds, the take's label and the writer's ids (`test/lowvis/verify-human-kernel.mjs`).
- The Studio's record modules need three.js (`src/scene-objects.js`), which the npm package does not ship: they are
  loaded by a computed address, so the human kernel path runs from a source checkout only (as the kernel binary does),
  and says so in words when they do not load; `test/verify-package-agent-imports.mjs` still walks the sidecar clean.
- `bin/agent/box-headless.mjs --form human [--threads n] [--studio-video <script> --port-base <n>]`: a human project's
  headless turn (the figure look must be the cube look the kernel's project is of; the writer's route is
  `writerRoute` over the environment, exit 3 when it has none). The kernel's video of a human project is the
  `timeline` view when the kernel has it (the shots one after another otherwise); with `--studio-video` the Studio's
  video is `video.mp4` and the kernel's `video-kernel.mp4`, both timed in `result.json`. Logged for the step log:
  `kernel-answers.jsonl` (each eval and fulfil answer as JSON text), `motion-runs.jsonl`.
- `src/kernel/cc-kernel.wasm` is rebuilt from the merged crates (`npm run build:kernel-wasm`); the Studio sidecar's
  `COZYCLAY_KERNEL=1` route is unchanged: a human project in the Studio keeps its old path (10.8).

## 10c What the draw lane added and settled

Additions (no existing signature changed; `View` gained a variant):

- `cc_render::Prepared::of(doc)` reads a document once for any number of frames: the set and, in a human project,
  `cc_measure::body::World` (the bodies with their decoded takes, the objects those takes move).
  `render_prepared(&Prepared, &RenderRequest)`; `render`, `render_sheet`, `coverage` and `render_frames` read
  through it. A picture of a human project draws each object a take's track moves where the track puts it at that
  frame (left out where the track hides it), an object read by its bounding box as that box, every shown rig figure
  as `figure::figure_boxes` gives it, a body with no take as its one box; a figure the kernel does not read (an
  imported rig, `NotRead`) is not drawn. A box project draws what round 1 drew, byte for byte.
- `cc_render::figure`: `LOOK_WHITE` (`#f4f4f2`), `RIGHT_SIDE_MILLI` (720: a part whose joint name starts with
  `Right` is drawn at 0.72 of the colour), `part_color`, `boxes_of(doc, bodies, frame)`. `figure_boxes` of a box
  project is empty (its rig rows are carried, CONTRACT.md 2).
- `render_frames_threaded(.., threads)`: `std::thread::scope`, each thread takes the next frame not taken; a frame is
  drawn whole by one thread. `render_frames` is `threads = 1`. `thread_count(threads, frames)`: 0 is
  `available_parallelism`, never more threads than frames. On an error the first failing frame's error is answered
  (frames other threads finished may be on disk). WASM still answers `UNSUPPORTED` before any thread.
- `View::Timeline` and `cc_render::timeline_frames(doc)`: the whole timeline as the Studio's export with scope
  "timeline" records it. Frame count (`src/domains/shots.js:406`, `src/App.jsx:2933`, `src/timeline-extent.js:11`):
  the longest saved take of the cast when a row holds one, else `frameCount`; never ending before a shot's last
  frame. Camera: a frame a shot owns through that shot's camera; a frame no shot owns through the camera of the last
  shot that ended before it, at its last frame, else of the first shot at its first frame. The Studio draws such a
  frame through the camera its page held when the export started, which no document holds: on those frames the two
  videos may differ in the camera (their count is the same). No shot: `NOT_FOUND`.
- Outside this lane's crates (said here as section 8 asks): cc-kernel `view_of` maps `"view": "timeline"`, and
  `frames { view: "timeline" }` without `from` / `to` draws frames 0 to `timeline_frames - 1`. The request's
  `threads` was wired by the lang lane.
- `cozykernel frames ... [--view plan|shot|timeline] [--threads n]`, `--from` and `--to` optional with `--view
  timeline`. Defaults kept from round 1: without `--view` and `--shot` each frame is drawn through the shot that owns
  it (a frame no shot owns is `NOT_FOUND`), and `--threads` is 1. `--view timeline --threads 0` is the Studio's
  whole timeline on every core.

Settled:

- 10.6: the Studio opens the kernel's file with no user gesture through its action door:
  `window.__cozyclay.runStudioAction("project.open", { serialized: <the file's text> })`, as round 1's review did.
  The measuring harness's `harness/studio-draw.mjs` (outside this repository) does it and then exports as
  `harness/box-run.mjs` exports the old arm. All ten human fixture documents open and export; round 1's
  `06-human-carried` still does not settle in the page after `project.open` (the base page's own failure).

Done by the host lane: `bin/agent/box-headless.mjs` reaches the threads and the whole timeline by sending
`"threads": 0` and `"view": "timeline"` in its `frames` request (at this lane's base it drew only the frames inside
shots, one by one). A human project with no shot answers `NOT_FOUND` to `view: "timeline"`; `view: "plan"` draws it,
and the headless run falls back to it.

Added by the draw lane's review:

- `crates/cc-cli/tests/video.rs`: a human project written in the kernel's language and answered through `fulfil`
  with the takes of `h04-two`, then `frames { view: "timeline" }` through the protocol and through the binary. The
  frame counts it holds (216, 192, 300) are the ones the Studio's export recorded when it opened the same three
  documents (a timeline of 264 frames with a take of 192 and a last shot ending at 215; 192 with 192; 300 with one
  shot over it). `crates/cc-render/tests/draw.rs` gained a frame between two shots and before the first one, the
  timeline's length for each case of take, shot and `frameCount`, and an object a take moves drawn at its track.
- `render { view: "timeline", frame }` (and `cozykernel render --view timeline`) answers one frame of that video.
- `harness/studio-draw.mjs` (6.2) answers `seconds` (how long the export took), `frames`, `renderer`, the look the
  Studio was launched with, and `page_differs` (each count of the page that is not the file's). It ends with exit
  code 1 when the page holds fewer cast rows, fewer takes or fewer rows that play a take than the file holds: the
  page keeps a take it cannot read and draws that body standing, which the kernel names in `notMeasured`.
- Seen when the same documents were drawn both ways (not a comparison of pixels): the Studio's launch look draws
  every figure white (`src/lowvis/looks/cube.js:123`, a row's tint is not used), the kernel draws a row in its tint;
  past a take's last frame both hold the body's last pose.

## 11 Rules this contract leans on and strains

Kept: no word, record or code for one object, motion or scene (1, 2): `part` takes any shape by name, `motion`
any words, `timeline` a number; a body fact is a measurement with no threshold beyond the base's own and no
instruction (6); what is not read is named with its reason, a body without a take is said to be a box, an object
read by its bounding box says so in every fact, and no answer says a motion exists before it is installed (7);
the box path and the old human path are untouched (10). Strained: 3 (cc-body and the body facts are new pre-built
machinery; they earn their place only where a page was needed before); 4 (the kernel decodes takes and runs
forward kinematics, which the page did; framing a shot from a size word is engine work, moved, not grown; the
recipe functions and all motion stay JavaScript, so two languages read one document: the fixtures hold them
together); 5 (a motion ask has a length and no start frame, because a take fills its body from frame 0: a model
cannot ask for motion over a later stretch alone, as it cannot on the base).

## 12 What the body lane added and settled

Additions (no existing signature changed but the fields named):

- cc-body: `Body` gains `at` and `yaw` (where the row stands now), so `pose_at` and `object_pose_at` read no
  document; `Look` gains `solids` (each convex solid the look draws, from `src/lowvis/looks/solids.js`); new
  `Solid`, `Carry`, `q_mul`, `q_rotate`, `q_conj`, `yaw_quat`, `corners`, `aabb_of`, `boxes_at` (a body's part
  boxes, or its one box with no take), `no_take_box`, `hips_at`, `decode_bytes`, `Tables::joint`, `tip`, `look`.
- `crates/cc-body/data/body-data.json` gains `looks.<look>.solids` (`{ joint, c, h, v, n, e }`), written by
  `fixtures-human/generate.mjs` from the base's own solids; the fixtures it writes are byte for byte the same.
- cc-doc `probe.rs`: `SceneProbe::figure_bounds(doc, character, frame)`, a default method that answers
  `person_bounds`; `cc_measure::Probe` answers a human project's rig figure from `cc_body::bounds_at` (3.5: the
  language frames a rig figure through it; `person_bounds` has no document to read a take from).
- cc-measure: `Set::bounded` and `set::bounded` (2.4: in a human project only; a box project's set is round 1's);
  `body::World` (`set_at`, `figures_at`, `boxes_at`, `object_frame`, `label`), `body::not_measured` (also
  `cc_measure::not_measured`), `body::box_depth`, `ball_depth`, `part_depth`, `prepared`; `shot::frame_check_with`,
  `shot::seen_at_with`, `shot::Figures`. `cc_measure::facts` puts the body facts first and lists `not_measured`.
- `crates/cc-measure/tools/body-corpus.mjs` (motions made by rule, compiled and installed by the base's code, with
  what today's JavaScript tells), `examples/body_corpus.rs` (the comparison), `tools/body-surfaces.mjs` (native
  against WASM on human documents).

Settled:

- 5 `inside`: measured against the look's true solids as inside.mjs measures them (the box first, then the solid
  by separating axes), not their boxes. Against another rig figure: the boxes round both bodies' drawn parts, said
  in the text. Nothing is left out by the spec's words (a sit, a hold): the kernel reads no aux, so it may tell
  more, never less.
- 5 `contact`: each plain box of an object is a box (the JavaScript reads a prop's one box).
- 5 shot facts: a rig figure is a subject and a thing of `view` in a human project only; a box project's rig rows
  stay carried (CONTRACT.md 2). The objects a take moves stand where the take puts them at each sampled frame.
- 10.2: not settled from the document: the box stays and is said (`notMeasured`), and what the page draws for a
  rig figure with no take was not checked.
- 10.3: measured on the document as it is; a row moved after its take carries the take (2.3 step 2).

Done by the body lane's review outside its write scope, one line each, so that the merged kernel needs no further
edit: `cc-kernel/src/observe.rs` `not_measured` and `cc-wasm/src/lib.rs` `not_measured` list
`cc_measure::not_measured(doc)` (a box project's list is `Document::uninterpreted`, unchanged); `cc-lang/src/records.rs`
`intent_camera` frames through `SceneProbe::figure_bounds(doc, ...)`. The language's `gap(a, b)` with a rig figure
(section 3.5) asks `figure_bounds` in the language lane's own review; asked through `person_bounds` a rig figure
answers `<id> is a x-bot-tpose character: only a box person's place and box are read from its row`.

Changed by the review (sections 2.3, 2.4, 5 hold the new text):

- An object a take moves is read in the world as its track holds it, not carried with a row moved after the take
  (the Studio draws it so); only the body goes with the row.
- `contact` says `meets ... at [x, y, z] of its own frame` (a part in a box is not on it, and every other place a
  fact tells is in the world); of one body on one object the 6 longest contacts are told and one fact counts the
  rest, as the base's line does. `inside` writes its limit to the millimetre (0.025 m x the body's size).
- `pose` writes every place with its frame (`f0 hips ...; f72 hips ...`): after the fact's `f0-95` a place without a
  frame read as the place over all of them.
- `inside` against another body names it by its script name when the kernel block binds one, else by its id.
- The two `notMeasured` sentences of this round say `no take: ...; the kernel counts it as a box ...` and `the kernel
  measures and draws it as its bounding box ...`: a video drawn by the Studio (6.2) shows the figure and the shape
  the Studio's way, the bounding box in the kernel's picture is checked here (the same PNG bytes as the box), and
  the figure's drawing is cc-render's (6.1), so the body sentence claims no picture. Neither holds the word
  "installed", which before a motion is made reads as a claim.
- A hidden rig figure is not listed (it is neither measured nor drawn, as a hidden box person).
- `cc_measure::person_bounds` and `placement_at` refuse a row that is no box person with
  `<id> is a <model> character: only a box person's place and box are read from its row` (round 1's sentence said
  "only box people are placed by the kernel in this round", which a human project makes untrue).

## 13 What the facts lane added and settled: the motion tool's told fields

The agent of a human project is told of a motion what the Studio agent's motion tool tells on the page path of a
plain turn (`bin/agent/motion-door.mjs` motion_result, with the facts of the writer's last compile,
`bin/agent/motion-facts.mjs`), no fact made by the kernel arm itself (rules 2, 6, 7).

1. The host builds that answer with the tool's own code over the run (`createMotionDoor`, `answerOf`), the install's
   `contacts`, `sides` and `gaps` from `bin/agent/motion-fit.mjs` `installFit`. The page's `contact_gaps` query is
   answered in Node by `src/lowvis/studio/gaps.js` `contactGaps` over the meshes the Studio builds of each object
   (`human-kernel-install.mjs` `drawnGroups`: a sculpt's recipe by `buildSculptGroup` under the object's scale; a
   sphere or cube stand-in as `src/props.jsx` Primitive draws it). An object of another renderer draws no mesh there and
   its gap line says it is not drawn. The facts (`facts`: compile, frames, seconds, actions, bodies, rows) are
   `factsOf` of the writer's last compile, as a plain turn's draft reads them.
2. `fulfil { result: { ..., "told": { <field>: value, ... } } }`: that answer less what the kernel's own words say
   (`ok`, `report`, `missing`, `installed`, `notInstalled`, `undo`, and of an installed motion `frames` and
   `characters`, which its head line says). It is kept with the ask's result in the document.
3. The fulfil answer's text tells `told` after the report and its Missing line, field by field in the host's order,
   no word added (`observe.rs` `told_lines`): a nested field is named by its path joined with spaces (`facts actions
   ana (character-k1): 0-95 walk`); a text gives one line per line of it, `path: text`; a number or a true / false
   `path: value` as JSON writes it; a list one line per item (a text item as text, another item as its JSON); an
   empty list or object and a null give no line.
4. Not told, as the path has none of it: a draft (`draft`, `standIns`, `propsSet`, `factsSince`, which say what
   changed since a draft the agent was told), and `motionFit` (the eval waits for the writer, so no other call
   changes the scene meanwhile).
5. The page's agent knows the Studio ids the fields name people by; this path's agent knows the script's names. So
   `told` begins with `people`: `{ <script name>: "<writer's id> (<Studio id>)" }` for each person the writer
   animated that the kernel block names (`human-kernel-motion.mjs` `peopleOf`, the form `factsOf` names a body in),
   told as `people ana: character_k1 (character-k1)`. It is the kernel's own binding of names to rows, no motion fact.
## 14 Whole recipes: `sculpt` and `edits` (objects lane)

The page path writes objects with the Studio's sculpt tool (`object.sculpt`: a recipe of parts of any shape,
roundness, cutters, mirror, repeat, scatter, colours and materials; `object.sculpt { id, edits }`; `object.duplicate`).
Parts written one by one (3.2) cannot carry a parent, a repeat, a detail, a gradient or loft sections, and a group
moves its parts' middle to its spot, so a recipe the page path writes is not stored the same. A human project gains
two general words (`cc_lang::run::shapes::WORDS`; in a box project they are no words):

```
chair = sculpt(recipe, at=(x, z) | (x, y, z), turn=deg, scale=s | (sx, sy, sz))
c2 = sculpt(chair, at=, turn=, scale=)          a copy: at and turn default to the source's; scale multiplies its scale
chair = chair | edits(edits)                    part by part, by part id
```

`recipe` is a text holding the recipe as the Studio's tool takes it: `{ "version": 1, "parts": [...] }` or the parts
list alone, JSON or the same written as a JavaScript object literal, on one line (a script's text does not span lines). `edits` is a text holding
`[{ "set": partId, ... } | { "add": part } | { "remove": partId }]`. The kernel reads neither.

- Shape-size ask: `prepare` (3.2) lists such a thing with `recipe: { "sculpt": text, "edits": [text], "key": text }`.
  The host (`bin/agent/human-kernel-shapes.mjs`) answers with the Studio's own functions as `object.sculpt` runs
  them: `normalizeSculptRecipeKeeping`, then `patchSculptRecipeKeeping` for each edits, `sculptStandingBox`,
  `expandSculptParts` and `sculptBuildReport`: `{ key, recipe, footprint, height, skipped?, said }` or
  `{ key, error }`. `said` is the tool's summary without its name and id (`Sculpted: <n> parts, <w> × <d> m, <h> m
  tall.` or `Patched <ids>: ...`, then `Box check: ...`); the eval's notes carry it as `<name>: <said>`. No size is
  made in the kernel or in the host: every number is the Studio's.
- The record is `createSculptObject`'s for that recipe and placement: x, y, z and rot as given (clamped to the
  Studio's limits with a note, not rounded to the centimetre), `scaleX/Y/Z` the thing's scale (0.01..100 each, the
  Studio's object limits), recipe, footprint and height the host's. A name declared again keeps its record id.
- In the script the thing is one box: the answered footprint and height times its scale, its underside's middle on
  the record's origin, as the kernel measures it (2.4). `on`, `at`, `move`, `turn`, `facts`, `gap` read that box.
  During `prepare` the host has not answered, so the box is 1 m; only `eval` writes. `group` and a list refuse a sculpt
  (each sculpt or copy is its own name) and `color` refuses one (its colours are its parts'), each at its line.
- `inspect` writes the line `name = sculpt('<recipe as written>', at=(x, y, z), turn=, scale=) | edits('...')...`
  however many statements made it, so the listing and a later turn's context hold the whole recipe. In the listing
  (`inspect {}`), a sculpt of the same recipe and edits as an earlier listed one of scale 1 is written as a copy of it,
  `name = sculpt(earlier, at=(x, y, z), turn=deg, scale=(...))`, which writes the same record (measured on 8,030
  recorded copies in 1,188 projects: every listing evaluated again wrote the same records; the listing holds 18 % of
  the characters of one recipe per copy). `inspect` of one name writes its whole recipe.
- The agent's tools (`bin/agent/human-kernel-tools.mjs`): `inspect("sculpt")` answers the Studio's description of
  `object.sculpt` (read from `src/commands/objects.js` as text, not imported: the sidecar stays off the page's
  renderer) and the build guide (`studio-guides.mjs GUIDES.build`), each changed only where a tool name or a way of
  calling differs; the first eval of a run that writes a sculpt ends with the build guide once. The sentences on a
  close-up picture are cut: the kernel arm draws none (rule 7). The instruction (`box-script-spec.mjs`
  `HUMAN_KERNEL_SHAPES_SPEC`) adds the `sculpt` line and the Studio prompt's sentences on what a thing is built of,
  taken from its text at run time with its catalogue primitives named `box()` and `part()` (a thing a viewer looks at
  is not stacked of them; they are for ground, walls, slabs and blocking; ground cover; coplanar faces; ground and big
  surfaces).
- Not on the kernel arm: the close-up picture of the page's tool, the page's turn review after edits, the copy colour
  of `object.duplicate`, a sculpt's tilt (rotX, rotZ), a parent link between records, glow, opacity, catalogue
  primitives and text objects.

## 15 The kernel makes the recipes (host lane, round 4)

- `prepare { script, make: true }`: each need also carries `made`, the kernel's own answer (crate cc-shape, the port
  of the functions section 3.2 and section 14 name: `prepareRecipes`, `prepareSculpt`, `readRecipeText`,
  `refusedText`; the same object key for key and the same text byte for byte), or `host`, the reason the kernel
  leaves that need to the host: `json-error-words` (a recipe or edits text that is not JSON even as an object literal:
  the answer quotes the JS engine's own parse error), `text-holds-half-a-pair` (a `\u` escape of half a UTF-16
  pair, which a Rust text cannot hold), `text-cut-in-a-pair` (an answer whose text the JS cuts inside a UTF-16 pair:
  the refusal list at 900 units, the build report at its room, a quoted value; the kernel leaves every answer holding
  U+FFFD to the host). A head longer than 239 units gives the report a room of 0, as the JS's negative room does.
  Without `make` the answer is as before.
- `make { needs: [{ name, recipe }] }` (no session): the same answers for needs given outright, `{ made: [answer |
  { host }] }`, for a host's replay and an oracle.
- The host (`bin/agent/human-kernel-tools.mjs`) sends `make: true` unless `COZYCLAY_JS_SHAPES=1`, passes `made` to the
  eval as it is, makes the rest with the JS functions, and counts both (`onShapes`, the headless result's `made`).

## 16 The kernel answers the motion asks and the writer's tool (told lane, round 5)

Supersedes, for the kernel arm, section 4.5's host-made answer (the host's `told` and `ops`), section 13's (facts lane)
JS fields and section 15's `host` reasons and `COZYCLAY_JS_SHAPES` switch. Code: `crates/cc-kernel/src/told.rs`,
`json_words.rs`, `shapes.rs`; host: `bin/agent/human-kernel-motion.mjs`.

- `answer { words, figure, env?, memoryKey?, writer?, withFulfil? }` (on a session) -> `{ answered: [{ ask, answer,
  run: { installed, name?, notInstalled? }, fulfil? }], writer?: { ask, name, args }, error? }`. The asks the session
  holds as `asked`, oldest first, answered by crate cc-told (the port of the JS fulfilAsks: the writer's scene and
  request, the install on a copy of the scene, the fit, the contact gaps and drawn parts on the meshes crate cc-shape
  builds, the facts) with the session's own `fulfil`. An ask whose writer has not run ends the call with `writer`: the
  arguments of the writer's session (runScene's). The host runs the session and calls `answer` again with `writer: {
  ask, name, result }` (result: the session's record; `final.clip` and `compiled[].clip` as the clip or its file);
  the steps before the writer are made again on the same document and give the same request, and `name` keeps the
  run's name. `env`: the host's `COZYCLAY_*` and `LOWVIS_*` switches. `memoryKey` defaults to the session's name (as
  the JS's `key`). `error`: what stopped the asks after the answered ones; those stay asked.
- `compile.open { options, tool? } -> { tool, clipFile, outDir, state }`, `compile.call { tool, args } -> { answer,
  state }`, `compile.prepare { tool }`, `compile.shapes { tool, shapes }`, `compile.close { tool }` (no session): the
  motion writer's tool (crate cc-told `CompileTool`, the port of `src/lowvis/pi/compile-tool.mjs`; motions built by
  crate cc-motion, a refusal answered with the engine's own words). `answer`'s images are `{ data, mimeType }`; the
  tool writes its clip file and pictures where `options` say. A tool that throws answers `{ thrown }`.
- `prepare { make: true }` and `make` answer every need (no `host` field any more): a text the JS engine does not read
  as JSON is answered with that engine's words (`json_words.rs`); a half of a UTF-16 pair (a `\u` escape of one, a
  text cut inside a pair, a quoted half) is written U+FFFD (the change PORT-told.md lists). The host sends `make:
  true` always; `COZYCLAY_JS_SHAPES` is gone.

## 17 The Studio's pictures are drawn on the GPU (lane bind-video, PORT-BIND.md)

- `render` through a shot camera (`shot`, the shot that owns `frame`, `view: "timeline"`), `frames` of those views
  and `cozykernel video` draw the Studio's picture: the document at the frame through cc-view's draw list with the
  export camera of the frame, bound by cc-viewport (looks, sculpt meshes from cc-shape, lights and shadows, the
  stage set, effects), with the finish look of the project's form, drawn by cc-gpu's pass graph on the machine's GPU
  (Metal on macOS, Vulkan on Linux), the code in `crates/cc-viewport/src/picture.rs` and `crates/cc-cli/src/pictures.rs`.
  They used to be cc-render's boxes. The plan (`view: "plan"`) and the sheet (`view: "sheet"`) stay the kernel's
  diagrams (cc-render), as before.
- A new field `toon` (default true): the Studio's view setting "Toon look"; false draws the stock picture (with the
  stage's contact occlusion where its `ao` > 0). A box project draws its plain look either way. cozykernel's flag
  `--toon on|off`.
- Only the native binary draws them: the kernel built without its pictures (the WASM module built from this tree, the
  kernel's own tests) answers `UNSUPPORTED` with that reason (the committed `src/kernel/cc-kernel.wasm` predates this
  section; no page code asks it for a picture). A machine whose only adapter is missing or a software one answers
  `UNSUPPORTED` with the cause: nothing is drawn on the CPU in its place.
- `frames` answers `{ files, renderer }`: `renderer` says what drew them (`sign` "kernel-picture-cc-gpu", backend,
  adapter, driver, frames, milliseconds, the programs drawn around). `cozykernel video` answers the same `renderer`
  and pipes `rawvideo rgba`. With `COZYKERNEL_PICTURES_LOG=<file>` each range drawn appends that record as one line.
- What the agent sees: the `render` tool's shot picture (`render { shot, frame }`) is now the Studio's picture of the
  shot, not boxes; its plan and sheet are unchanged.

## 17 Effects in the scene language, and what the pictures draw (lane lang-effect)

The page path makes an effect with its tools (`object.add { kind: "effect" }`, `object.set { effect }`); the kernel arm
had no word for one. A human project gains one general word (`cc_lang::run::effects::WORDS`; in a box project it is no
word):

```
e = effect(kind, at=(x, z) | (x, y, z) | thing, turn=deg | (rx, ry, rz), rate=, life=, size=, grow=, speed=, spread=,
           gravity=, wind=(x, y, z), area=(x, y, z), color=, opacity=, additive=, width=, seed=)
```

- `kind` is a preset of `src/effects/effect-record.js` (`EFFECT_PRESET_NAMES`); every option is a field of the stored
  `effect` under its own name, refused at its line outside the range of the page's wire schema (`EFFECT_VALUE_SCHEMA`).
  `color=` takes the script's colour words (as `box`'s), written as `#rrggbb`.
- The record (`crate::effect_record`, a one to one port of `normalizeEffect`, `effectPresetSet`, `mergeElementSet` and
  the row of `createSceneObject("effect")` / `normalizeSceneObject`) is the row the page stores for `object.add { kind:
  "effect", name, placement: { x, y, z, rot } }` then `object.set { effect: { preset: kind, ...options }, rotation }`,
  key for key and in the same key order, except `id` (`effect-k<n>`, the kernel's counter) and the page's `made: { by }`
  (who made it; the kernel's name block says it). Place as given (clamped to the Studio's limits with a note), angles
  wrapped as the Studio wraps them. A name declared again keeps its record id.
- In the script an effect is one thing of no size at its place; `at`, `move`, `turn`, `on`, `pin` and `with` move it as
  any thing (a route, a group). A group or a list does not hold it; `color()` does not colour it.
- `inspect` writes `e = effect("kind", at=(x, y, z), turn=..., <options as given>) | pin(...) | with(...)`, which writes
  the same record again.
- `notMeasured` (`cc_measure::drawn`) says what each picture draws: an effect's row names its kind, rate and life (a
  trail its width) and says that shot pictures, sheets and videos (cozykernel, on the GPU) draw the particles the
  Studio's simulation gives it where the record is at each frame, the plan does not draw it, and no fact measures it;
  hidden, rate 0 and opacity 0 rows say that no picture shows it; a row on a bone says it is drawn from the record's
  numbers. A sculpt read by its bounding box: `the kernel measures it as its bounding box W x H x D m (its parts are
  not plain boxes); the plan draws that box; shot pictures, sheets and videos (cozykernel, on the GPU) draw its parts`
  (supersedes the sentence of 2.4); the routed and the box project's sculpt rows say the same of their pictures.
- `render { view: "sheet" }`: each tile is the Studio's picture of its frame through the shot cameras, drawn by the
  installed pictures (cozykernel, cc-gpu), laid out and numbered by `cc_render::sheet`; a build without pictures refuses
  a sheet as it refuses a shot. `cc_render::render_sheet` (the boxes diagram) is deleted. The plan stays the diagram.
- The instruction (`box-script-spec.mjs`, last section) adds the `effect` line with the fields named as the Studio's
  own declaration names them (studio-elements.js `object.effect`, at run time) and says what the plan and the pictures
  draw of a thing that is not all boxes.
- Every other row that said "not drawn" now says what the pictures draw, read from its record (`cc_measure::drawn`):
  a hidden record (it, an object above it, or a figure carrying it: `isEffectivelyHidden` with the cast) says no picture
  draws it; an empty says no picture draws it, or only its glow's halo; a light says the pictures light the scene with
  it (and draw its glow's halo); any other object, a routed or carried one and a part that is not a plain box say the
  plan does not draw it and the pictures draw it (its parts) where it is at each frame, while it is shown. A figure the
  kernel does not read says the plan does not draw it and the pictures draw its figure (hidden: no picture); an
  imported rig keeps "not drawn" (cc-view does not draw its mesh). A shot with no camera key says the pictures draw it
  through the shot camera's preset framing. The empty and the light keep the JS's own branch (props.jsx).
- A name declared as an effect and then as another thing (or the other way) gets a new record; the old one goes, as
  for a name whose kind changed.

## Lane plan-picture: the plan drawn by the installed pictures

The rows above that name cc-render (6.1 `render_frames_threaded`, `figure_boxes`, `Prepared`, `timeline_frames`, the
plan and the sheet "stay the kernel's diagrams") describe a crate that is deleted. The plan is the Studio's picture of
the document from above, drawn by the pictures cozykernel installs (cc-gpu), framed on the floor the deleted plan was
fitted to (`cc-kernel/src/plan.rs`); the sheet's layout is `cc-kernel/src/sheet.rs`. The notMeasured rows now say the
plan draws what the other pictures draw ("the plan does not draw it" is gone). See CONTRACT.md and PORT-BIND.md,
"Lane plan-picture".

## 18 Lights, looks and the stage in the scene language (lane lang-span)

The page path's agent sets, with its object and stage tools, what the kernel arm's language could not say. Of every
tool and option of this tree's page agent (722 rows, the lane's measure), 68 rows were gaps with a document field the
page stores; three general words close them, each field
under the page's own name (rules 1, 5; in a box project none is a word, so a box script runs as before):

```
l = light(point | spot | directional, at=(x, z) | (x, y, z) | thing, turn=deg | (rx, ry, rz), color=, intensity=,
          range=, angle=, softness=, shadow=, flicker=, aim=(x, y, z) | thing | person)
t | set(hidden=, opacity=, glow=None | colour | (colour, intensity, halo))
stage(preset=, keep=[...], keyLight=(x, y, z), intensity=, warmth=, color=, sky=, skyTop=, ambient=, hemiSky=,
      hemiGround=, fill=, fog=, exposure=, shadowSoftness=, envLight=, ao=, hdr=, hdrRotation=, hdrIntensity=,
      hdrBackground=, floor=, environment=, style=, hasEnvSheet=, shotAspect=, cameraPresetId=, sensorId=)
```

- `light` (`cc_lang::run::look_words`, record `cc_lang::look_record`): the row of `object.add { kind: "<type>-light",
  name, placement }` then `object.set { light, rotation }`, key for key and in key order, except `id` (`light-k<n>`).
  Without a height it hangs at the page's `placeY` (1.5, 3, 6 m). `aim=` a thing or a person is written `{ id }` of
  its record once every record of the eval has one. A directional intensity above 4 is clamped as the page clamps it,
  with a note. In the script it is a thing of no size, as an effect; a group does not hold it; `color()` refuses it.
- `set` on any thing (a box, group, part, sculpt, effect or light): `hidden`, `opacity` (0.05..1, refused outside)
  and `glow` as `object.set` / `normalizeSceneObject` store them (`opacity` right after `hidden` and only below 1,
  `glow` after the record's own fields, before `effect`); sets of one declaration merge in order, a glow member by
  member. A declaration without a set writes a new record shown, solid and without glow. A record written again keeps
  each look field the page gave it (the outliner's hide, `object.set`) unless the script says that field now or said
  it at the earlier eval (then the script's value, or the default when it no longer says it); a glow said over one the
  page gave merges over it, as `object.set` does. A group or a list refuses a member that carries a set. The thing's declared value carries it as `look` (only when said).
- `stage` (`cc_lang::run::stage_word`, record `cc_lang::stage_record`): a statement, no name. Per line, the recipe
  (`stage.applyLighting { preset, keep }`, `LIGHTING_RECIPES` ported) then the fields (`stage.set`, merged and
  normalized as `normalizeStage` / `createSceneStage`); lines run in order. Numbers outside an element's range are
  refused at the line (as `patch_elements` refuses them; `stage.set` would clamp); `None` for a nullable field and an
  empty text are taken (as `stage.set` takes them; `patch_elements` refuses them). An `hdr` id the page's normalizer
  drops is stored as none with a note (the page's dropped path). The eval tells the stage it then holds.
- `inspect` writes each light as `light(...)` with its options, a written line (light, effect, sculpt) with its
  `| set(...)`, and after `timeline(...)` one `stage(...)` line of every field that differs from the default stage
  (after its recipe); running the listing again writes the same records and stage fields.
- What the pictures draw (rule 7): the kernel's shot pictures, sheets and videos draw lights, hidden records, glows
  and the stage (measured by changed pixels of a shot frame); they do not read a record's `opacity`, and the eval says
  so for each see-through record (`look_record::look_told`).
- Not said, with the reason (inventory `gap` rows): an object shown or hidden over a span of frames (the page stores
  it only as a switch channel of a character's take, written by the motion tools; no document field outside a take,
  so a scene word would be behaviour the page does not have); text objects; kits; imported files; rail and follow
  cameras; a key's ease; a person's hidden, model, subject and identity picture; grasp sockets; a shot caption and
  target model; the location picture; `collisionPolicy: avoid`.

## 19 The shot camera of a frame no shot owns (lane dv-camera)

Supersedes the camera sentence of `View::Timeline` in section 10b: a frame no shot owns, and a shot whose sample
answers no camera (a shot without camera keys, or a rail or follow shot without a track there), are drawn through the shot camera of the page opened
on the document (cc-view `shot_camera::opened_page_camera`: MoveRig, or the follow rig, at the opening playhead,
frame 0, from ShotRig's seed; with no shot at all the seed itself). This is the camera the Studio's export leaves
there (App.jsx `applyExportFrame`: `sampleAt(..).camera ?? context?.framing`, else the live shot camera untouched;
the live camera of a page just opened stands where MoveRig put it at playhead 0). Measured: the export camera of the
picture corpus 594 of 594 captures the same as the JS's drawn camera (was 593; the one was a frame past the last
shot). A Studio whose playhead the user moved before exporting holds that frame's camera instead; no document stores
a playhead, so the kernel takes the opened page's.

## Lane plan (round 024h): the plan is the Studio's plan diagram

Supersedes "Lane plan-picture: the plan drawn by the installed pictures" for the plan (the sheet, a shot and a given
camera are unchanged). `render { view: "plan" }`, `eval look=plan`, `frames { view: "plan" }` and
`cozykernel video --view plan` draw the picture the Studio's agent reads as its top view: `src/plan-diagram.js`
(`capture_plan_png`, verify_result visual "plan"), ported one to one in
`cc-viewport/src/tool_picture/plan_diagram.rs` and drawn on the CPU by `tool_picture/canvas.rs`: the grid with its
metre labels, each shown object's footprint (largest first, a group's members in its hue) with its name, each shown
person as a circle with its facing and its name, every shot camera's wedge (the current shot's filled, its label
with the side of the action line), the current shot's action line with its length, and each blocked sight line (a
subject of the current shot that props hide from its camera: a red line from the camera to the subject and the
blocker's footprint outlined in red); the legend. It is drawn from
the records of the active scene as the page holds them (a text record's footprint measured from its words): stored
places (a take does not move a footprint or a circle), the shot under the
frame as the current shot, the frame's export camera as that shot's camera (the page's live shot camera under the
playhead), every other shot from its first key. The framing fits every footprint, person and camera with a 1.5 m
margin, at least 6 m deep, at most 30 m across (then centred on the cast and cameras).

The blocked sight lines are answered as the page answers them with its own `ports` (`tool_picture/plan_occlusion.rs`):
a subject's posed bounds (a rig figure's posed rig, cc-measure page_rig.rs; a capsule figure's box; an object's box
where its route or the bone it rides puts it) and the props' drawn solids (a sculpt's parts as cc-shape builds them, a
round primitive's geometry; a loaded model hides by its box). The text is set in the bundled typeface on the page
font's advances (a browser's fonts are not the kernel's). The notMeasured rows and the human instruction no longer say that the plan draws parts, effects or
figures: shot pictures, sheets and videos do. A kernel without installed pictures (WASM, the kernel's tests) still
refuses the plan with UNSUPPORTED. See PORT-BIND.md, "Lane plan (round 024h)".

## 19 The frames a thing is shown on (lane lang, 024h)

The page keeps when a record is shown in one place only: a person's installed take, as a `vis` track of the record
(2.2: `spec.raw.objects.<id>.vis`, F bytes, 1 shown, 0 hidden), written by the motion install for a clip prop the
writer hides on some frames (`src/lowvis/studio/install.js`, the prop's `shown`; `src/lowvis/engine-simple/prop-keys.js`
shownAt) and read by `src/object-travel.js` trackShown, the effect simulation (an emitter emits nothing while hidden) and
every picture. A human project gains one general word for it (`cc_lang::run::span_word`; in a box project it is no word):

```
t | shown(from, to)        t | shown(from=, to=)
```

- Any thing (a box, group, part, sculpt, effect or light): shown on the frames `from` to `to` (both included, whole
  frames 0..28799, `from <= to`), hidden on the others; more `shown()` add spans. Refused at its line otherwise, on a
  person, and on a member of a group or list. The spans ride in the thing's declared value (`look.shown`), never in its
  record.
- The record (`cc_lang::span_record`): the track of the thing in the take that holds it (the take whose track of it
  the Studio reads, the last in scene order with one, as `objectTracksOf` lets a later take's track of an id replace an
  earlier one's; else the first person's in scene order with a raw take): `{ pos, quat, vis }` beside a moving track,
  `{ vis }` alone otherwise, none when every frame of the take is shown; a `{ vis }` track of it in any other take is
  removed, a moving one is kept. The take's saved `scene` is made again from the scene's objects (`motionScene`, as
  `motion.v4.install` saves it). The take keeps its `placement` and `takeId` (the page's install would write the row's
  place now and a random id).
- Written at every eval while the script declares spans and the take does not hold them, so the take a later motion
  installs (which replaces the person's take whole) gets them at the next eval; a declaration that drops its spans
  removes the track. With no person's take, nothing is stored and the eval says so.
- The eval tells, for each name written: the shown frames, whose take holds them and its length, and what holds after
  the take's last frame (the Studio holds that frame). `inspect` writes ` | shown(a, b)` after a written line (effect,
  light, sculpt); a plain thing's line is its source, which carries it.
- Measured (024h/fix-lang-diff.md): generated scripts against the page's own functions step by step, the cast rows byte
  for byte; the Studio's trackShown of the reference over every frame; the kernel's shot pictures (cc-gpu) inside and
  outside a span.
- Supersedes, in section 18's "Not said" list, its first item (an object shown or hidden over a span of frames): the
  word writes the page's own record for it, the take's track, and adds no field the page lacks.
