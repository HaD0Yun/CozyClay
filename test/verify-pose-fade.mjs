import assert from "node:assert/strict";
import { test } from "node:test";
import { POSE_FADE_DEFAULT, POSE_FADE_STORAGE_KEY, readPoseFadeOpacity, writePoseFadeOpacity } from "../src/pose-fade.js";

function memoryStorage() {
	const map = new Map();
	return { getItem: (k) => (map.has(k) ? map.get(k) : null), setItem: (k, v) => map.set(k, String(v)) };
}

test("the chosen opacity is remembered and bad stored values fall back", () => {
	const storage = memoryStorage();
	assert.equal(readPoseFadeOpacity(storage), POSE_FADE_DEFAULT);
	writePoseFadeOpacity(0.45, storage);
	assert.equal(readPoseFadeOpacity(storage), 0.45);
	storage.setItem(POSE_FADE_STORAGE_KEY, "7");
	assert.equal(readPoseFadeOpacity(storage), 1);
	storage.setItem(POSE_FADE_STORAGE_KEY, "nope");
	assert.equal(readPoseFadeOpacity(storage), POSE_FADE_DEFAULT);
});
