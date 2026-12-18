import assert from "node:assert/strict";
import {
	advancePlaybackFrame,
	commitPlaybackFrame,
	createPlaybackFrameSetter,
	playbackFrame,
	setPlaybackFrame,
} from "../../src/motion/playback-frame-store.js";
import { playheadEvents, syncPlayback } from "../../src/kernel/bind/playback.js";
import { shotIndexAtFrame } from "../../src/kernel/camera-kernel.js";

setPlaybackFrame(0);
let reactFrame = 0;
const setFrame = createPlaybackFrameSetter({
	getFrameCount: () => 20,
	setReactFrame: (frame) => { reactFrame = frame; },
});
setFrame(4);
assert.equal(playbackFrame(), 4);
assert.equal(reactFrame, 4);

advancePlaybackFrame(20, 3);
assert.equal(playbackFrame(), 7);
assert.equal(reactFrame, 4);
commitPlaybackFrame((frame) => { reactFrame = frame; });
assert.equal(reactFrame, 7);

const shots = [
	{ startFrame: 0, endFrame: 4 },
	{ startFrame: 5, endFrame: 9 },
];
assert.equal(shotIndexAtFrame(shots, 4), 0);
assert.equal(shotIndexAtFrame(shots, 5), 1);
// The store advances under a stationary React frame. An input and a paint
// can both read it, but only one can advance the session.
const live = { timeline: { fps: 24 }, playing: true };
let session = { frame: 7, playing: false, lookThroughShot: false };
const calls = [];
const call = (method, params) => {
	calls.push(method);
	if (method === "view.tick") {
		assert.equal(params.clockOnly, true);
		assert.equal(params.frame, undefined);
		return { playing: params.playing };
	}
	return { state: { ...session, lookThroughShot: params.on } };
};
for (const steps of [1, 3, 2, 12]) {
	const frame = advancePlaybackFrame(20, steps);
	session = syncPlayback(session, live, call);
	assert.deepEqual(playheadEvents(session, playbackFrame()), [{ type: "frame", frame }]);
	session = { ...session, frame };
	assert.deepEqual(playheadEvents(session, playbackFrame()), []);
}
assert.equal(reactFrame, 7);
assert.equal(session.frame, 5);
live.playing = false;
session = syncPlayback(session, live, call);
assert.equal(session.playing, false);
setFrame(12);
assert.deepEqual(playheadEvents(session, playbackFrame()), [{ type: "frame", frame: 12 }]);
live.lookThroughShot = true;
session = syncPlayback(session, live, call);
assert.equal(session.lookThroughShot, true);
assert.equal(syncPlayback(session, live, call), session);
assert.deepEqual(calls, ["view.tick", "view.tick", "view.mode"]);
console.log("playback frame store: pause sync and cut boundary checks passed");
