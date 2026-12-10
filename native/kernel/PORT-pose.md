# Porting pose and IK editing to Rust: cc-pose (group pose)

The Studio's pose and IK editing moves into `crates/cc-pose`: the IK solver and its keys (`src/motion/ik*.js`, range
pins, fingers, the contact and collision fixes a drag runs), the motion domain's edits a project saves
(`src/domains/motion.js` and its parts, the motion commands), the logic of the pose handles (`posestudio.jsx`,
`pose-gizmo.js`, finger handles, key ghosts), the key bar's hand-overs, and the parts of the old solver `src/motion3`
that these reach. A pose or IK edit becomes a kernel transaction; the document a project saves is the one the JS
saves. The React panels (the pose library panel, the key bar, the range pin panel, the timeline) stay as they are.

This is a PARITY PORT (PORT-FULL.md): the JS of this tree (`7ce50923`) is the specification and the measure is a
comparison with it over a corpus, reported as counts. The owner allows changes and deletions in this round (the
policy of `024e`): where exact sameness is blocked by something incidental (last float bits, the browser's frame
timing, a value the JS draws at random, an API that cannot exist outside three.js) a lane may change the behaviour to
the Rust one, provided it is no worse by a general measure it states, every text a model reads stays true, and the
change is listed under "Changed" in its handoff. Where the JS has code made for one object, one motion or one scene,
the port keeps it and names it with its rule number (rules 1, 2).

## What pose editing reaches (measured, not read)

The JS was run, not read: this tree's Studio in an owned headless Chrome, served by its own dev server with a trace
wrapper on every exported function of every `src` module (`tools/oracle/pose/vite.trace.config.mjs`,
`trace-hook.js`). Each wrapper counts its calls by their traced caller (a dynamic call graph) and, for the group's
modules, records a few calls with their inputs and outputs. V8's precise coverage (call counts per function, inner
functions too) runs beside it. The runs load 64 saved projects, play them, and take every pose and IK edit the
editor has (the corpus below). `reach.mjs` then sorts every module of the static graph and every module of
`src/motion3`:

- reached from pose: an exported function called by a pose group function, or by a `src/motion3` function reached
  that way (the closure over the caller edges; it does not go on through another owner's functions, so a generic
  dispatcher such as the command bus's `actingAs` does not hand pose editing every command it runs);
- reached otherwise: called during the runs only from outside the group (other Studio features);
- loaded only: the module ran its top level, no function of it was called;
- not loaded: the module never ran.

| modules / lines | all | reached from pose | reached otherwise | loaded only | not loaded |
|---|---|---|---|---|---|
| the group's own (static graph) | 41 / 7,962 | 33 / 7,434 | 3 / 205 | 5 / 323 | 0 / 0 |
| `src/motion3` | 210 / 23,095 | 10 / 889 | 27 / 2,466 | 162 / 18,815 | 11 / 925 |

`src/motion3` reached from pose, by module and function (the rest of each module is not reached):

| module | lines | functions reached from pose |
|---|---|---|
| `motion3/bricks/authored-keys.js` | 38 | authoredChannels authoredFrames authoredSpec |
| `motion3/bricks/forward.js` | 86 | frameChannels roundChannels |
| `motion3/bricks/reverse.js` | 55 | somaPose |
| `motion3/bricks/soma.js` | 45 | toCozyPoint toSomaPoint toSomaRot somaFK |
| `motion3/compiler/math.js` | 72 | add sub scale dot cross len norm clamp mul apply ry axisRot matFromQuat |
| `motion3/compiler/skeleton.js` | 128 | createSkeleton |
| `motion3/qa/checks.js` | 193 | allowance |
| `motion3/rigs/index.js` | 55 | skeletonFor |
| `motion3/take-baked.js` | 62 | normalizeBaked applyBaked |
| `motion3/take-edit.js` | 155 | takeEditDuration takeEditLayout timelineToSource isIdentityEdit normalizeTakeEdit renderTakeEdit |

The group's own modules the runs did not call (the oracle presses no button that reaches them): `motion/far-box.js` (farFromBox), `motion/fingertip-pick.js` (pickFingertip, claimFingertip), `motion/ik-key-json.js` (ikKeyJson, ikTrackKeyFromJson), `motion/physics-surface.js` (createSurfaceSampler), `poser/ui/rig-bridge.js` (poserSupports, createRigBridge, sameSignature). React components count by V8 coverage (`finger-handles.jsx`, `fix-original-ghost.jsx`, `pose-overlays.jsx` ran).

Static graph (`callgraph.mjs`, the imports from the group's entry modules, following the group's own modules and
`src/motion3`): the group's modules 7,962 lines, `src/motion3` 19,199 of its 23,095 lines, other owners' modules they import 4,311 + 626 (panels and viewport), `motion-v4` 93, Auto Pose 670 (measured at `7ce50923`).

So of the old solver only what a timing edit, merged fixes, the skeleton table and its math, a drag's limb allowance
and the key bar's hand-over need is reached (a take's playback goes through `character-playback.js`, which cc-view
has ported); the rest of `src/motion3` is kept alive by other importers
(the old motion tool `commands/motion3*.js`, `motion-v4/`, `studio-motion-visual.js`, ...), not by pose editing
(deletion list below).

## The oracle

Files: `native/kernel/tools/oracle/pose/` (Node 24, no dependency; Chrome). Ports on the Mac: vite 5680, CDP 5681 to
5687, the dev server's live-hub port 5689 (nothing serves it).

