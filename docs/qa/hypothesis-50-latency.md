# Hypothesis 50 request latency

The harness replays one fixed chair-placement request through a native Three.js scene and the CozyClay scene editor path.

```sh
node tools/request-latency-harness.mjs --iterations 50 --network-ms 0
```

The exploratory run used 20 measured iterations after one warm-up on `ubuntu-baremetal`, with the CPU projection renderer and no provider call. The final integrated commit was repeated three times with 50 measured iterations per run.

| Path | model p50 | tool p50 | engine p50 | render p50 |
| --- | ---: | ---: | ---: | ---: |
| Pure Three.js | 0.0017 ms | 0.0598 ms | 0.9853 ms | 0.0353 ms |
| CozyClay legacy | 0.0016 ms | 0.0581 ms | 2.1378 ms | 0.0401 ms |
| CozyClay optimized | 0.0016 ms | 0.0583 ms | 1.5495 ms | 0.0405 ms |

The exploratory 20-iteration sample measured a kernel gain of **0.5883 ms**, or **27.5%**, at the engine stage.

The final repeated measurement at commit `5509ae258c43764ad4b4e7004b7c1f738fa8e2e9` produced kernel gains of **9.30%**, **4.24%**, and **13.53%** across three 50-iteration runs. The median was **9.30%**. Whole-request gains were **7.82%**, **4.30%**, and **10.84%**, with a median of **7.82%**. `pixelMismatches` stayed `0` in every run.

Pure Three.js remained faster in the fixed replay. In the first final run its engine-stage p50 was `0.664804 ms`, compared with `0.951400 ms` for optimized CozyClay. The 40% faster target is therefore unverified and not claimed.

The optimization fetches one verified scene response instead of two and skips seven static-camera interior probes that cannot change the camera.

The legacy harness path restores both pre-change behaviors so the comparison covers the whole implementation delta.

The baseline made 2 requests and transferred 25,294 bytes per run, while the optimized path made 1 request and transferred 12,647 bytes.

Quality stayed exact in the harness with `pixelMismatches: 0` and `baselineOptimizedMatch: true`.

`UNVERIFIED` rules remain provider model latency, because the replay has no model call, and browser GPU render latency, because the harness uses a deterministic CPU projection kernel.
