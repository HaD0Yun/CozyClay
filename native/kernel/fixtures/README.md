# Kernel fixtures

Shared ground truth for the kernel's lanes (CONTRACT.md, section 16). Read-only for the lanes: a lane that needs
another case adds it in its own crate's tests.

## How they were made

The fixtures were recorded from the JS original before it was deleted, by `native/kernel/fixtures/generate.mjs`
(deleted with it; both can still be read at commit 6926e9952f099847046a7478b5f5ad2ea05e84b1). They stay as committed:
the Rust tests read them.

`generate.mjs` ran the base's own JavaScript in Node, with no browser. For every `scripts/<name>.script`:

1. `bin/agent/box-script.mjs` `runScript` declares the scene: `<name>.decls.json`.
2. The declarations become records through the functions the Studio's actions call, in the order
   `bin/agent/box-script-tools.mjs` applies them:
   - a thing: `createSculptObject` and `updateSceneObject` (`src/scene-objects.js`), as `object.sculpt` does;
   - a person: `createCharacterEntry` (`src/scenes.js`) through `withFormLook` (`src/domains/cast-form-look.js`), as
     `character.add` and the cast write do; each pin as `addCharacterWaypoint` writes it (`src/domains/cast.js`), with
     its height from `pinRest` (`src/box-person-path.js`) and the check of `judgeNextWaypoint`
     (`src/motion/waypoints.js`);
   - a shot: `addShotAtFrame`, `resizeShot` (`src/cuts.js`) and `frameDraft` (`src/studio-agent-commands.js`), as
     `shot.create`, `shot.setRange` and `frame_shot` do; then `createShotAuthoringDocument`
     (`src/shot-authoring.js`).
   The scene, stage and project envelopes are `createScene`, `createSceneStage` (`src/scenes.js`) and
   `createProjectDocument` (`src/project.js`), and the result is checked with `readProjectDocument`:
   `<name>.cclayproject` (two-space JSON, as the Studio saves).
3. The base measures the document: `<name>.facts.json`.
   - `people`: `boxPersonFacts` (`src/box-person-path.js`) against the set view of `src/box-person-probe.js`
     (`setView`), over a scene graph built as the page builds it: one group per object record placed by its
     numbers (`src/props.jsx`), holding `buildSculptGroup(recipe)` (`src/sculpt-geometry.js`). These are the page's
     facts: the boxes have the Studio's rounded edges (CONTRACT.md, section 4.2).
   - `boxChecks`: the "Box check" clause of `sculptBuildReport` (`src/sculpt-report.js`) per thing.
   - `placements`: `placementAt` (`src/root-path.js`) of every box person at fixed frames.
   - `shots`: per shot, three cameras sampled with `sampleAt` (`src/sample-at.js`) anchored on `shotSubjectTrack`
     (`src/camera-direction.js`), and `sampledFramingChecks` (`src/studio-agent-commands.js`) over the frames
     `sampleContactSheetFrames` gives, with box-person bounds from `proxyFigureBounds` (`src/character-kind.js`).

Three things are stated by the generator and not by a Studio page, because no page runs here:

- the clock is fixed at 0, so ids read `character-0-7`, `shot-0-50` and a second run writes the same bytes; a page
  writes its own time there;
- the lens of the page's live shot camera, which a framed shot without `lens=` uses, is taken as the Studio's default
  45 degrees vertical (`src/stage-startup-defaults.js`);
- the per-frame camera state that `verify_result` reads in a page (`src/App.jsx` `sampleStudioStateAt`) is assembled
  by hand from the same functions; the character a shot without subjects anchors on is the first cast row.

`figureBody: 0.943` in each stage and the scale of the rig character in `06-human-carried` are what
`createSceneStage` writes for the figure look Node starts with; the kernel carries both.

## The cases

| name | what it holds |
| --- | --- |
| `01-sit-walk` | a walk by two pins into a seat, a person seated from frame 0, one framed shot; a cup that `on()` lifts to the table's height at the origin (what `on()` does on the base) |
| `02-lie` | a person lying from frame 0, one that walks, sits on the floor and lies; a placed camera and a framed one |
| `03-multi-shot` | four shots: framed, placed with two camera keys and a lens change, two subjects from the right, close |
| `04-stacked-nested` | `on()` stacks, a box hidden inside another (box check), rows from list comprehensions (floating parts in the box check), a def, a turned group, pins with heights on steps |
| `05-overlap-gap` | a walk through a wall, a seated slide off a bench's end, a seat faced the other way, people hidden by a wall, a person behind the camera |
| `06-human-carried` | a box scene beside a rig character with a pose, IK edits and a root path, plus fields no reader of today knows at three depths |
| `07-empty` | nothing declared: a new box project |
