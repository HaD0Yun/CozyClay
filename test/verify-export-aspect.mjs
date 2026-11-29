#!/usr/bin/env node
// The Export menu's aspect ratio (#1456).
//
// - Every output aspect writes a frame of that ratio for each export kind: video and depth at the
//   preset's own size, the AI video reference 1280 wide; every side is even (the H.264 encoder
//   needs it) and the ratio is the preset's within one pixel of rounding.
// - Those sizes are the exporters' own: App's shotOutput and exportRequest are run from source, and
//   the AI reference through its real dialog, and each request's size is the one stated here.
// - The choice is the stage's shotAspect: each preset survives the stage normalizer and a save and
//   load of the scene document, and the menu's choice runs stage.setFilmback over exactly the presets.

import { strict as assert } from "node:assert";
import { readFile } from "node:fs/promises";
import { SHOT_ASPECT_PRESETS } from "../src/stage-startup-defaults.js";
import { SHOT_ASPECT_RATIOS } from "../src/shot.js";
import { exportFrameSizes, exportOutput } from "../src/export-frame-size.js";
import { openAiReferenceDialog } from "../src/ai-reference-export.js";
import { blurmoveRefSize } from "../src/blurmove-ref.js";
import { readStudioFunction } from "./bus/verify-domain-modules.mjs";
import { createSceneDocument, createSceneStage, readSceneDocument, serializeSceneDocument } from "../src/scenes.js";
import { normalizeStage } from "../src/commands/stage.js";
import { STUDIO_ELEMENTS } from "../src/studio-elements.js";

let failures = 0;
const expect = (name, ok, detail = "") => {
	console.log(`${ok ? "PASS" : "FAIL"} ${name}${ok || !detail ? "" : `\n  ${detail}`}`);
	if (!ok) failures += 1;
};

const keys = Object.keys(SHOT_ASPECT_PRESETS);
for (const key of ["16:9", "9:16", "1:1", "4:3", "2.39:1"]) expect(`the common ratio ${key} is offered`, keys.includes(key));

// --- pixel size per export kind ---------------------------------------------
const expected = {
	"16:9": { video: [1920, 1080], ai: [1280, 720] },
	"2.39:1": { video: [2390, 1000], ai: [1280, 536] },
	"9:16": { video: [1080, 1920], ai: [1280, 2276] },
	"1:1": { video: [1080, 1080], ai: [1280, 1280] },
	"4:3": { video: [1440, 1080], ai: [1280, 960] },
	"12:7": { video: [1536, 896], ai: [1280, 746] },
	"fal 480P": { video: [1664, 960], ai: [1280, 738] },
};
expect("every preset has a size row in this test", keys.every(key => expected[key]), keys.filter(key => !expected[key]).join(", "));
for (const key of keys) {
	const sizes = exportFrameSizes(key), ratio = SHOT_ASPECT_RATIOS[key];
	for (const kind of ["video", "depth", "aiReference"]) {
		const { width, height } = sizes[kind];
		expect(`${key} ${kind} is ${width}x${height}, even sides`, width % 2 === 0 && height % 2 === 0 && width > 0 && height > 0);
		expect(`${key} ${kind} keeps the ratio`, Math.abs(width / ratio - height) <= 1, `${width}x${height} vs ${ratio}`);
	}
	expect(`${key} video and depth share one size`, sizes.video.width === sizes.depth.width && sizes.video.height === sizes.depth.height);
	const want = expected[key];
	if (want) {
		expect(`${key} video size`, sizes.video.width === want.video[0] && sizes.video.height === want.video[1], JSON.stringify(sizes.video));
		expect(`${key} AI reference size`, sizes.aiReference.width === want.ai[0] && sizes.aiReference.height === want.ai[1], JSON.stringify(sizes.aiReference));
	}
}
expect("an unknown key reads as 16:9", exportFrameSizes("nope").label === "16:9");

// --- the exporters' own requests ---------------------------------------------
// App's `shotOutput` line and its exportRequest, sliced from the source and run: what a request with
// no size of its own records as its output is what the recorder encodes (verify-export-recovery.mjs).
const appSource = await readFile(new URL("../src/App.jsx", import.meta.url), "utf8");
const outputLines = appSource.match(/^\tconst shotOutput = .*;$/gm) ?? [];
assert.equal(outputLines.length, 1, "App declares shotOutput once, on one line");
const outputSource = outputLines[0], requestSource = readStudioFunction("exportRequest", appSource);
const productionRequest = new Function("deps", `with (deps) { ${outputSource}\n${requestSource}\nreturn { exportRequest, shotOutput }; }`);
const appFor = (shotAspectKey) => productionRequest({
	shotAspectKey, exportOutput, SHOT_ASPECT_PRESETS, blurmoveRefSize,
	shots: [{ id: "a", name: "a", startFrame: 0, endFrame: 3 }], playbackScene: { frameCount: 4 }, characters: [], activeChar: { id: "c" }, motion: null,
	captureCurrentFraming: () => ({}), snapshotIkKeys: () => new Map(), ikStateRef: { current: null }, ikStatesRef: { current: new Map() }, rigs: {}, snapshotExportRig: (rig) => rig,
});
const sameSize = (output, want) => output?.width === want.width && output?.height === want.height;
for (const key of [...keys, "nope"]) {
	const { exportRequest, shotOutput } = appFor(key), sizes = exportFrameSizes(key);
	for (const [kind, field] of [["video", "video"], ["depth_video", "depth"]]) {
		const output = exportRequest(kind, () => {}).context.output;
		expect(`${key}: App's ${kind} request is sized as stated`, sameSize(output, sizes[field]), JSON.stringify(output));
	}
	// The AI reference from its dialog's Export, as the menu item runs it.
	let ask = null, request = null;
	openAiReferenceDialog({ shots: [{ id: "a", name: "a", startFrame: 0, endFrame: 3 }], shotOutput, recRef: { current: null }, setToast() {}, ko: (en) => en, tlFps: 24,
		setAiReferenceAsk: (value) => { ask = value; }, exportRequest, executeExportRequest: (value) => { request = value; return null; } });
	ask?.onExport("", []);
	expect(`${key}: the AI reference's request is sized as stated`, request?.kind === "ai_reference" && sameSize(request.context.output, sizes.aiReference), JSON.stringify(request?.context.output));
}
const named = appFor("9:16").exportRequest("video", () => {}, { output: { width: 736, height: 416 } }).context.output;
expect("a request that names its own size keeps it", named.width === 736 && named.height === 416, JSON.stringify(named));

// --- persistence: the one setting ---------------------------------------------
const shotAspectElement = STUDIO_ELEMENTS.find(row => row.documentPath === "shotAspect");
expect("the stage element enum lists exactly the presets", JSON.stringify([...shotAspectElement.enum].sort()) === JSON.stringify([...keys].sort()));
for (const key of keys) {
	expect(`${key} survives the stage normalizer`, normalizeStage({ shotAspect: key }).shotAspect === key && createSceneStage({ shotAspect: key }).shotAspect === key);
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
