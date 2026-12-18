# Kernel fixtures: human projects

Shared ground truth for the lanes of CONTRACT-HUMAN.md. Read-only for the lanes: a lane that needs another case adds
it in its own crate's tests.

## How they are made

```
node native/kernel/fixtures-human/generate.mjs     # from the repository root, node_modules installed
```

`generate.mjs` runs the base's own JavaScript in Node: no browser, no model. Per case:

1. The set and the cast are made as the Studio's actions make them: `createSculptObject` and `updateSceneObject`
   (`src/scene-objects.js`) as `object.sculpt` does, `createCharacterEntry` (`src/scenes.js`) with the form's look as
   `character.add` does (`src/commands/cast.js:87-99`). This is `<name>.before.cclayproject`.
2. The motion's scene is read from those records with `studioScene` (`src/lowvis/studio/scene.js`), as
   `bin/agent/motion-run.mjs:147` reads it from the page's describe answer. A cast row `char-h1` is told to a
   writer as `char_h1`.
3. A scene and a spec written by hand in the engine's spec language (`src/lowvis/engine-simple/engine.js`, its
   header) are compiled by the real engine, `buildClip`, at the body of the cube look (`inWorld`,
   `src/lowvis/pi/compile-tool.mjs:68`), and the clip goes through the text form a writer run keeps
   (`serializeClip`, 5 decimals). `<name>.motion.json` holds the scene, the spec, the engine's world and the
   Studio scene of step 2.
4. `installClip` (`src/lowvis/studio/install.js`) installs the clip. Its editor actions run on plain records in
   `generate.mjs` `editor()`, each branch through the function the Studio's command calls: `object.sculpt`,
   `object.update`, `character.add`, `character.update`, `character.clearWaypoints`, and `motion.v4.install`
   (`decodeRawTrack`, `placedTake`, then what a save writes of the take: `takeSource`, `normalizeTakeSource`). The
   timeline grows to the take (`src/domains/cast.js:688-694`). An action that is not written there throws. The
   envelopes are `createSceneStage`, `createScene`, `createProjectDocument`, checked with `readProjectDocument`:
   `<name>.cclayproject`.
5. `<name>.facts.json`: what today's JavaScript computes.

| field | made by |
| --- | --- |
| `bodies[].frames[]` `joints`, `quats` | the 17 joints read from the DOCUMENT (`documentJoints` in `generate.mjs`: the raw track, the rig's rest, the take's placement, the row's place), at every 12th frame and the last. `documentAgainstClipM` is their largest distance from the clip's own joints (at most 0.00002 m here: Float32 and 5 decimals) |
| `bodies[].frames[].parts` | the look's drawn parts (`bodyParts`, `src/lowvis/engine-simple/body-parts.js`) on the clip's joints: centre, turn, half sizes |
| `bodies[].frames[]` `lowestJointY`, `lowestFootY` | `src/lowvis/pi/measure.mjs:65`, `:75-76` |
| `agent` | `factsOf` (`bin/agent/motion-facts.mjs`): what the Studio agent is told of a compile |
| `travel` | `travel` (`src/lowvis/pi/measure.mjs:280`), with the engine's own facts (steps, cadence) |
| `rows` | `measure` (`src/lowvis/pi/measure.mjs:48`): every check row before the writer's tool filters them |
| `inside` | `insideRows` (`src/lowvis/pi/inside.mjs:177`): a body's drawn parts inside a prop past the limit |
| `contacts.fromClipAlone` | `contactsOf(clip, null, look)` (`src/lowvis/studio/contacts.js:97`): only what the clip's geometry shows, which is what a document holds |
| `contacts.withEngineFacts` | the same with the engine's per-frame facts (holds, targets), which no document holds |
| `installed` | what `installClip` answered and the editor actions it ran, in order |

Stated by the generator and not by a Studio page, because no page runs here: the clock is fixed at 0 (object ids
`sculpt`, `sculpt-2`; take ids `take-0-<n>`; a page writes a random id there); the look is `cube`
(`COZYCLAY_FIGURE`), whose body 0.943 is the stage's `figureBody`; the imported row of `h05` is written as text
(the importer needs a mesh file), with stand-in values in `adaptedRig` and `rigImport`.

`generate.mjs` also writes `../crates/cc-body/data/body-data.json`: the rig's bones, the 17 joints, the tips, the toe
and sole points and the drawn parts of the cube and block looks, read from the base's files.

## The cases

| name | holds |
| --- | --- |
| `h01-stand` | one figure standing, a hand raised and lowered; 96 frames |
| `h02-walk` | a walk and a turn on the spot, through a post that stands on the walked line (a body inside a set object); 168 frames |
| `h03-sit` | a walk to a bench built before the motion, a sit on it and a stand; a wall the motion's scene does not name; 216 frames |
| `h04-two` | two figures: one the Studio has, one the install adds (`lowvis-b`, scale 0.9, tinted); a block the install adds and a take's track moves; 192 frames |
| `h05-imported` | a figure that kneels and stands, beside an imported character's row the kernel carries; 120 frames |
