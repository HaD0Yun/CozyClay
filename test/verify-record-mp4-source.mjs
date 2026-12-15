#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const video = await readFile(new URL("../src/shell/export-video.js", import.meta.url), "utf8");
assert.match(video, /const name = (?:fileName \?\? )?`cozyclay-\$\{slate\}\.mp4`/);
assert.doesNotMatch(video, /const name = (?:fileName \?\? )?`cozyclay-\$\{slate\}\.webm`/);
console.log("PASS Record downloads a .mp4 file");
