import assert from "node:assert/strict";
import { runBenchmark, REPRESENTATIVE_REQUESTS, markdownReport } from "../tools/benchmark-latency.mjs";

const report = runBenchmark({ iterations: 2, warmup: 1, objectCount: 4, requests: REPRESENTATIVE_REQUESTS.slice(0, 2), modelMs: 17 });
assert.equal(report.schema, "cozyclay.latency-bench.v1");
assert.equal(report.settings.iterations, 2);
assert.equal(report.settings.warmup, 1);
assert.deepEqual(report.settings.requestIds, ["place_props", "animate_camera"]);
assert.equal(report.rows.length, 2);
for (const row of report.rows) {
	for (const stage of [row.control, row.engine, row.request]) {
		assert.equal(stage.count, 2);
		assert.ok(stage.p50Ms >= 0);
		assert.ok(stage.p95Ms >= stage.p50Ms);
		assert.ok(stage.peakHeapUsedBytes > 0);
		assert.ok(stage.peakRssBytes > 0);
	}
	assert.equal(row.separation.modelMs, 17);
	assert.ok(Number.isFinite(row.separation.engineOverheadP50Ms));
	assert.ok(Number.isFinite(row.separation.toolOverheadP50Ms));
}
assert.match(markdownReport(report), /Control p50\/p95/);
console.log(`latency benchmark verified (${report.rows.length} requests, ${report.settings.iterations} iterations)`);
