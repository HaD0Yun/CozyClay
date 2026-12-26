#!/usr/bin/env node
import assert from "node:assert/strict";
import { createRenderScheduler } from "../src/render-scheduler.js";

const queue = [];
let nextId = 0;
const cancelled = new Set();
const requestFrame = (callback) => {
	const id = ++nextId;
	queue.push({ id, callback });
	return id;
};
const cancelFrame = (id) => cancelled.add(id);
const flush = (timestamp) => {
	const item = queue.shift();
	assert.ok(item, "a frame was queued");
	if (!cancelled.has(item.id)) item.callback(timestamp);
};

let invalidations = 0;
const scheduler = createRenderScheduler({ invalidate: () => { invalidations += 1; }, requestFrame, cancelFrame, now: () => 0 });
assert.equal(scheduler.snapshot().idle, true, "a fresh scheduler is idle without a RAF");
scheduler.wake("mount");
scheduler.wake("layout");
assert.equal(queue.length, 1, "dirty wakeups coalesce into one RAF");
flush(0);
assert.equal(invalidations, 1, "a dirty wakeup invalidates once");
assert.equal(scheduler.snapshot().idle, true, "the scheduler returns to idle after a dirty frame");

scheduler.setActive(true, "drag");
assert.equal(queue.length, 1, "active mode starts one RAF");
flush(16);
assert.equal(invalidations, 2, "active mode invalidates its first frame");
assert.equal(queue.length, 1, "active mode owns one queued RAF");
flush(32);
assert.equal(invalidations, 3, "active mode keeps one invalidation per display frame");
const beforeRelease = scheduler.snapshot().schedulerTicks;
scheduler.setActive(false);
assert.equal(queue.length, 1, "release queues one final dirty frame");
flush(48);
assert.equal(invalidations, 4, "release presents the final frame");
assert.equal(scheduler.snapshot().schedulerTicks, beforeRelease + 1, "release does not leave an active RAF chain");
assert.equal(scheduler.snapshot().idle, true, "released scheduler becomes idle");

scheduler.setActive(true, "metrics");
scheduler.recordRender(0);
scheduler.recordRender(20);
scheduler.recordRender(40);
assert.equal(scheduler.snapshot().renders, 3, "render meter counts presentation frames");
assert.equal(scheduler.snapshot().averageFrameMs, 20, "render meter reports frame cadence");
assert.equal(scheduler.snapshot().fps, 50, "render meter reports measured FPS");
assert.equal(scheduler.snapshot().activeRenders, 3, "render meter separates active frames");
assert.equal(scheduler.snapshot().activeFps, 50, "render meter reports active FPS");
scheduler.setActive(false);
flush(60);

scheduler.dispose();
scheduler.wake("after-dispose");
assert.equal(queue.length, 0, "disposed scheduler never queues another RAF");
console.log("render scheduler checks PASS");

