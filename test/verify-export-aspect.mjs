#!/usr/bin/env node
// The Export menu's aspect ratio (#1456).
import { strict as assert } from "node:assert";
import { readFile } from "node:fs/promises";
import { SHOT_ASPECT_PRESETS } from "../src/stage-startup-defaults.js";
import { SHOT_ASPECT_RATIOS } from "../src/shot.js";
import { blurmoveRefSize } from "../src/blurmove-ref.js";
import { createSceneDocument, createSceneStage, readSceneDocument, serializeSceneDocument } from "../src/scenes.js";
import { STUDIO_ELEMENTS } from "../src/studio-elements.js";

let failures = 0;
const expect = (name, ok, detail = "") => {
	console.log(`${ok ? "PASS" : "FAIL"} ${name}${ok || !detail ? "" : `\n  ${detail}`}`);
	if (!ok) failures += 1;
};

const keys = Object.keys(SHOT_ASPECT_PRESETS);
for (const key of ["16:9", "9:16", "1:1", "4:3", "2.39:1"]) expect(`the common ratio ${key} is offered`, keys.includes(key));

const expected = {
	"16:9": [1920, 1080], "2.39:1": [2390, 1000], "9:16": [1080, 1920], "1:1": [1080, 1080],
	"4:3": [1440, 1080], "12:7": [1536, 896],
};
assert.deepEqual(keys, Object.keys(expected));
for (const [key, output] of Object.entries(SHOT_ASPECT_PRESETS)) {
	const { width, height } = output;
	assert.deepEqual([width, height], expected[key], key);
	assert.ok(width % 2 === 0 && height % 2 === 0);
	assert.ok(Math.abs(width / SHOT_ASPECT_RATIOS[key] - height) <= 1);
	const reference = blurmoveRefSize(width, height);
	assert.equal(reference.width, 1280);
	assert.equal(reference.height % 2, 0);
	assert.ok(Math.abs(reference.width / SHOT_ASPECT_RATIOS[key] - reference.height) <= 1);
}
// --- persistence: the one setting ---------------------------------------------
const shotAspectElement = STUDIO_ELEMENTS.find(row => row.documentPath === "shotAspect");
expect("the stage element enum lists exactly the presets", JSON.stringify([...shotAspectElement.enum].sort()) === JSON.stringify([...keys].sort()));
for (const key of keys) {
	expect(`${key} survives the stage normalizer`, createSceneStage({ shotAspect: key }).shotAspect === key);
	const document = createSceneDocument();
	document.scenes[0].stage = createSceneStage({ ...document.scenes[0].stage, shotAspect: key });
	const back = readSceneDocument(serializeSceneDocument(document)).document;
	expect(`${key} survives a save and load of the scene document`, back.scenes[0].stage.shotAspect === key);
}

// --- the menu wiring ------------------------------------------------------------
const menu = await readFile(new URL("../src/shell/MenuBar.jsx", import.meta.url), "utf8");
const choice = await readFile(new URL("../src/shell/ExportAspectChoice.jsx", import.meta.url), "utf8");
expect("the Export flyout renders the aspect choice", /<ExportFlyout[\s\S]*<ExportAspectChoice[\s\S]*<\/ExportFlyout>/.test(menu));
expect("the choice writes the stage's shotAspect through stage.setFilmback", /runStudioAction\("stage\.setFilmback", \{ shotAspect: key \}\)/.test(choice));
expect("the choice lists the presets and marks the current one", /Object\.entries\(SHOT_ASPECT_PRESETS\)/.test(choice) && /aria-checked=\{key === shotAspectKey\}/.test(choice));

assert.equal(failures, 0, `${failures} check(s) failed`);
console.log("verify-export-aspect: ok");
