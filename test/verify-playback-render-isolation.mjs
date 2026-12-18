import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const app = await readFile(new URL("../src/App.jsx", import.meta.url), "utf8");
const playback = await readFile(new URL("../src/domains/playback.js", import.meta.url), "utf8");

assert.doesNotMatch(app, /followTrack\?\.\[tlFrame\]/);
assert.match(playback, /shared\.propFrameRef\.current = frame/);

console.log("playback render isolation: App-level frame consumers stay out of playback ticks");
