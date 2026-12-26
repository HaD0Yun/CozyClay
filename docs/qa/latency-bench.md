# Latency benchmark

`tools/benchmark-latency.mjs` measures local request latency in three stages so model time, tool overhead and the Three.js engine are not mixed into one number.

## Run

Install dependencies in the worktree, then run a short smoke measurement.

```sh
node tools/benchmark-latency.mjs --iterations 20 --warmup 5 --objects 32 \
  --out /tmp/cozyclay-latency.json --markdown /tmp/cozyclay-latency.md
```

Use `node --expose-gc tools/benchmark-latency.mjs ...` when comparing commits on a quiet machine. The garbage collector runs before each timed sample and is recorded in `settings.gc`.

`--request place_props,animate_camera` limits the run to selected representative requests. `--model-ms N` records an externally measured provider latency without adding it to local timings.

## Stages

| Stage | Includes | Excludes |
| --- | --- | --- |
| `control` | Raw Three.js scene construction and the request's deterministic transforms | CozyClay source lifecycle and JSON tool envelope |
| `engine` | `createSource`, document creation, frame seeking and the same transforms | JSON envelope parsing and provider latency |
| `request` | JSON envelope parsing, validation and the engine stage | Provider latency unless supplied with `--model-ms` |

`engineOverheadP50Ms = engine.p50Ms - control.p50Ms` estimates engine work above a pure Three.js control. `toolOverheadP50Ms = request.p50Ms - engine.p50Ms` estimates local request parsing and dispatch. Provider timing stays in `separation.modelMs` so a remote model cannot be mistaken for engine work.

## Reproducibility

The JSON report records the commit, CozyClay and Three.js versions, Node version, platform, architecture, CPU model, object count, request ids, iterations, warmup count and whether GC was enabled. Every stage records each sample, p50, p95, mean, min, max, peak heap and peak RSS. The workload uses fixed request steps and deterministic geometry-free transforms. Run at least 20 measured iterations after 5 warmups on the same host and settings.

## Representative requests

`place_props` places 12 props, seeks frame 48 and inspects three frames. `animate_camera` seeks every frame from 0 through 96 and inspects five frames. `inspect_scene` seeks four frames and reads world matrices. These are local deterministic replays, so they do not require provider credentials or a browser.

A report does not claim to measure a remote model when `modelMs` is null. Capture provider timing separately and pass its median with `--model-ms` when a complete end-to-end budget is needed.
