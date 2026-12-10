# The old engine's fixes and schema in Rust (cc-motion `v3::fix`, `v3::schema`)

`src/motion3/fix/*.js` (21 files) and `src/motion3/schema/*.js` (5 files) ported one to one, a Rust file per JS module.

## The seam
- `v3::fix::take`: the take the fixes work on (compile.js `out`): frames, baked channels (JSON-shaped values), keys,
  the lever maps (push, swivel, skinPush, fkArm), the time map, the flight fields, `selfKeys`; `ext` for what the
  solve keeps besides. A clone is fix/index.js snapshot.
- `v3::fix::ext::Host`: one method per function the fixes call outside fix/ (engine solve/rebake/all, QA, body skin,
  anchors, object poses), its JS name on each. The compile port implements it once.
- `v3::fix::ext` also writes out the small pure pieces and constants fix/ and schema/ import (compiler/math.js,
  pose.js SIDES/turnWeight/tiltFrame, QA_LIMITS, CAPSULES, MIN_RUN ...). Where those modules' ports land, each
  becomes a `pub use` of them.
- `bake` / `clasps` on the take: claspAt's per-bake cache (the JS caches per out.keys/out.baked object);
  `fix::index::rebake` gives each rebake a new number.

## Checked
- Unit tests beside the code (29). The schema's tables, examples, notes, refusal paths, literals and type lines are
  byte-equal to the JS module's own values (`v3/schema/js-expected.json`, printed once by Node).

## Per-case code (rules 1, 2)
Every fix keeps its thresholds as the JS has them; none is new: reach (hips drop to 5 cm), reachBody (lean 25 deg,
shift 8 cm, drop 15 cm), slide (1 cm drift, pivots to 15 cm), turn (6 deg a frame), ground (15 cm lift), clear (30 cm
lift), push (penetration up to 5 cm), person, otherHand (two-hand carry), self and self repair (elbow plan, budgets),
retime, ballistic (0.5 m), spin.
