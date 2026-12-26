#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { runHarness } from "../tools/request-latency-harness.mjs";

const report = await runHarness({ iterations: 2 });
const cozy = report.rows.filter(row => row.kind === "cozy");
assert.equal(cozy.length, 4, "warmup is excluded and each measured run has both CozyClay paths");
assert.ok(cozy.filter(row => row.mode === "legacy").every(row => row.requests === 2), "legacy path records two source requests");
assert.ok(cozy.filter(row => row.mode === "optimized").every(row => row.requests === 1), "optimized path records one source request");
const baselineBytes = cozy.find(row => row.mode === "legacy").bytes;
const optimizedBytes = cozy.find(row => row.mode === "optimized").bytes;
assert.ok(baselineBytes > optimizedBytes, "legacy path transfers both responses");
assert.equal(report.summary.quality.pixelMismatches, 0, "the optimization keeps the rendered pixels unchanged");
assert.equal(report.summary.quality.baselineOptimizedMatch, true, "legacy and optimized CozyClay output matches");
assert.ok(report.summary.kernelGain && report.summary.wholeRequestGain, "kernel and whole-request gains are separate");

const source = await readFile(new URL("../src/scene-node/source.js", import.meta.url), "utf8");
assert.match(source, /const canMoveBetweenKeys = track \|\| typeof source\.frame === "function"/);
assert.match(source, /const probe = !legacy && canMoveBetweenKeys/);

console.log("PASS request harness covers Three.js and CozyClay layers with quality parity");