| command | what |
|---|---|
| `node extract.mjs --from <runs> --out <corpus> [--count 64]` | the projects: every saved `project.json` (paths with `requests`, `req-` or a rows folder skipped unread), prose masked as the picture corpus masks it (plus `subject` and the take's writer notes `spec.lowvis`), identical documents once, a spread of `--count` chosen over what pose editing reads (rig model, take or none, saved pose, IK edits, pins, timing edits, fixes, cast size, take length, attachments, form) |
| `POSE_TRACE=1 COZYCLAY_LIVE_PORT=5689 node node_modules/vite/bin/vite.js --config native/kernel/tools/oracle/pose/vite.trace.config.mjs --port 5680 --strictPort --host 127.0.0.1` (repo root) | the page with the trace wrappers |
| `caffeinate -dims node oracle.mjs <corpus>/projects <run> [--cdp 5681] [--shard i/n] [--phase edit\|keys\|fixoff] [--resume] [--no-dumps]` | records a run: per project a session (below), its V8 coverage and the trace dumps (gzip); a failed session gets a fresh Chrome |
| `caffeinate -dims node oracle.mjs <corpus>/projects <run b> --replay <run a> [--phase ...]` | the same sessions again: the same scrubs, the same concrete CDP events and the same actions with the same arguments |
| `node compare.mjs sessions <run a> <run b> [--report f]` | session by session, step by step, by the rule below |
| `node select.mjs <run> <traces> [--keep 16] [--merge]` | the module traces: per sampled function up to 16 calls spread over the projects and phases, the first distinct inputs of each |
| `node compare.mjs traces <traces a> <traces b>` | samples matched by their inputs: the same inputs must give the same outputs |
| `node compare-raw.mjs <traces a> <run b> [--no-subs]` | the same against a run's dumps without selecting them (no files written) |
| `node reach.mjs <repo> <run> <out.json> --text <out.txt>`, `node deletions.mjs <repo> <reach.json> <out.json> --text <out.txt>` | what was reached; the motion3 deletion list with what keeps each module alive |
| `node callgraph.mjs <repo>`, `node lanes.mjs <repo> <port-list.json>`, `node stubs.mjs <repo> <traces> <port-list.json> crates/cc-pose [--force]` | the static graph; the lane table (the one source of the table below); the stub files |

A session (`sessions/<id>.json`) is: `setup` (frame count, cast, rigs, the active character) and `steps`, each
`{ step, kind, args?, events?, receipt?, state }`. Kinds: `load`; `scrub` (to the ends and the quarters of the take);
`play` (one second of playback, then put on the frame it ended on); `enter` and `leave` (keys 2 and 1); `drag` (a
press on an exposed IK control to focus it, a drag of one of its picks, the ring, an axis tip or the control itself,
by a seeded length and angle, and a press to let the focus go: at frame 0, the last frame and the middle, two each);
`action` (through the Studio's own action path, `window.__cozyclay.runStudioAction`: `ik.applyPose` with the row's
saved pose or the library default at the first and last frame; `motion.rangePin.apply` with a limb pin at the start
of the take, a body pin at its end, an object pin in the middle, and a pin past the end; `motion.rangePin.remove`;
`ik.moveKey` onto an occupied and onto its own frame; `ik.removeKey`; `motion.cut`, `motion.setSegmentSpeed`,
`motion.trim`); `undo`, `redo` (Cmd+Z, Cmd+Shift+Z). The Fix mode off session (`<id>.fixoff.json`, `--phase fixoff`):
Fix mode off (the Studio starts with it on, so a drag over a take makes a fix island), a drag that previews a
whole-take range and Apply range, a second drag dropped by undo, Fix mode on again. The key bar session (`<id>.keys.json`, `--phase keys`): K at
the first, middle and last frame, a drag and K between them, Breakdown, Ghosts on and off, Shift+K, Fill (MotionBricks
is a model and is not run: this dev server has no model route, so the action refuses after the hand-over,
`motion/pose-fill.js` poseKeysSpec, has run), undo, redo. A `state` is: the cast rows as the project file saves them
(`pose`, `ikEdits`, the take's timing `edit` and merged fixes `baked`), the editor (camera, Pose mode, focus, frame,
handle positions, range pins and residuals, undo history), and every bone's world matrix of every cast rig.

Gestures are drawn from a seeded generator (the project id), resolved against the page as it stands, and written as
the concrete events sent, so a replay and the port send the same ones. Every press waits until the view's camera has
held still for five frames; every action waits for the frames that show it.

"The same": numbers within `|a - b| <= 1e-5 * max(1, |a|, |b|)`, NaN only with NaN, infinities exactly; strings,
booleans and null exactly; objects the same set of keys (key order free), arrays the same length item by item
(PORT-FULL.md pass lines 1, 2, 6). Ids the JS draws at random (`fix-` and six base-36 characters,
`domains/motion/fix-islands.js` newId; a take's `crypto.randomUUID` resource id) are compared by the order they
first appear in.

### The JS against itself (measured 2026-12-09, macOS arm64, Chrome 158)

Run A recorded, run B replayed it (`--replay`), the same page, the same machine.

| what | pairs | same | differ, with cause |
|---|---|---|---|
| sessions, step by step (64 edit, 64 key bar, 64 Fix mode off) | 192 | 190 | 2: a hips drag whose captured start pose differs between the runs (start quaternion by 3e-11, start position by up to 3 mm; `049e9eea29d933f2` and `b3122cdbb7343569`, step 11). Not traced further; the port is held to it as the floor |
| module traces: run B's samples whose inputs equal a selected sample of run A, results and arguments after (`compare-raw.mjs --no-subs`; B's load, play, edit and key bar dumps) | 30,810 matched (of 85,343 B samples, 216 functions) | 30,804 | 6: `motion3/qa/com.js` balanceAt and `motion3/qa/ground.js` groundSole, physics overlay functions that read the live rig beyond their arguments (not ported here) |
| the same with the recorded sub-calls | 30,810 | 30,609 | 201 in 13 functions: how many traced calls a sample makes changes with a cache warm on one run and cold on the other (`motion/ik.js` measureContactRadii, `motion/fix-collisions.js` buildCollisionCapsules, `motion3/rigs/index.js` skeletonFor, ...) |

So a recorded result is a function of its recorded inputs; a session is a function of its events but for a hips drag's
start pose in 2 of 192 sessions.

## The corpus

`<corpus>` (outside the repository; the lane briefs name the folder): `projects/` (64 masked projects), `projects.json` and
`census.json` (features over all 1,285 distinct documents and over the chosen), `js-a/` (the recorded run: 192
sessions, their V8 coverage, the first line of every trace dump in `heads/`), `js-b/` (its replay), `traces/` (the
module traces of run A, 220 functions, 2,466 samples: what the lanes check against), `reach.json` and `reach.txt`,
`deletions.json` and `deletions.txt`, `static-graph.json`. The raw dumps are not kept (about 3 GB a run); a lane that
needs a function traced again reruns the oracle and `select.mjs`.

What the saved projects hold (census of 1,381 `project.json`, 1,380 readable, 2,120 cast rows): 301 rows with a saved
pose, 1,985 with a take (every one a `cozyclay.take.v3` with a raw track), 0 with IK edits, 0 with range pins, 0 takes
with a timing edit and 0 with merged fixes. So every IK key, pin, residual, timing edit and fix in the corpus comes from
the generated edits; the loading of saved ones is checked through the sessions' undo, redo and the document each step
saves.

## The crate

`crates/cc-pose` (workspace member; depends on `cc-doc` and `cc-view`).

| path | what | written by |
|---|---|---|
| `src/types.rs` | the shared types (below) | map, read only for lanes |
| `src/trace.rs` | the trace format's decoder (`TVal`, `decode`), the rule (`same`), the check (`check_module`), the answers of other lanes' stubs (`answer`), adapter conversions, `rig_of` (a traced three.js rig as a `Rig`) | map, read only |
| `src/m/mod.rs`, `tests/traces.rs`, `tests/harness.rs` | the module list, one trace test per module, the harness on itself | map (generated by `stubs.mjs`), read only |
| `src/m/<module>.rs` | one JS module: a typed stub (`todo!`) per exported function, its adapter (`ADAPTERS`) | the module's lane |

Check a module: `CC_POSE_TRACES=<corpus>/traces cargo test --release -j 2 -p cc-pose --test traces -- --exact <rust module name>`
prints `<module>: F traced functions, P of N samples pass (S not ported)` and passes when all N pass. The harness on
itself: `cargo test --release -j 2 -p cc-pose --test harness -- --nocapture` (measured: 220 functions, 2,466 samples decode
and equal themselves; 1,206 of 1,206 results moved past the tolerance are caught).

Rules for a lane:
- Write only the files of its scope. Retype a stub and its adapter freely; keep the signature of a function another
  lane calls (list below). A field missing from `types.rs` goes into the lane's own module and is named in its
  handoff.
- A JS function that changes its arguments in place (a three.js rig, an IK state) is checked on the arguments as the
  call left them (`after`): its Rust takes `&mut` and the adapter writes the changed value back into `call.args`.
- A callee of another lane that is still a stub answers, inside a trace check, with the result the JS call recorded
  (`trace::answer("motion/ik.js#solveIk")`, in order). Only the result: a sample that needs a callee's change to its
  arguments passes once that callee is ported. Such samples are the only cross-lane wait. How many calls a sample
  made depends on the page's caches (a cache warm on one run and cold on another, measured below): a port that keeps
  the same first-call caches makes the same calls; `answer` hands out what was recorded, in order, and nothing more.
- three.js math through `cc_view::scene::three_object` (three.js r187's order of operations); add there only through
  the join. Transcendentals through `cc_doc::math` (the workspace's `libm`).
- No new dependency. Cargo with `-j 2`, one target directory per worktree.
- A function the runs did not reach is ported from reading when the Studio can still call it (a panel button, a menu,
  a key the oracle did not press) and listed in the handoff with how it is checked (a unit test from the JS read);
  when nothing in the tree calls it, it is not ported and goes to the deletion list.

## The pass line

1. Each lane: every module of its scope passes its traces (the command above), and the sessions of its edits pass
   through the port once pose-bind has bound them.
2. The whole (pose-bind): the port replays every recorded session (`js-a/sessions`, the same concrete events and
   actions) on the kernel and writes the same session files; `compare.mjs sessions js-a <port run>` gives `missing 0`
   and every session the same, except steps whose first difference is traced (module traces of the function where it
   starts) to a last-bit difference of a transcendental function, each shown with its cause and counted next to the
   floor (the JS against itself above). The document each step saves is the JS's (rule 1 and 2 of the pass line).
3. How it looks (the handles, the ghosts, the pinned limbs) is judged by the owner (rule 0): pose-bind puts frames of the
   port beside the JS page's in the round's sheets folder (`sheets/pose/`, named in the lane brief).

## Shared types (`src/types.rs`)

`V3`, `Q`, `M4`, `IDENTITY` and `Take` are cc-view's (three.js math; a saved raw take decoded and placed). `Rig` is
the rig as the Studio holds it (rig-model.js buildRigModel: the root group in centimetres, the bones of the rig JSON,
the two skinned meshes `Figure_Surface` and `Figure_Joints` cut from the look; nodes in traverse order, world
matrices, `pose_bind` = userData.poseBind of poses.js primeBindPose). cc-view's `RigModel` holds the bones only and
draws no skin; the IK measures (contact radii and heights, the collision capsules, the physics surface) read the
skin, so `Rig` carries it (`MeshData`). `TrackKey` (a key of one track: chain or joint quaternions, a target or hips
position, the raw rotations under a delta key, chain positions, keepTranslations, correctionRange, blend, pin, fix),
`IkKeys` (frame to track to key, insertion order), `RangePin` and `PinTarget`, `Chain` and `FkJoint` and `IkRig`
(resolveIkRig's answer), `IkState`, `MotionLayer` (a character's motion layer as the domain keeps it and a project
saves it).

## Lanes

| node | title | scope (write only these) | JS modules (lines) | depends on |
|---|---|---|---|---|
| pose-ik | IK solver core: chains, solves, keys and their evaluation, fix weights | `crates/cc-pose/src/m/{motion_ik,motion_find_bone,motion_fix_weight,motion_fix_keys}.rs` | motion/ik.js 1,277, motion/find-bone.js 13, motion/fix-weight.js 92, motion/fix-keys.js 89 = 1,471 | none |
| pose-rig | Rig side: the rig's skin, bind pose and pose library, fingers, the skeleton table and its math, key JSON | `crates/cc-pose/src/m/{rig_model,poses,motion_fingers,motion_ik_key_json,motion_placement_keys,motion3_rigs_index,motion3_compiler_skeleton,motion3_compiler_math}.rs` | rig-model.js 160, poses.js 315, motion/fingers.js 169, motion/ik-key-json.js 45, motion/placement-keys.js 26, motion3/rigs/index.js 55, motion3/compiler/skeleton.js 128, motion3/compiler/math.js 72 = 970 | none |
| pose-collide | Body collision: capsules, blockers, contact projection | `crates/cc-pose/src/m/{motion_fix_collisions,motion_far_box,motion_collision_blockers,motion_contact_project}.rs` | motion/fix-collisions.js 849, motion/far-box.js 17, motion/collision-blockers.js 290, motion/contact-project.js 143 = 1,299 | none |
| pose-drag | Drags and range pins: drag clamp and bake, pin bake, physics review keys | `crates/cc-pose/src/m/{motion_ik_drag,motion3_qa_checks,motion_range_pin,range_pin_object_transform,motion_physics_review}.rs` | motion/ik-drag.js 278, motion3/qa/checks.js 193, motion/range-pin.js 299, range-pin-object-transform.js 19, motion/physics-review.js 118 = 907 | none |
| pose-take | Takes and keyed poses: timing edits, merged fixes, saved take source, intent codec, fix islands, key bar hand-over | `crates/cc-pose/src/m/{motion3_take_edit,motion3_take_baked,commands_motion_timing,domains_motion_take_source,domains_motion_motion_intent_codec,domains_motion_motion_range_pin_rules,domains_motion_fix_islands,motion_pose_fill,motion3_bricks_authored_keys,motion3_bricks_forward,motion3_bricks_reverse,motion3_bricks_soma,motion_pose_breakdown,motion_pose_key_door}.rs` | motion3/take-edit.js 155, motion3/take-baked.js 62, commands/motion-timing.js 59, domains/motion/take-source.js 62, domains/motion/motion-intent-codec.js 64, domains/motion/motion-range-pin-rules.js 28, domains/motion/fix-islands.js 166, motion/pose-fill.js 49, motion3/bricks/authored-keys.js 38, motion3/bricks/forward.js 86, motion3/bricks/reverse.js 55, motion3/bricks/soma.js 45, motion/pose-breakdown.js 54, motion/pose-key-door.js 32 = 955 | none |
| pose-domain | The motion domain: a character's motion layer, its edits as transactions, the IK editing controller, the motion commands | `crates/cc-pose/src/m/{domains_motion,domains_motion_pose_keys,commands_motion}.rs` | domains/motion.js 969, domains/motion/pose-keys.js 47, commands/motion.js 96 = 1,112 | none |
| pose-handles | Pose and IK handles: FK swing handles, IK handles and their compound manipulator, range pin marker | `crates/cc-pose/src/m/{posestudio}.rs` | posestudio.jsx 1,364 = 1,364 | none |
| pose-ghosts | Handle helpers (gizmo rings, picks, exposure), ghosts, finger handles, pose entry and fade, Auto Pose hand-over | `crates/cc-pose/src/m/{pose_gizmo,motion_ik_pick,motion_ik_exposure,motion_fingertip_pick,pose_key_ghosts,fix_original_ghost,finger_handles,pose_overlays,pose_entry,pose_fade,ik_camera,poser_ui_rig_bridge}.rs` | pose-gizmo.js 96, motion/ik-pick.js 24, motion/ik-exposure.js 48, motion/fingertip-pick.js 21, pose-key-ghosts.jsx 86, fix-original-ghost.jsx 60, finger-handles.jsx 128, pose-overlays.jsx 17, pose-entry.js 67, pose-fade.js 88, ik-camera.js 3, poser/ui/rig-bridge.js 124 = 762 | none |
| pose-bind | Bind cc-pose into the kernel (pose and IK edits as transactions, the saved document as the JS saves it) and into the viewport's handles; delete the JS it replaces | `crates/cc-pose/src/{lib.rs,bind.rs,bind/**}`, `crates/cc-pose/tests/sessions.rs`, `crates/cc-kernel/src/pose.rs` (+ its `mod` line and the `pose` method's dispatch line in `crates/cc-kernel/src/lib.rs`), `crates/cc-viewport/src/pose.rs` (+ its `mod` line), the `cc-pose` dependency lines of `crates/cc-kernel/Cargo.toml` and `crates/cc-viewport/Cargo.toml`, `src/kernel/pose-kernel.js` (new), the lines of `src/App.jsx`, `src/domains/*.js`, `src/shell/PoseKeyBar.jsx` and `src/range-pin-panel.jsx` that import, mount or call the deleted modules, the deletions below, `native/kernel/tools/oracle/pose/replay-port.mjs`, a new section at the end of `PORT-pose.md` and `CONTRACT.md` | the bindings (below) | pose-ik, pose-rig, pose-collide, pose-drag, pose-take, pose-domain, pose-handles, pose-ghosts |

The measure of each lane (traces at `<corpus>/traces`, sessions at `<corpus>/js-a/sessions`; the counts are the
traced functions and samples of its scope; every stub answers "not ported" today, 0 of 2,466 samples pass):

| node | traces | beside the traces |
|---|---|---|
| pose-ik | 36 functions, 537 samples | - |
| pose-rig | 34 functions, 428 samples | the skin: the two skinned meshes the port builds (position, skinIndex, skinWeight, index; counts exact, numbers by the rule) against the ones every traced rig carries (`trace::rig_of` on `motion/ik.js/resolveIkRig.json` args[0]); `motion/ik-key-json.js` (not reached: the auto-key drag end with Fix mode off) from reading, with unit tests from the JS |
| pose-collide | 6 functions, 96 samples | `motion/far-box.js` farFromBox (not reached) through its callers once they reach it, else unit tests from the JS |
| pose-drag | 16 functions, 256 samples (of `motion3/qa/checks.js` only `allowance` is reached and ported) | the range pin steps of the sessions (`motion.rangePin.apply` receipts and residuals) once pose-bind replays them |
| pose-take | 49 functions, 617 samples | the key bar sessions' `fill` steps: poseKeysSpec's spec (traced) |
| pose-domain | 3 functions, 18 samples | the sessions' steps that only edit the document (`ik.moveKey`, `ik.removeKey`, `motion.rangePin.remove`, `motion.cut`, `motion.setSegmentSpeed`, `motion.trim`, their undo and redo): the cast rows each step saves (`state.doc`), with the solver's answers taken from the recorded state where a step needs them |
| pose-handles | 1 function, 1 sample (the components are not traced) | the drag steps of the sessions: from a step's events, the view's camera and the handles and bones of the step before, the same solver calls in the same order (`state.solves`: function, kind, track, numbers by the rule) and the same focus |
| pose-ghosts | 17 functions, 204 samples | the key bar sessions' ghost counts and frames (`state.ghosts`); `poser/ui/rig-bridge.js` (Auto Pose needs its model, absent from a dev tree): unit tests from the JS run in Node on the poser's own test cases (`test/poser`) |
| pose-bind | all of the above | the whole: every recorded session replayed on the kernel, `compare.mjs sessions <corpus>/js-a <port run>`: missing 0, every session the same but the floor's two, each other difference shown with its cause; frames for the owner in the sheets folder |

Calls across lanes (keep these signatures):
- pose-ik gives: motion/find-bone.js findBone; motion/ik.js IK_TRACKS MID_TRACKS applyBodyContact bindWorldPosition clampIkTargetToFloor createIkState findBone hasBindPose ikBakeKeyframe ikControlIsExposed ikEvaluate ikKeyframes ikPlantFeet ikRemoveKeyframe ikSeedTargets ikSolvePlantedFeet ikTouch measureContactRadii resolveIkRig restWorldPosition solveEffectorSwing solveHipsTranslate solveHipsTranslateToFloor solveIk solveMidJoint solveSwingAngle; motion/fix-weight.js holdBones islandsOf partOf; motion/fix-keys.js KEY_EASE convertBandKeys isFixKey isRestKey.
- pose-rig gives: poses.js DEFAULT_POSE POSE_BONES applyHipsOffset applyPose normalizeBoneName primeBindPose restoreBindPositions; motion/fingers.js fingerTip fingersOf resolveFingers restFingers solveFingerGesture; motion3/compiler/math.js T add angle apply axisRot clamp cross dist dot len matFromQuat mul norm ry scale sub; motion3/rigs/index.js skeletonFor; motion/placement-keys.js PLACEMENT_TRACK placementRows placementTrackKey samplePlacement; motion/ik-key-json.js ikKeyJson ikTrackKeyFromJson.
- pose-collide gives: motion/fix-collisions.js buildCollisionCapsules; motion/collision-blockers.js blockerCharacterId characterBlockers; motion/contact-project.js createContactProjector.
- pose-drag gives: motion/range-pin.js applyRangePin captureRangePinTarget normalizeRangePin rangePinTargetWorld rangePinTracks removeRangePinKeys; motion/ik-drag.js bakeIkDragKey bakeIkDragRange chainsChangedBy clampDragTarget ikDragRecord ikDragTouch solveDragTarget; motion/physics-review.js copyPhysicsKeys; range-pin-object-transform.js rangePinObjectMatrixAt.
- pose-take gives: domains/motion/motion-range-pin-rules.js ensureRangePinState overlappingRangePin rangePinConflictFrames rangePinOverlapMessage sameRangePinPreview; domains/motion/fix-islands.js bakeFixIsland; domains/motion/take-source.js compileTakeSource normalizeTakeSource renderTakeEdit takeSource; motion3/take-baked.js applyBaked; domains/motion/motion-intent-codec.js cloneRangePin decodeMotionKeys decodeRangePinResiduals decodeRangePins emptyMotionLayer encodeMotionKeys encodeRangePinResiduals encodeRangePins sameMotionIntent; commands/motion-timing.js registerTiming timingDeclarations; motion/pose-key-door.js usePoseGhosts.
- pose-ghosts gives: ik-camera.js chooseIkEntryPose; motion/ik-pick.js pickIkHit; motion/ik-exposure.js blockerDistanceTo exposureProbe; pose-gizmo.js ROTATION_AXES backFaceFade bindQuaternionOf handleColor ringAngle rotationFromBindDeg rotationReadout.

In short: the drag lane, the domain and the handles call into the IK core and the rig side; the IK core calls the
rig side (bones, fingers, poses); the domain calls every lane; the ghosts and the handles read the rig side. The
whole graph: `tools/oracle/pose/callgraph.mjs` (static), `reach.json` (the caller edges the runs measured).

The waits: none for the eight porting lanes (their modules are checked on their own traces, other lanes' callees
answered from the recording); pose-bind waits for all eight.

## Not ported, and why

| what | lines | why |
|---|---|---|
| `src/motion3` but the modules in the lane table | 22,206 | nothing in pose editing, loading or playing reaches it (measured, above); other features keep it (deletion list) |
| the compile of a take saved without a raw track (`domains/motion/take-source.js` compileTakeSource's `compileSpec` branch: `motion3/pipeline.js` and what it imports) | part of the above | 0 of 1,985 saved takes; the kernel already counts such a take as not read (CONTRACT-HUMAN.md 2.2) |
| Fill's compile, QA and install (`commands/motion3-fill.js` and the `motion.compile` path it ends in) | part of the above | Fill hands the keyed poses to MotionBricks, a model; this round runs no model. Its hand-over (`motion/pose-fill.js` poseKeysSpec and what it runs: `motion3/bricks/authored-keys.js`, `forward.js`, `reverse.js`, `soma.js`) is ported (pose-take); `motion.fill`'s own steps before its model request (`motion3/poses.js` expandPoses, `bricks/fill-src.js` isFillKey) go with this decision. **Owner decision**: whether Fill's answer is compiled by the kernel's motion engine (cc-motion) or Fill goes (rule 3) |
| Auto Pose (`src/poser/*.js`, `poser/ui/*` but `rig-bridge.js`, `native/pose-rs` as Auto Pose uses it) | about 2,900 | a model that runs in the page; it stays. Its hand-over to the solver, `poser/ui/rig-bridge.js` (reading the rig's pose, writing solved bones, the tracks a release keys), is ported (pose-ghosts) |
| the React panels: `PoseStudioPanel` and `PoseTileGrid` (in `posestudio.jsx`), `shell/PoseKeyBar.jsx`, `range-pin-panel.jsx`, `motion/timeline.jsx`, `motion/take-segments.jsx`, `motion/TimelineFixIslands.jsx` | - | panels stay; what their buttons run is ported where it is this group's |
| `pose-thumbs.js` (the pose library's tile pictures) | 141 | a picture: a three.js render of the rig in a pose; it goes with the picture group's thumbnails |
| `motion-v4/track/literal.js` compileRawSource and placedTake, `character-playback.js` | 164 | cc-view has them (screen-scene, `scene/character_playback.rs`); cc-pose uses cc-view's |
| imported rigs (`character-rig.js` imported paths, `motion3/rigs/retarget.js`, `adapt*.js`, `read-skeleton.js`) | about 700 | 0 imported characters in the corpus; screen-scene left them out too |
| `motion/center-of-mass.js`, `motion/physics-support.js`, `motion/physics-surface.js`, the rest of `motion/physics-review.js` (all but copyPhysicsKeys), `motion/ground.js`, `motion/sample-motions.js`, `motion/rig-snapshot.js`, `motion/waypoints.js` | about 530 | not pose editing: the agent's motion facts, the sample motions panel, the export rig snapshot and the root path (other groups) |
| `made-pose.js` | 67 | made cards (scene records), not body poses |

## Deletion list

When pose-bind has bound cc-pose (the kernel answers every pose and IK edit, the page's Pose mode draws from cc-view
and cc-gpu), it deletes in the same change the JS cc-pose replaces and its switch, except a file that code not yet
ported still imports; then it lists who. Today, by file:

1. The group's modules nothing outside the group imports: delete with the binding: `commands/motion-timing.js`, `domains/motion/motion-range-pin-rules.js`, `domains/motion/pose-keys.js`, `finger-handles.jsx`, `ik-camera.js`, `motion/contact-project.js`, `motion/far-box.js`, `motion/find-bone.js`, `motion/fingertip-pick.js`, `motion/ik-drag.js`, `motion/ik-exposure.js`, `motion/ik-key-json.js`, `motion/ik-pick.js`, `motion/range-pin.js`, `motion3/bricks/authored-keys.js`, `motion3/take-baked.js`, `range-pin-object-transform.js`.
2. The group's modules others still import (who must change first; a panel keeps its file only for what it shows):

| module | still imported by |
|---|---|
| `commands/motion.js` | `commands/index.js` |
| `domains/motion.js` | `App.jsx` |
| `domains/motion/fix-islands.js` | `motion/TimelineFixIslands.jsx`, `shell/FixTools.jsx` |
| `domains/motion/motion-intent-codec.js` | `fix-send.js` |
| `domains/motion/take-source.js` | `commands/elements/take-read.js`, `document-mirrors.js`, `scenes.js` |
| `fix-original-ghost.jsx` | `App.jsx` |
| `motion/collision-blockers.js` | `studio-agent-motion.js` |
| `motion/fingers.js` | `panels/FingerPanel.jsx`, `shell/pose-controls.js` |
| `motion/fix-collisions.js` | `studio-agent-motion.js` |
| `motion/fix-keys.js` | `motion/TimelineFixIslands.jsx` |
| `motion/fix-weight.js` | `fix-send.js`, `motion/TimelineFixIslands.jsx`, `shell/FixTools.jsx` |
| `motion/ik.js` | `App.jsx`, `domains/cast.js`, `domains/scenes.js`, `fix-send.js`, `motion/center-of-mass.js`, `motion/physics-support.js`, `motion/physics-surface.js`, `studio-agent-motion.js` |
| `motion/physics-review.js` | `domains/cast.js`, `studio-agent-motion.js`, `studio-app-binding.js` |
| `motion/placement-keys.js` | `domains/cast-placement.js`, `root-path.js` |
| `motion/pose-breakdown.js` | `shell/PoseKeyBar.jsx` |
| `motion/pose-fill.js` | `shell/PoseKeyBar.jsx` |
| `motion/pose-key-door.js` | `motion/timeline.jsx`, `shell/PoseKeyBar.jsx` |
| `pose-entry.js` | `App.jsx` |
| `pose-fade.js` | `App.jsx`, `props.jsx`, `render-passes.js` |
| `pose-gizmo.js` | `poser/ui/PoserHandles.jsx`, `poser/ui/poser-marks.jsx` |
| `pose-key-ghosts.jsx` | `App.jsx` |
| `pose-overlays.jsx` | `App.jsx` |
| `poser/ui/rig-bridge.js` | `poser/ui/PoserHandles.jsx`, `poser/ui/poser-controller.js` |
| `poses.js` | `../mcp/tool-handlers.mjs`, `../mcp/verify-live.mjs`, `App.jsx`, `annotate-hits.js`, `commands/shared.js`, `context-chip-actions.js`, `domains/cast.js`, `fix-send.js`, `imported-rig-root.js`, `lowvis/studio/skin-pose.js`, `motion3/playback.js`, `panels/PosePanel.jsx`, `panels/SubjectsPanel.jsx`, `pose-thumbs.js`, `prompt-cast.js`, `shell/pose-controls.js`, `stage-attach-frames.js`, `stage-characters.jsx`, `stage-startup-defaults.js` |
| `posestudio.jsx` | `App.jsx`, `panels/PosePanel.jsx`, `shell/DetailsSlot.jsx` |
| `rig-model.js` | `../tools/motion3/extract-body.mjs`, `../tools/motion3/extract-rig.mjs`, `pose-thumbs.js`, `stage-characters.jsx` |

   `posestudio.jsx` holds two panels (`PoseStudioPanel`, `PoseTileGrid`): they move to a panel file of their own and the rest goes. `domains/motion.js` `useMotion` is the IK editing controller the page mounts in App.jsx; with cc-pose it becomes the page adapter's calls to the kernel (`src/kernel/pose-kernel.js`).
3. The `src/motion3` modules the group reaches (`motion3/bricks/authored-keys.js`, `motion3/bricks/forward.js`, `motion3/bricks/reverse.js`, `motion3/bricks/soma.js`, `motion3/compiler/math.js`, `motion3/compiler/skeleton.js`, `motion3/qa/checks.js`, `motion3/rigs/index.js`, `motion3/take-baked.js`, `motion3/take-edit.js`): the group's use goes; `motion3/bricks/forward.js` stays for 5 other importers, `motion3/bricks/reverse.js` stays for 2 other importers, `motion3/bricks/soma.js` stays for 7 other importers, `motion3/compiler/math.js` stays for 127 other importers, `motion3/compiler/skeleton.js` stays for 35 other importers, `motion3/qa/checks.js` stays for 24 other importers, `motion3/rigs/index.js` stays for 25 other importers, `motion3/take-edit.js` stays for 2 other importers; `motion3/bricks/authored-keys.js`, `motion3/take-baked.js` go.
4. The rest of `src/motion3` (200 modules, 22,206 lines) is not reached by pose editing, loading or playing, and every module of it is kept by an importer outside the group (59 importers: the old motion tool `commands/motion3*.js`, `motion-v4/`, `lowvis/engine-m3/engine.js`, `studio-motion-visual.js`, `physics-overlay*`, `view-ghosts*`, `camera-direction.js`, `commands/shot-held.js`, the MotionBricks service and tools `mcp/motionbricks/`, `tools/motionbricks/`, the agent's `bin/agent/v4/`, and others; `deletions.json` lists each module with what keeps it). Deleting it is the work of the lanes that replace those importers. Two of the group's own modules keep large parts of it today and stop doing so when they go: `domains/motion/take-source.js` (through `motion3/pipeline.js`, for a take saved without a raw track: 18,534 lines) and `motion/ik-drag.js` (through `motion3/qa/checks.js`'s imports: 13,726 lines).
5. Switches: pose editing has none of its own today (Pose mode shows the three.js viewport under `COZYCLAY_KERNEL_VIEW=1`); pose-bind binds Pose mode under that switch and deletes the three.js Pose mode path with the files above.

## Owner decisions this map does not take

- Fingers: the Studio has finger handles and finger gestures (`finger-handles.jsx`, `motion/fingers.js`,
  `motion/fingertip-pick.js`); the owner ruled fingers out of previs earlier (a video model draws the hands, 2026-11-17). A parity port keeps them (pose-rig, pose-ghosts); removing them is a rule 3 change the owner can ask for.
- Fill (MotionBricks): its hand-over is ported; what compiles its answer on the kernel is open (Not ported, above).
- The Fill refusal on a Studio without its model server says `MotionBricks fill needs the local dev server (npm run
  dev)`; on the kernel that sentence would not be true in its second half. pose-bind keeps the words while the page
  serves the Studio and lists them.

## Ported as it is (JS behaviours the port keeps)

- A range pin past the take (`motion.rangePin.apply`, endFrame after the last frame): normalizeRangePin throws code
  `OUT_OF_RANGE`, which the receipt check does not accept, so the action answers `INVALID_RECEIPT` with the
  validator's words (`$.code: "OUT_OF_RANGE" is not one of: ...`). Measured in every session's `pin-bad` step.
- `ik.moveKey` onto an occupied frame refuses with `Cannot move IK key <from> to occupied frame <to>.`; onto its own
  frame it answers ok and changes nothing.
- Texts are chosen by the page's locale through `ko(english, korean, chinese)`; the port keeps all three and picks the
  same way (the oracle's page runs in English).
- Caches that are filled on a rig's first call and read after (motion/ik.js contactRadiusCache, contactHeightCache,
  restDeltaCache; fingers.js hingeCache; fix-collisions.js restOverlapCache): a later change of the rig does not reach
  them. The port keeps the same first-call caches per rig.
- Undo and redo step the motion domain's own history (document-store.js); a drag is one gesture transaction
  (`run.begin`, `run.update`, `run.commit` on pointer up, `run.cancel` on Escape).

Changed (the owner's policy; each is no worse by the measure named):
- Fix ids (`fix-` and six base-36 characters, Math.random): the port draws its own ids. Measure: ids compared by first
  appearance (compare.mjs canonicalIds); a fix id's only use is to name its fix within the project.
- A take's resource id (crypto.randomUUID): the same.

## Interface needs

1. A pose session method in the kernel (`crates/cc-kernel`): `{ "method": "pose", "params": { "action": <bus action
   id>, "args": {...} } }` answering the JS's receipt, one transaction per action, and the gesture form
   (`begin`, `update`, `commit`, `cancel`) a drag uses; pose-bind writes it and its CONTRACT.md section.
2. cc-pose depends on cc-view (three.js math, the rig JSON bones, the raw take). So cc-view cannot import cc-pose: the
   page's Pose mode handles are routed by `crates/cc-viewport` (which holds cc-view's session) to cc-pose, and the
   handles cc-pose draws go into cc-gpu's draw list as `cc_gpu::frame::Overlay` items with pick ids (no change of
   `frame.rs` needed: a handle is a mesh or line overlay with a pick id).
3. The rig's skin (rig-model.js cuts the look's parts into the two skinned meshes): the look's parts come from
   `src/lowvis/looks` (cc-gpu's `look_*.rs` draw the same parts; pose-rig reads the same data and names where it took
   it from).
4. A three.js `Raycaster` against skinned meshes (ik-exposure.js blockerDistanceTo, ik-pick.js) for the control
   exposure and the picks: cc-view's `handles/raycast.rs` covers plain meshes; skinned vertex positions come from the
   rig (`MeshData`, three.js `getVertexPosition`).

## pose-bind: the binding (measured 2026-12-09, box: Linux x86_64, cargo 1.96, release)

What is bound:

- The eight lanes in one crate. pose-ik typed its port on `Rig`; the drag, range pin, collision, exposure and domain
  modules call it in its JS value form. `src/bind/tv.rs` runs the typed port through that module's own trace adapters
  (the nodes of the arguments become a `Rig`, the changed nodes and IK state are written back), so no IK code is
  written twice. The call sites in `motion_range_pin.rs`, `motion_fix_collisions.rs`, `motion_ik_exposure.rs` and the
  domain's `CrateLanes` now name `crate::bind::tv` (one path per call; the only edits outside this lane's scope, made
  because the merged crate did not compile: 42 errors).
- The timing actions on the motion registry (`src/bind/timing.rs`: `run_timing` over the domain's layer), the
  domain's DEFAULT_POSE and POSE_BONES from the rig side.
- The rig host (`src/bind/rigs.rs`): each character's rig built as rig-model.js builds it (bind pose primed), the
  take played onto it at the frame (applyTakeFrame), and the domain's rig-bound lane calls run on it with the typed
  ports: resolveIkRig with resolveFingers, restoreBindPositions, applyPose, applyHipsOffset, restFingers,
  ikBakeKeyframe, ikSeedTargets, ikEvaluate. The domain holds rigs, chains and FK joints as handles to the live rig
  (`src/bind/lanes.rs`, generated: one forwarding method per lane call).
- The kernel: `pose` (CONTRACT.md 23), `src/bind/session.rs` + `crates/cc-kernel/src/pose.rs`: one action on the
  session's document, one transaction, the gesture form.
- `tools/oracle/pose/replay-port.mjs`: the recorded sessions through `cozykernel serve`.

Measures (corpus `024e/corpus/pose`):

| measure | inputs | same | differ, cause |
|---|---|---|---|
| module traces (`--test traces`), the group's 51 modules | 2,157 samples (2,466 with the functions of other groups the corpus also traced) | 2,098 | 2 fingers.js hinge cache (pose-rig), 3 pose-key-door (pose-take), 16 applyRangePin and 6 clampDragTarget: these were "waiting" on stubs; with the IK core bound they run, and their page callbacks (applyRaw, applyLayer, the drag's open) are stand-ins in the adapters, so the module trace cannot judge them; 32 ik-drag samples not ported (pose-drag) |
| recorded actions, each from the state the step before saved (`--test sessions`) | 565 actions of 150 sessions (42 sessions of 14 projects not opened: the kernel reads shot document version 8 only, these are version 7) | 549 (384 before the review) | 16 `motion.rangePin.apply` of 6 sessions (see "pose-bind review") |
| - by action | ik.applyPose 100/100, motion.rangePin.remove 46/46, ik.moveKey 92/92, ik.removeKey 46/46, motion.cut 46/46, motion.trim 46/46, motion.rangePin.apply 173/189 (8/189 before the review) | | |
| whole sessions through the kernel (`replay-port.mjs`, `compare.mjs sessions js-a <port>`) | 192 | 0 | missing 0; 150 differ at their first step: the port writes no editor state (camera, Pose mode, handles, history) and no bones; 42 cannot be opened (above) |
| the same, cast rows and receipts only (`--skip editor --skip bones --skip solves --skip ghosts --skip status`) | 192 | 26 (23 before the review) | 42 not opened; first difference at a step the kernel does not run: 43 drags, 46 key bar K, 34 Fix mode off range applies (no IK edits written), 1 drag after which the JS's take carries a timing edit (`7e034c3494f0faf8.fixoff` step 2, one segment at speed 1.9; not traced further) |

Not bound (what stands between this and the pass line): the Pose mode viewport (cc-viewport `pose.rs`: pointer
routing to cc-pose's handles, the handles and ghosts as `Overlay` items) and so no port frames for the owner's
sheets; the drag's solves and clamps through the rig host; the key bar's K, Breakdown, ghosts and Fill hand-over through the kernel; the editor state and
bones a session records; the page adapter `src/kernel/pose-kernel.js` (the page's WASM kernel is built for wasm32,
which neither the box nor this round's Mac could build).

Deleted: nothing. The deletion list above holds while the page's Pose mode, its panels and the agent's motion tools
run on the JS; App.jsx still mounts `useMotion`, `pose-key-ghosts.jsx`, `pose-overlays.jsx`,
`fix-original-ghost.jsx`, and the 17 modules of list item 1 are reached through them.

Owner decisions left as they are: fingers (ported, bound in resolveIkRig and restFingers), Fill / MotionBricks (its
refusal words kept while the page serves the Studio).

## pose-bind review (2026-12-09, box: Linux x86_64, cargo 1.96, release)

Ported in the review, on the rig host (`src/bind/rigs.rs`, `src/bind/session.rs`):

- The rig's stage placement: App.jsx characterViews and RiggedCharacter (the placement at the playhead, the yaw, the
  model's centimetre scale times figure.js bodyScale) as the rig root's parent, so world-space reads are the page's.
- App.jsx poseMemberAtFrame (the clip at sampleAt's motion frame, then the rig's own layer): the motion domain's
  applyRaw / applyLayer callbacks. Before, the host's default did nothing.
- range-pin.js captureRangePinTarget, applyRangePin and bodyOffsets on the live rig with pose-ik's typed solves. This
  is a second port of those three functions: the value-form port (`m/motion_range_pin.rs`, which the module traces
  measure) cannot share nodes between a chain and the hips joint, so a hips move does not reach the legs there. The
  math helpers are the value-form module's (made `pub(crate)`, no other change).
- motion/ik.js chainClipPositions: one table per live rig, written by ikEvaluate and read by ikBakeKeyframe (before,
  each call had its own empty table).
- domains/motion.js bakeRangePin: applyLayer evaluates the state applyRangePin holds this pin's keys out of (the JS
  passes one object to both; the port evaluated the state with the pin's own keys still in it).
- command-bus.js refusal through validateReceipt: a refusal code outside studio-error-codes.js STUDIO_ERROR_CODES
  answers `INVALID_RECEIPT` with studio-schema-errors.js enumRefusal's words (60 recorded `OUT_OF_RANGE` pins).

Measured after the review: module traces 2,098 the same (unchanged); recorded actions 549 of 565 (rangePin.apply 173
of 189); whole sessions 0 of 192, cast rows and receipts 26 of 192 (floor 190); `NOT_BOUND` answers 0 of 565 actions;
cc-pose lib tests 73 of 73. The remaining 16 actions, their cause and every other limit:
`024e/review-pose-bind.md`.

## page-pose: Pose mode bound in the page (measured 2026-12-09, Mac arm64, cargo -j 2, release)

What is bound (corpus `024e/corpus/pose`, the JS original of this tree as the reference):

- The kernel opens a scene's shot document of version 7 as the Studio reads it (`cc-pose/src/shot_document.rs`,
  called by cc-kernel's open): the 42 sessions of 14 projects not opened before now open.
- The rig host stands a stage's rig rows as the page carries them over to its look (scenes.js createSceneStage
  carriedOver: a stage without `figureBody` is of the rig's own body; `bind/rigs.rs` body_scale). This was the
  unexplained cause of the 16 `motion.rangePin.apply` differences of the pose-bind review.
- A drag's lane calls run on the live rig (`bind/drag.rs`): solveDragTarget, clampDragTarget (floor and the contact
  projector over the other characters' capsules), chainsChangedBy, the hips and swing solves, plant feet, body
  contact, bakeIkDragKey / bakeIkDragRange on the typed rig, Fix mode's island (pose-take's bakeFixIsland over the
  domain). The 86 recorded ik-drag samples pose-drag left are now run through these typed ports in the chain below.
- `bind/session.rs` Editor: Pose mode held open on a document (open at the playhead, a solve per handle event, the
  drag's end, Apply range, the key bar's K and Breakdown); `run_drag` and the kernel's `pose` method take a `drag`
  (`{ solves, end?, apply?, fixMode?, targets?, after?: ["key" | { breakdown }] }`) in place of `action`, in the one
  shot and the gesture form (CONTRACT.md 21 unchanged otherwise).
- `cc-viewport/src/pose.rs`: Pose mode in the page's viewport module (`pose.open|event|sync|state|close`): the
  handle model (pose-handles' IkHandles) over the editor's live rig, the handles as cc-gpu overlays, the posed rig in
  the figure (a pose-layer hook in cc-view stage_characters.rs).
- `src/kernel/pose-kernel.js`: a finished drag, K, Unkey, Breakdown, Apply range and motion actions run as the
  kernel's `pose` on the page's own kernel session (scene-kernel.js `edit`), the changed layers shown in the motion
  store; view-shadow.js routes the pointer to the handles in Pose mode; App.jsx and PoseKeyBar.jsx hand over.

Measures: recorded actions 733 of 733 (was 549 of 565, 42 sessions not opened); drag steps through the viewport's
Pose mode and the kernel's drag 564 of 584; the page (kernel view on, 3 projects): Pose tab opens, a handle drag,
K and Fix-off Apply range change the saved document through kernel transactions, and the document after one fixed
drag equals the JS page's (3 of 3). Detail, limits and deletions: `024f/fix-page-pose-diff.md`.

## page-pose review (2026-12-09, Mac arm64, cargo -j 2, release)

- `tests/pose_drags.rs` (cc-viewport): a drag whose presses are all on the canvas runs at the frame the recorded step
  ends on (a press on the page chrome before it can move the playhead away from the oracle's `args.frame`); the bone
  check finds the recorded bones by rig name. Drag steps 566 of 584 (was 564); the kernel's start rig equals the
  recorded one exactly on the 75 drags that have a recorded state on their frame.
- `src/kernel/pose-kernel.js`: a text a drag tells is shown in the page's language, as the JS's `ko()` does.
- Left: 12 chain keys at the drag's frame off by 3e-5 to 8e-4 (cause not found; targets, start rig, contact measures
  and the JS's two runs ruled out), 5 presses on page chrome the recording has no layout for, 1 Apply range. Whole
  sessions not re-run (replay-port.mjs writes no editor state). Deleted: nothing (the switch and the three.js mount are
  the page lane's).

## del-pose: the three.js Pose mode code deleted (2026-12-09, Mac arm64)

With the kernel view the Studio's only viewport (lane flip) and Pose mode bound to cc-pose in the page (page-pose),
nothing mounted the three.js Pose mode handles any more. Deleted, each with no importer left outside its own tests:

- `posestudio.jsx` internals: `PoseHandles`, `IkHandles`, `RangePinMarker` and their helpers (1,200 lines); the file
  keeps the two panels (`PoseStudioPanel`, `PoseTileGrid`) and `warmPoseThumbnails`.
- `pose-overlays.jsx` (App.jsx imports `useFingerEdit` from `finger-handles.jsx`), the `FingerHandles` component of
  `finger-handles.jsx` and the exposure probe ref only it filled.
- `poser/ui/PoserHandles.jsx`, `poser/ui/poser-marks.jsx`, `poser/ui/poser-controller.js`, `poser/ui/rig-bridge.js`
  (rig-bridge is ported: `m/poser_ui_rig_bridge.rs`).
- `pose-gizmo.js` and `pose-gizmo.css`, `motion/ik-pick.js`, `motion/ik-exposure.js`, `motion/fingertip-pick.js`.
- `view-ghosts.jsx`; `physics-overlay.js` (its overlay set was empty since `physics-overlay.jsx` went; App.jsx's two
  `syncPhysicsOverlays` calls went with it).
- Tests of those files only: `test/verify-pose-gizmo.mjs`, `test/verify-fingertip-pick.mjs`,
  `test/ik/verify-ik-pick.mjs`, `test/bus/verify-motion-poser.mjs`, `test/qa-view-ghosts-browser.mjs`; source checks
  of the deleted code in `test/verify-appearance.mjs` (9) and `test/verify-playback-render-isolation.mjs` (1).

Kept, with who needs them: the rest of the deletion list above (the motion domain `domains/motion.js`, `motion/ik.js`
and the modules App.jsx, the panels, the fix tools and the agent's motion facts import; `src/motion3` for the old
motion tool, MCP and `motion-v4`). Unreached now but kept: the Auto Pose solver (`poser/*.js`, `poser/ui/poser-pick.js`,
`solve-loop.js`, `solve-guard.js`, `pose-ops.js`: an owner decision above keeps Auto Pose; the kernel view draws no
Auto Pose handles yet) and `motion3/physics-view.js`, `motion3/physics-trail.js` (what the physics overlay draws: the
reference for a kernel-view overlay, which `motion.physicsOverlay` still sets).

After review: `motion/ik.js` `ikControlIsExposed` went too (its only page caller was `motion/ik-exposure.js`; ported as
`m/motion_ik.rs` `ik_control_is_exposed`, its JS samples kept in the pose traces), with its three checks in
`test/ik/verify-ik.mjs`; comments naming the deleted components were reworded.

## pose-rest: the motion domain's last page operations on the kernel (2026-12-09, Mac arm64, cargo -j 2, release)

After page-pose, four page operations still ran on the JS motion domain (`src/domains/motion.js` useMotion): the
finger panel's bends, Auto Pose's hand-over, the range pin panel and the timeline's key move. They now run as the
kernel's `pose` method in its drag form (CONTRACT.md 24), on the Editor of `bind/session.rs`:

- `src/bind/rest.rs` (new): fingersOf and solveFingerGesture on the live rig's fingers (pose-rig's typed
  `solve_finger_gesture_rig`; before, the bound lanes answered with the "waits" stub); Auto Pose's write
  (rig-bridge.js write: findBone by name, the locals set, the world matrices updated) and the tracks it keys
  (`POSER_KEY_TRACKS`); the panel presses (`Control`: applyRangePinDraft, previewRangePinDraft, deleteRangePin,
  ikMoveKeyframe of the already ported controller in `m/domains_motion.rs`); the toasts the domain gives
  (`appContext.notify`) kept with the Korean and Chinese texts they were picked from (`pick` / `notify`).
- `bind/session.rs`: solve payloads `Curl` and `Bones`, `After::Control`, the receipt's `rangePinPreview` and
  `rangePinSelection`, DocHost's ko and notify through `rest`; a drag of key moves alone does not open Pose mode.
  `bind/drag.rs`: the fix island's toast is told once (through the host). `bind/lanes.rs`: the two finger calls bound.
- `src/kernel/pose-kernel.js`: `fingers`, `poser`, `rangePin`, `previewRangePin`, `removePin`, `moveKey` (one kernel
  gesture per pointer drag on the timeline, committed when the pointer comes up), `moveKeyEnd`.
- `src/domains/motion.js` useMotion: the finger solves wait for the slider's release and go to the kernel; the range
  pin panel, the key move and `ikPoserWrite(bones)` (new: the Auto Pose hand-over) call the kernel only; their JS
  bodies are deleted (below).

Measure (`024g/notes-pose-rest/tools/rest-check.mjs`): the 64 saved projects of `024e/corpus/pose/projects`, the JS
reference page (tree `22cbeb65`) against the kernel page, the same calls of useMotion's functions (finger fist preset,
a recorded Auto Pose answer from `test/fixtures/poser/ybot-goldens.json`, range pin Apply / preview / delete, one key
move, a pointer gesture of three moves, one undo): 576 steps, 534 the same. Of the 42 others: 21 on the 4 projects
whose active character is a capsule figure (Pose mode refused, the panels unreachable), 11 toast captures alone whose
timing differs (a repeated toast does not restart its 2.2 s timer, the kernel steps are slower), 8 on one project whose
page kernel was not open yet at the first step (`The scene kernel is not running in this page.`), 2 undos on two
large documents whose kernel history restarts after every edit (scene-kernel.js keepJournal). Detail:
`024g/fix-pose-rest-diff.md`. Unchanged: recorded actions 733 / 733 (`--test sessions`), drag steps 566 / 584
(`cc-viewport --test pose_drags`).

Deleted (JS the kernel replaced, no other importer): useMotion's range pin capture, preview, apply and delete bodies
(`rangePinObjectWorldMatrix`, `rangePinApplyFrame`, `captureRangePinTargetForDraft`), its JS key move, the JS finger
and Auto Pose branches of `ikSolve`; `motion/fingers.js` solveFingerGesture and solveFingerReach (and the reach test);
`domains/motion/motion-range-pin-rules.js` rangePinConflictFrames, overlappingRangePin, rangePinOverlapMessage. Kept
and why: `domains/motion.js` itself (the page's motion store, playback projection and the bus commands of
`commands/motion.js` that the agent's tools call still run on it), `motion/range-pin.js` captureRangePinTarget (its
test builds the pins `applyRangePin` is tested on; the bus path's bakeRangePin still runs applyRangePin), `src/motion3`
(65 importers outside it, 53 under `src`; the motion domain is one of them), `COZYCLAY_MOTION_ENGINE=old` (then read by
`bin/agent/motion-engine.mjs`, `bin/cozyclay.mjs`, `src/lowvis/studio/figure.js`, cc-told; since removed: no code
reads the switch).

## pose-rest review (2026-12-09, Mac arm64, cargo -j 2, release)

Repairs:

- `src/kernel/pose-kernel.js`: a timeline key drag now commits when the pointer comes up. The window listened for
  `pointerup` in the bubble phase, and the timeline's key handlers stop that event, so a real drag (CDP mouse events
  through the timeline) left the move open until the next click anywhere. `pointerup` and `pointercancel` are now
  capture listeners; the window's `blur` stays a bubble listener.
- `bind/session.rs` DocHost `attach_frame` and `bind/rigs.rs` `attach_frame` (port of stage-attach-frames.js
  attachFrameMatrix on the live rig): a range pin whose target object is carried by a character (`attach`) is captured
  and baked in the carrier bone's frame, as the JS's `shared.attachFrameRef`. Before, the kernel took the object's
  local numbers as world numbers (range pin Apply on an attached object: target off by metres). The bus path
  (`motion.rangePin.apply`) uses the same host and is unchanged on the recorded actions (733 of 733).
- `src/domains/motion.js`: each move of the finger slider goes to the kernel in order (a curl moves the finger from
  the shape it has, fingers.js solveFingerCurl, so the last value does not stand for the moves); an edit before the
  page's scene kernel opens is refused and told (`poseKernel.ready()`), not thrown.

Measure (`024g/notes-pose-rest/review/rest-check3.mjs`, the 64 projects, JS page `22cbeb65` against this page):
the lane's 9 steps plus finger slider and open preset, a range pin over the whole take, the panel's overlap and
conflict refusals and their previews, an object-target pin, key moves onto a key, from an empty frame and to both
ends, deletes, keys from K, and one real pointer drag of a timeline key with its undo. 1,777 steps, 1,603 the same;
with Pose mode open (60 projects) 1,587 of 1,677. Every difference is one of four causes (`024g/review-pose-rest.md`).
The real key drag differs on 60 of 60 by design (below). Recorded actions 733 / 733, drag steps 566 / 584, cc-pose
lib 77 pass.

Changed behaviour (policy): a timeline key drag moves the key to the frame under the pointer when the pointer comes
up, as one undo step. The JS moved the key at each pointer move; its marker was redrawn under the pointer, the drag
lost the pointer and the key stopped short of the pointer (60 of 60 projects: the kernel's move is 1.2 to 3.5 times
the JS's). The marker does not move until release.

## del-pose (round 024g): the page's last JS pose edits on the kernel, the JS drag path deleted (2026-12-09, Mac arm64)

No Rust and no page module changed: every edit below goes through controls `src/kernel/pose-kernel.js` already had.

- `src/domains/motion.js` useMotion: `ikSolve` queues each handle solve in the kernel's solve form (bind/session.rs
  `Solve`: a point, a finger curl, a swing or a body move) and `ikDragEnd` hands them to `finishDrag` as one drag (the
  finger panel's path, now every kind; its one other caller is App's QA seam `ikPreviewApply`). The JS solve on the
  page's three.js rig, its pre-drag record, the JS Fix-mode island bake, the JS preview (`pendingIkEdit` and its
  restore / apply / cancel) and the poser-camera entry (`poserCamRef` is never mounted) are deleted.
  `applyPendingIkEdit` / `cancelPendingIkEdit` are the kernel's `applyPending` / `cancelPending`.
- The Full-Body lane's key delete (`ikDeleteKeyframe`) and a pose picked in Pose mode over a take (`ikApplyPoseAsKey`)
  stay on the motion domain's bus commands (`character.removeIkKey`, `ik.applyPose`), as on the base: as kernel
  actions, one Cmd+Z after them left the edit in place on the two large documents of the corpus (below), which the
  base undoes. `ikApplyPoseAsKey`'s JS bake without the motion store (test fixtures only) is deleted; without the store
  it answers false and the caller applies the pose plainly.
- `src/shell/PoseKeyBar.jsx`: K, Shift+K and Breakdown run on the kernel only; the JS fallbacks are deleted (the bar's
  Pose-mode buttons exist only while the kernel's Pose mode is open; without the kernel the press is refused and told).
- Deleted files (no importer left): `motion/ik-drag.js`, `motion/contact-project.js`, `motion/ik-key-json.js`,
  `ik-camera.js`; functions: `fix-islands.js` bakeFixIsland, `pose-keys.js` keyAll, `pose-breakdown.js`
  snapshotLocalRig / restoreLocalRig / applyBreakdownPose / breakdownPlacement. Their tests went with them
  (`ik/verify-ik-drag-delta`, `ik/verify-ik-drag-reach`, `ik/verify-contact-project`, `qa-ik-contact-browser`,
  `verify-ik-entry-camera`, `bus/verify-motion-multichar`, `bus/verify-motion-ui-physics`: the last two drove the JS
  drag and preview of useMotion). `ik/verify-range-pin` and `ik/verify-ik-blend-range` read keys through the page's
  codec (`motion-intent-codec.js`) instead of `ik-key-json.js`.

Measure (`024g/notes-del-pose/tools/del-check.mjs`): the 64 projects of `024e/corpus/pose/projects`, the JS page (tree
`14984c54`) against this page, the same calls: the QA drag seam, the timeline's + key, two key deletes, a pose keyed
over the take, one undo, the key bar's K, Breakdown and Shift+K, Pose mode off. 700 steps, 689 the same; of the 11
others, 10 on the two large documents whose kernel history restarts after every edit (scene-kernel.js keepJournal:
one Cmd+Z after a kernel edit steps another page entry; pose-rest named it) and 1 toast captured at a fixed time. 024f's
page check (8 projects): Pose mode 8, drag 7, K 8, Apply range 7, saved document equal to the JS page's 8 / 8 (the same
project as before has no handle under the scripted point). Playback (`check-app.mjs`, 7 projects) follows 7 / 7.

Still JS and why: `domains/motion.js` itself (the page's motion store, the playback projection on the three.js picture
rig, the agent's motion bus commands of `commands/motion.js`), the timeline's + key (`bakeCurrentKey`: the tracked
parts baked from the picture rig; cc-pose's `ik_add_keyframe` is ported but no page control reaches it), the object
range pins' rebuild (`bakeRangePin` on the picture rig), `motion/ik.js` (the picture rig's evaluate and resolve, and
`solveHipsTranslateToFloor` for `range-pin.js`).

Review of del-pose: the JS drag solvers of `motion/ik.js` that only tests still called (solveMidJoint, solveSwingAngle,
solveEffectorSwing, ikPlantFeet, ikSolvePlantedFeet, applyBodyContact, clampIkTargetToFloor, MID_TRACKS; cc-pose's
`motion_ik_drag.rs` is the drag the page runs) are deleted with their checks in `ik/verify-ik`, `ik/verify-ik-lie-down`
and `ik/translation-step`; the checks of what stays (bake, evaluate, hips translate, the hips-to-floor rest on a
shoulder) set the pose they need directly. `tools/oracle/pose/trace-hook.js` still names them: it traces a JS
reference tree.

Review measure (`024g/notes-del-pose/tools/review-check.mjs`: del-check with one undo and one redo after the key
delete), the 64 projects, the JS page (`14984c54`) against this page: 828 steps, 828 the same, 0 page errors. Before the
two edits went back to the bus, the same check gave the key delete's undo and the pose's undo different on 088f2923
and 2cb5fdc9 (the kernel kept the edit).

## md-bus (round 024h): the motion bus's pose commands on the page's kernel (2026-12-10, box: Linux x86_64)

The agent's pose and IK commands, registered by `src/commands/motion.js` (ik.applyPose, motion.rangePin.apply and
motion.rangePin.remove, ik.moveKey, ik.setKey / ik.removeKey / ik.clearKeys and character.setIkKey / removeIkKey /
clearIkKeys), now edit on the page's scene kernel. Before this, they ran on the JS motion domain.

- The commands check their arguments in JS as before. The edit is `ports.poseBus(id, args)`.
- `src/kernel/pose-bus.js` (new) `runPoseBus`:
  - The edit is the kernel's `pose` method in its action form (bind/session.rs `run`, the port measured 733 / 733
    above), called through `pose-kernel.js` `action(id, args, { quiet: true })`.
  - showLayers shows the edit in the motion store inside the bus's own action. So the edit is one page undo entry.
  - A kernel refusal is thrown with the kernel's code and message. A code outside the bus's codes is thrown with its own
    code, so the page's bus meets the same validateReceipt check as before.
  - A capsule figure is refused first with the page's words (character-kind.js refuseRigOnly), as the domain did.
  - motion.rangePin.apply answers `{ residuals }` read from the kernel's saved document.
- `pose-kernel.js`: `run` and `action` take `{ quiet }`. With it, a refusal is not toasted, because the bus answers it.
- App.jsx gives the action port `poseBus`, in place of setCharacterIkKey, removeCharacterIkKey and clearCharacterIkKeys.

No Rust change. The Full-Body lane's key delete and a pose picked over a take go through these commands, so they reach
the kernel too.

Deleted from `src/domains/motion.js`:
- keyPose, setKey, moveKey, removePin and setRangePinState;
- useMotion's IK-key core: ikStateFor, editCharacterIkKeys, setCharacterIkKey, removeCharacterIkKey and
  clearCharacterIkKeys;
- the imports only these used.

`bakeRangePin` keeps only the object pins' rebuild (a projection).

The motion domain is still imported by App.jsx (useMotion: the motion store, the playback projection, the timeline's
+ key bake, the object pins' rebuild).

Not measured against the JS page in this round.

## md-timeline (round 024h): the Full-Body lane's + key and key delete on the kernel (2026-12-10, Linux x86_64, cargo 1.96)

- cc-pose `bind/md_timeline.rs` (`TimelineKey`): two presses in the `pose` method's drag form, `{ addKey: true }`
  (useMotion `ikAddKeyframe`: the tracked parts as the rig shows them at the playhead, keyed by `ik.setKey`; the toast
  "Full-body IK key at frame N"; nothing tracked: no key) and `{ deleteKey: frame }` (`ikDeleteKeyframe`:
  `character.removeIkKey` on the active character; nothing without a key there). They run the controller's
  `ik_add_keyframe` / `ik_delete_keyframe`, ported in 024f and reached by no page control until now. The + key opens
  Pose mode in the editor (timeline.jsx shows it only with `ikMode`); the delete does not. Hooked as
  `bind/rest.rs Control::Timeline`; the drag error text in `bind/session.rs` names the two forms.
- Page: `src/kernel/pose-kernel-timeline.js` (`timelineKeys`) puts `addKey()` and `deleteKey(frame)` on
  `appContext.poseKernel`; each is one `run` of `pose-kernel.js` (one kernel transaction, shown in the motion store as
  one page edit, the kernel's told texts toasted). `src/domains/motion.js` `ikAddKeyframe` / `ikDeleteKeyframe` call
  them; without the page's kernel the delete is refused and told, as the key move is.
- Deleted: the motion domain's `bakeCurrentKey` (the JS bake of the tracked parts on the picture rig and its `ik.setKey`
  bus run). `test/bus/verify-motion-fingers.mjs` makes its keyed finger with the same bake and `character.setIkKey`.
- Page module `src/kernel/cc-kernel.wasm` rebuilt from this tree (cargo 1.96, a light release profile without LTO;
  the integrator rebuilds it with the committed profile).
- Undo: one Cmd+Z reverts each edit only together with the undo lane (024h `port-024h2-undo`, `cfe61511`: the
  page's history answers undo, the kernel history is kept whole, a pose edit is one composed page entry). On this tree
  alone, Cmd+Z after either edit leaves it in place on some documents (the viewport session's own history step and the
  journal restart, both that lane's causes). Not measured against the JS page in this round.

## Lane del-poser: the JS Auto Pose solver deleted

The JS Auto Pose solver had no live importer and is deleted: `poser/{decode,floor,ik,poser,retarget,rig-lengths,rig,skeleton,ybot}.js`, `poser/skeleton.json`, `poser/ui/{pose-ops,poser-pick,solve-guard,solve-loop}.js`, the golden tests and their fixture, and the latency bench. What stays in `src/poser/`: the handle set and sends (`handles.js`), the effector encoding (`encode.js`), `mat3.js`, the network loader and the Pose Details panel. The cc-pose port of the rig hand-over (`m/poser_ui_rig_bridge.rs`) is unchanged; its fixture test reads a fixture made from the deleted JS and is skipped without one.
## tr-ik (round 024h): the fix rows, Merge, Fill's hand-over and the panels' key reads on the kernel (2026-12-10)

Translated by reading the JS (no recording, no replay; the owner's order of 2026-12-10). Linux x86_64, cargo 1.96.

- cc-pose `bind/fix_rows.rs` (`FixPress`): presses in the `pose` method's drag form. `{ fixKey: { op, part, ... } }`
  runs domains/motion/fix-islands.js `moveFixKey` ("move", "copy": `from`, `to`), `removeFixKey` and `addRestKey`
  ("remove", "rest": `frame`) through the host bakeFixIsland already used (`bind/drag.rs with_fix_host`); no Pose mode
  needed. `{ mergeFix: { part } }` is `mergeFixKeys`, ported here (it was not): the part's fix keys alone in a scratch
  map, the live rig posed at every frame they reach (`pose_rig_at`, fixView "fixed"), the moved bones and hips
  (Float32 as the JS stores them) written as a source-frame patch (`motion3_take_baked::source_patch`) onto the take and
  the full take, the keys cleared, one undo entry; the receipt's `output.merged` is `{ merged, left }`.
  `{ fillSpec: { frameCount } }` is PoseKeyBar's `poseKeysSpec` (motion/pose-fill.js, `m::motion_pose_fill`) on the
  live rig posed at each keyed frame (the rig put back after); `output.fillSpec` is `{ spec, frames, keyed }`. Merge
  and Fill open Pose mode. Hooked as `bind/rest.rs Control::Fix`; `bind/session.rs` adds the presses' answers to the
  receipt's output.
- cc-pose `bind/rigs.rs finger_curls`: the fingers of a live rig with `fingerCurl`; cc-viewport `pose.rs` answers them
  in Pose mode's state (`fingers: [{ id, side, name, curl, trackIds }]`).
- cc-viewport `motion.rs`: `motion.*` methods over the existing ports (fix-weight.js FIX_PARTS, islandsOf,
  partKeyFrames; fix-keys.js partKeysOf, convertBandKeys; placement-keys.js placementRows, samplePlacement;
  pose-breakdown.js breakdownNeighbors; fingers.js FINGER_PRESETS; ik.js ikKeyframes over decoded rows;
  motion-range-pin-rules.js sameRangePinPreview; take-source.js normalizeTakeSource, savedTakeSource and the raw-track
  compile). Page glue `src/kernel/motion-kernel.js` (synchronous, the viewport module rig-kernel.js loads).
- Page: the fix rows (TimelineFixIslands.jsx), Fix tools (FixTools.jsx), the key bar (PoseKeyBar.jsx: Breakdown,
  Fill, the Body lane's keyer now in pose-kernel.js), the finger panel (FingerPanel.jsx, pose-controls.js, App.jsx's
  focused hand) read and edit on the kernel. The motion domain and App.jsx pose no three.js rig any more (no
  resolveIkRig, ikEvaluate, ikSeedTargets, playTakeFrame, poseMemberAtFrame, rig undo images); the IK state a layer
  keeps is its decoded keys and pins, for the JS readers that pose their own rig (the agent's motion measures, Send
  fixes). `ikChains` is a flag: the active character's capabilities allow IK.
- Unit tests: `cc-pose bind::fix_rows::tests` (presses, Merge's pose count), `cc-viewport motion::tests` (fix rows,
  placement, Breakdown, key frames, presets, take sources, previews), expected values from the JS functions' lines.
## tr-physics (round 024h): the motion check of a take on the kernel, its JS deleted (2026-12-10, cluster, cargo 1.96)

`verify_result`'s motion check (src/studio-agent-motion.js verifyInstalledTake) runs in the viewport module:
`measure.verifyTake` (crate cc-measure, feature `page`, `src/physics.rs`; routed by cc-viewport `web.rs`).

- `physics.rs` translates center-of-mass.js, physics-surface.js, physics-review.js (support sites, limits,
  supportIntervals, physicsMetrics), physics-support.js, ground.js and studio-agent-motion.js. Its rigs are cc-pose's
  (`build_rig_model_rig` in the page's look, placed at the playhead as characterViews places them, posed by the take's
  frame and `motion_ik::ik_evaluate`).
- `collisions.rs` is the typed door to cc-pose's ports of fix-collisions.js, collision-blockers.js and far-box.js (the
  rig as the three.js tree those ports read). No collision function is written twice.
- Page: `studio-app-binding.js` hands `ports.verifyTake` the environment, each cast member's take as plain arrays and
  its IK keys as `motion-intent-codec.js` encodes them; App.jsx answers it with `measureKernel("measure.verifyTake")`.
  The live key map's deep copy and stamp (copyPhysicsKeys, physicsKeyStamp) moved verbatim into
  `motion-intent-codec.js` (copyMotionKeys, motionKeyStamp): they copy the page's three.js key objects.
- App.jsx no longer mounts `useHeldObjectEdit`: its gizmo was not mounted since the three.js gizmos went, so its only
  output was the take tracks unchanged. The held object's gizmo and trail are cc-view's (`handles/held_object_edit.rs`,
  `scene/held_object_pose.rs`).
- Deleted: src/motion/{fix-collisions,collision-blockers,far-box,center-of-mass,physics-review,physics-support,
  physics-surface,ground}.js, src/studio-agent-motion.js, src/held-object-pose.js, src/held-object-edit.jsx and 12 tests
  of them. Tests: `cargo test --release -p cc-measure --features page --lib` (23 pass).

Changed: the check is synchronous (no frame budget); a cast member's rig is the kernel's, so "rig is not loaded yet"
means the viewport kernel has no open session; the rest pose is the take or saved pose at the playhead with the IK
layer on, as the page draws it, not a clone of a three.js rig.

## Lane pose-app (024i): the page's last JS IK and its three.js math

The page's JS IK (`motion/ik.js`, `motion/fingers.js` and what only they imported: `fix-weight.js`, `fix-keys.js`,
`find-bone.js`), the key codec (`domains/motion/motion-intent-codec.js`), `domains/motion/pose-keys.js` and
`fix-send.js` are deleted; their ports were in cc-pose already. What the page still called is bound in the viewport
module:

| method | answers | Rust |
|---|---|---|
| `motion.codec` { op, value } | the codec over the page's live key map, which holds plain { x, y, z(, w) } now: `decodeKeys`, `encodeKeys`, `stamp`, `encodeRangePins`, `decodeRangePins`, `decodeRangePinResiduals` | `m/domains_motion_motion_intent_codec.rs` (+ `motion_key_stamp`) |
| `motion.ikTracks` | ik.js IK_TRACKS and FK_TRACKS ids | `m/motion_ik.rs` |
| `motion.fixDeltas` { rows, frame } | fix-send.js deltasOf by the bone names resolveIkRig looks for | `m/fix_send.rs` |
| `app.groundHit`, `app.boxBounds`, `app.lookAngles` | App.jsx's drop ray onto the ground, a prop's world box, the shot camera's look angles (YXZ) | cc-viewport `app_math.rs` over cc-view `three_math` |

Page glue: `src/kernel/motion-kernel.js` (codec, `emptyIkState`, `ikTrackIds`), `src/kernel/app-math.js`. App.jsx
imports no three.js. Send fixes (FixTools.jsx) is refused and told until the kernel makes a fix's before | after pose
and picture (the JS posed the page's three.js rig, which is gone).

## Made cards' poses (lane camera-rest)
`src/made-pose.js` (67 lines; listed above as not a body pose) is ported as `crates/cc-pose/src/made_pose.rs`
(`to_root_frame`, `from_root_frame`) and deleted. The page reaches it through the viewport module's
`madePose.toRootFrame` / `madePose.fromRootFrame` (cc-viewport `page_camera.rs`; glue `src/kernel/page-camera.js`,
which lays each answered pose over its record as the JS's spread did). Callers: `made-card-collect.js`,
`made-card-place.js`.
