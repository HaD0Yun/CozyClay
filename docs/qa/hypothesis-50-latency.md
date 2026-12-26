# Hypothesis 50 request latency

The harness replays one fixed chair-placement request through a native Three.js scene and the CozyClay scene editor path.

```sh
node tools/request-latency-harness.mjs --iterations 20 --network-ms 0
```

The run used 20 measured iterations after one warm-up on `ubuntu-baremetal`, with the CPU projection renderer and no provider call.

| Path | model p50 | tool p50 | engine p50 | render p50 |
| --- | ---: | ---: | ---: | ---: |
| Pure Three.js | 0.0017 ms | 0.0598 ms | 0.9853 ms | 0.0353 ms |
| CozyClay legacy | 0.0016 ms | 0.0581 ms | 2.1378 ms | 0.0401 ms |
| CozyClay optimized | 0.0016 ms | 0.0583 ms | 1.5495 ms | 0.0405 ms |

The measured kernel gain is **0.5883 ms**, or **27.5%**, at the engine stage.

The measured whole-request gain is **0.5386 ms**, or **23.7%**, after summing model, tool, engine and render stages.

The optimization fetches one verified scene response instead of two and skips seven static-camera interior probes that cannot change the camera.

The legacy harness path restores both pre-change behaviors so the comparison covers the whole implementation delta.

The baseline made 2 requests and transferred 25,294 bytes per run, while the optimized path made 1 request and transferred 12,647 bytes.

Quality stayed exact in the harness with `pixelMismatches: 0` and `baselineOptimizedMatch: true`.

`UNVERIFIED` rules remain provider model latency, because the replay has no model call, and browser GPU render latency, because the harness uses a deterministic CPU projection kernel.
