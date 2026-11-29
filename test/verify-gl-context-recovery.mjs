// #1428: a lost stage context pauses, waits, offers a reload when stuck, and
// reports how it ended with closed values only.
import assert from "node:assert/strict";
import { createGlRecovery, GL_RESTORE_WAIT_MS } from "../src/gl-recovery-machine.js";
import { crashTelemetrySeam, glWaitBucket, reportGlRecovery } from "../src/crash-telemetry.js";
import { sanitizeProps } from "../src/analytics.js";
import { STRICT_EVENT_KEYS } from "../src/analytics-strict.js";

function harness() {
	let clock = 0, pending = null;
	const statuses = [], reports = [], restores = [];
	const machine = createGlRecovery({
		onStatus: (status) => statuses.push(status),
		onRestored: () => restores.push(clock),
		report: (outcome, ms) => reports.push([outcome, ms]),
		now: () => clock,
		setTimer: (run, ms) => { pending = { run, at: clock + ms }; return pending; },
		clearTimer: (timer) => { if (pending === timer) pending = null; },
	});
	const advance = (ms) => { clock += ms; if (pending && clock >= pending.at) { const { run } = pending; pending = null; run(); } };
	return { machine, statuses, reports, restores, advance };
}

assert.equal(GL_RESTORE_WAIT_MS, 4000);
{
	// Restored quickly: paused, then cleared; the Canvas is rebuilt once; no reload offer.
	const h = harness();
	h.machine.lost();
	h.machine.lost(); // a second lost event while lost changes nothing
	h.advance(1500);
	h.machine.restored();
	h.advance(10_000);
	assert.deepEqual(h.statuses, ["paused", null]);
	assert.deepEqual(h.reports, [["restored", 1500]]);
	assert.deepEqual(h.restores, [1500], "one rebuild per restore");
	h.machine.restored();
	assert.equal(h.reports.length, 1, "a stray restored event without a loss reports nothing");
}
{
	// Not restored in time: the notice turns into the reload offer; Reload reports, then reloads.
	const h = harness();
	h.machine.lost();
	h.advance(GL_RESTORE_WAIT_MS);
	assert.deepEqual(h.statuses, ["paused", "stuck"]);
	let reloaded = 0;
	h.machine.reload(() => { reloaded += 1; });
	assert.equal(reloaded, 1);
	assert.deepEqual(h.reports, [["reloaded", GL_RESTORE_WAIT_MS]]);
	h.machine.left();
	assert.equal(h.reports.length, 1, "the reload's pagehide does not report a second outcome");
}
{
	// Restored late, after the reload offer: still a restore, and the offer goes away.
	const h = harness();
	h.machine.lost();
	h.advance(6000);
	h.machine.restored();
	assert.deepEqual(h.statuses, ["paused", "stuck", null]);
	assert.deepEqual(h.reports, [["restored", 6000]]);
	assert.equal(h.machine.isLost(), false);
}
{
	// The page closes while still lost.
	const h = harness();
	h.machine.lost();
	h.advance(20_000);
	h.machine.left();
	assert.deepEqual(h.reports, [["left", 20_000]]);
	h.machine.left();
	assert.equal(h.reports.length, 1);
}

// Telemetry: closed outcome and wait bucket, at most three per outcome.
assert.deepEqual([0, 999, 1000, 3999, 4000, 14_999, 15_000, NaN].map(glWaitBucket), ["lt1s", "lt1s", "1-4s", "1-4s", "4-15s", "4-15s", "gte15s", "lt1s"]);
const sent = [];
const restore = crashTelemetrySeam((event, props) => sent.push({ event, props }));
for (let i = 0; i < 5; i += 1) reportGlRecovery("restored", 1200);
reportGlRecovery("reloaded", 5000);
reportGlRecovery("crashed", 10);
reportGlRecovery(undefined, 10);
restore();
assert.deepEqual(sent, [
	...Array(3).fill({ event: "app:gl_recovery", props: { outcome: "restored", wait: "1-4s" } }),
	{ event: "app:gl_recovery", props: { outcome: "reloaded", wait: "4-15s" } },
]);
for (const { event, props } of sent) assert.deepEqual(sanitizeProps(event, { ...props, renderer: "ANGLE (NVIDIA)" }), props, "only the closed keys pass");
assert.deepEqual(sanitizeProps("app:gl_recovery", { outcome: "crashed", wait: "3s" }), {}, "open values are dropped");
assert.deepEqual(STRICT_EVENT_KEYS["app:gl_recovery"], ["outcome", "wait"]);
console.log("PASS gl context recovery: pause, reload offer after 4 s, rebuild on restore, closed outcome telemetry");
