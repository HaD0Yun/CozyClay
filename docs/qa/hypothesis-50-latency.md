# Hypothesis 50 request latency

The harness replays one fixed chair-placement request through a native Three.js scene and the CozyClay scene editor path.

```sh
node tools/request-latency-harness.mjs --iterations 50 --network-ms 0
```

The final integrated commit was measured three times on `ubuntu-baremetal`, with 50 measured iterations per run, one discarded warm-up, no provider call, and the deterministic CPU projection renderer.

| Run | Cozy kernel gain | Whole-request gain | Pixel mismatches |
| --- | ---: | ---: | ---: |
| 1 | 4.14% | 3.70% | 0 |
| 2 | 8.12% | 7.16% | 0 |
| 3 | 2.95% | 2.42% | 0 |
| Median | 4.14% | 3.70% | 0 |

Pure Three.js remained faster in this fixed cold replay. The median optimized CozyClay engine p50 was `0.848141 ms` versus `0.613699 ms` for Pure Three.js, so the 40% faster target is not claimed for this workload.

The request path now fetches one verified scene response instead of two, skips static-camera interior probes, reuses static camera framing keys, defers unused motion and travel services, and builds generated shot documents without a second repair pass. It returns exact pixel parity with `pixelMismatches: 0`.

The optimized path made 1 request and transferred 12,647 bytes per run. The legacy path made 2 requests and transferred 25,294 bytes.

The H55 and H56 cold replay changes passed the full Node suite and lint, but their single-run engine delta stayed within host variance. They remain because they remove unconditional setup without changing the public source behavior.

## Static-world steady state

```sh
npm run bench:static-world -- --iterations 12 --warmup 3 --frames 240
```

This benchmark excludes startup and compares 240 repeated frame updates with static roots mounted under `matrixAutoUpdate=false` holders.

| Roots x children | Nodes | Pure Three.js p50 | CozyClay p50 | Gain |
| --- | ---: | ---: | ---: | ---: |
| 32 x 8 | 288 | 3.008 ms | 0.751 ms | 75.04% |
| 128 x 8 | 1,152 | 14.113 ms | 3.579 ms | 74.64% |
| 32 x 32 | 1,056 | 11.855 ms | 0.825 ms | 93.04% |
| 128 x 32 | 4,224 | 48.138 ms | 3.502 ms | 92.73% |

The gain comes from freezing the whole mounted content wrapper, then re-enabling parent watching only when a route exists. The renderer skips immutable descendants while preserving parent-change refreshes.

Quality and regression checks passed with `npm run build`, `npm run lint`, and `node tools/run-tests.mjs` reporting 232 Node verification files.

Provider model latency, browser GPU render latency, unseen-request generalization, model replacement, and human naturalness remain `UNVERIFIED`.
