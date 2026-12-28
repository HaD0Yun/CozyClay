#!/usr/bin/env node
import assert from "node:assert/strict";
import { videoExportFileName } from "../src/shell/export-video.js";

const film = videoExportFileName({ sceneName: "Sunlit Hall" });
const shot = videoExportFileName({ sceneName: "Sunlit Hall", shotName: "Shot 2", shotIndex: 1 });
assert.equal(film, "cozyclay-sunlit-hall.mp4");
assert.equal(shot, "cozyclay-sunlit-hall-shot-2.mp4");
assert.notEqual(film, shot, "whole film and single shot have distinct names");
assert.ok(film.endsWith(".mp4") && shot.endsWith(".mp4"), "record downloads .mp4 files");

// Localized names and fallback when a shot has no title.
const koShot = videoExportFileName({ sceneName: "Scene", shotName: "샷 1", shotIndex: 0 });
assert.equal(koShot, "cozyclay-scene-샷-1.mp4");
assert.equal(videoExportFileName({ sceneName: "", shotName: "", shotIndex: 2 }), "cozyclay-scene-shot-3.mp4");

// Long titles stay short and cut on word boundaries rather than mid-word at 180 chars.
const longName = videoExportFileName({
	sceneName: "very long warehouse chase sequence with rain and neon reflections everywhere",
	shotName: "medium wide establishing opening move across the alley",
	shotIndex: 0,
});
assert.ok(longName.length <= 82, `expected short name, got ${longName.length}: ${longName}`);
assert.ok(longName.endsWith(".mp4"));
console.log("PASS Record downloads short, distinct .mp4 files named by scene and shot");
