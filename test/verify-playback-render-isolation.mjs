import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const app = await readFile(new URL("../src/App.jsx", import.meta.url), "utf8");
const playback = await readFile(new URL("../src/domains/playback.js", import.meta.url), "utf8");
const characters = await readFile(new URL("../src/stage-characters.jsx", import.meta.url), "utf8");

assert.match(characters, /PlaybackCharacter/);
assert.doesNotMatch(app, /followTrack\?\.\[tlFrame\]/);
assert.match(playback, /shared\.propFrameRef\.current = frame/);
assert.match(characters, /usePlaybackSnapshot\(playbackFrame\)/);
assert.match(characters, /placementAt\(entry, frame/);

// The shot camera's per-frame metrics are the viewport's (cc-view camera/stage_canvas_rigs.rs): the JS ShotRig is gone.

console.log("playback render isolation: App-level frame consumers stay out of playback ticks");
