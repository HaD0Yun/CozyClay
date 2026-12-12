#!/usr/bin/env node
// Clean pictures of the open scene for a host app (#1319,
// src/host-stage-pictures.js): the request rules, the bridge, and the answer
// drawn through the stage's own frame path. Whatever happens to a request, the
// host hears exactly one report, and asking never changes the document, the
// camera or the selection.
import assert from "node:assert/strict";

const reports = [];
let push = null;
let openProject = null;
const stagePictures = { onRequest: (listener) => { push = listener; return () => { push = null; }; }, report: (status) => { reports.push(status); } };
const projectFiles = { pickForOpen: async () => null, pickForSave: async () => null, read: async () => ({ text: "{}" }), write: async () => {}, onOpen: (listener) => { openProject = listener; return () => {}; } };
globalThis.window = { cozyclayHost: { stagePictures, projectFiles } };

const { parseHostPicturesRequest, runHostStagePictures } = await import("../src/host-stage-pictures.js");
const { subscribeHostProjectOpen } = await import("../src/host-project-files.js");
const { HOST_CAPABILITIES } = await import("../bin/host-contract.mjs");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(condition, what) {
	for (let tries = 0; tries < 1000; tries += 1) {
		if (condition()) return;
		await sleep(2);
	}
	assert.fail(`timed out waiting for ${what}`);
}
const of = (id) => reports.filter((report) => report.id === id);
const final = async (id) => { await until(() => of(id).length > 0, `the report of ${id}`); await sleep(10); assert.equal(of(id).length, 1, `${id} gets exactly one report`); return of(id)[0]; };
const quiet = async (run) => { const warn = console.warn; console.warn = () => {}; try { return await run(); } finally { console.warn = warn; } };

// A stage as App.jsx hands it over. The document, the user's camera and the selection are plain data here; a
// frame render parks the shot camera for the draw and puts it back, as the export path does.
function fakeStage(overrides = {}) {
	const stage = {
		document: { scenes: [{ id: "s1", shots: [{ id: "b", name: " Wide ", caption: " Jin walks in. ", startFrame: 48, endFrame: 95 }, { id: "a", name: "", startFrame: 0, endFrame: 47 }, { id: "bad", name: "Broken", startFrame: 9, endFrame: 2 }] }] },
		camera: { position: [0, 1.6, 6], yaw: 0.2 },
		selection: ["jin"],
		drawn: [],
		ready: true, busy: false, project: null, fps: 24, frame: 60, size: { width: 1920, height: 1080 },
		renderFrame(frame) {
			const before = stage.camera;
			stage.camera = { position: [frame, 0, 0], yaw: 0 };
			stage.drawn.push({ frame });
			stage.camera = before;
			return new Uint8Array([frame]);
		},
		renderView() { stage.drawn.push({ view: true }); return new Uint8Array([255]); },
		focalAt: (frame) => (frame < 48 ? 35 : 50.04),
		...overrides,
	};
	stage.shots = overrides.shots ?? stage.document.scenes[0].shots;
	return stage;
}
// The encoder of a test: the pixels and the format in a data URL.
const encode = (pixels, size, format) => (pixels ? `data:image/${format};base64,${pixels[0]}x${size.width}x${size.height}` : null);
async function running(options, run) {
	const unsubscribe = runHostStagePictures({ encode, waitMs: 20_000, pollMs: 2, ...options });
	try { await run(); } finally { unsubscribe(); }
}

assert.ok(HOST_CAPABILITIES.includes("stage-pictures"), "the launcher advertises the capability");

{
	const ask = { kind: "pictures", id: "p-1.a_B" };
	assert.deepEqual(parseHostPicturesRequest(ask), { request: { ...ask, of: "shots", at: "start", format: "jpeg", project: null } });
	assert.deepEqual(parseHostPicturesRequest({ ...ask, of: "view", at: "end", format: "png", project: "t-1", later: 1 }).request, { ...ask, of: "view", at: "end", format: "png", project: "t-1" }, "unknown fields are left out");
	assert.deepEqual(parseHostPicturesRequest({ ...ask, of: null, at: null, format: null, project: null }).request, { ...ask, of: "shots", at: "start", format: "jpeg", project: null });
	const refused = [
		[null, /must be an object/], [[], /must be an object/], [{ kind: "pictures" }, /id is 1 to 128/], [{ ...ask, id: "a b" }, /id is 1 to 128/], [{ ...ask, id: "i".repeat(129) }, /id is 1 to 128/],
		[{ ...ask, kind: "brief" }, /kind "pictures"/], [{ ...ask, of: "cast" }, /of must be/], [{ ...ask, at: 12 }, /at must be/], [{ ...ask, format: "webp" }, /format must be/], [{ ...ask, project: "" }, /project must be/],
	];
	for (const [value, why] of refused) {
		const parsed = parseHostPicturesRequest(value);
		assert.equal(parsed.request, undefined);
		assert.match(parsed.message, why);
	}
	assert.equal(parseHostPicturesRequest({ ...ask, of: "cast" }).id, ask.id, "a refusal the page can answer names its id");
	console.log("PASS a pictures request is checked once: defaults, known fields only, clear refusals");
}

{
	const stage = fakeStage();
	const before = JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection });
	await running({ stage: () => stage }, async () => {
		push({ kind: "pictures", id: "shots-1" });
		assert.deepEqual(await final("shots-1"), { id: "shots-1", state: "done", of: "shots", width: 1920, height: 1080, fps: 24, pictures: [
			{ name: "Shot 2", focalMm: 35, seconds: 2, frame: 0, picture: "data:image/jpeg;base64,0x1920x1080" },
			{ name: "Wide", caption: "Jin walks in.", focalMm: 50, seconds: 2, frame: 48, picture: "data:image/jpeg;base64,48x1920x1080" },
		] }, "one picture per shot in timeline order, a shot with no length left out");
		assert.deepEqual(stage.drawn, [{ frame: 0 }, { frame: 48 }], "each shot is drawn once, through the frame path");
		push({ kind: "pictures", id: "shots-2", at: "middle", format: "png" });
		assert.deepEqual((await final("shots-2")).pictures.map((made) => [made.frame, made.picture]), [[24, "data:image/png;base64,24x1920x1080"], [72, "data:image/png;base64,72x1920x1080"]]);
		push({ kind: "pictures", id: "shots-3", at: "end" });
		assert.deepEqual((await final("shots-3")).pictures.map((made) => made.frame), [47, 95]);
		stage.drawn.length = 0;
		push({ kind: "pictures", id: "view-1", of: "view" });
		assert.deepEqual(await final("view-1"), { id: "view-1", state: "done", of: "view", width: 1920, height: 1080, fps: 24, pictures: [
			{ name: "Wide", caption: "Jin walks in.", focalMm: 50, frame: 60, picture: "data:image/jpeg;base64,255x1920x1080" },
		] }, "the view is the shot camera as it stands, named after the shot under the playhead");
		assert.deepEqual(stage.drawn, [{ view: true }], "the view is drawn with no frame applied");
	});
	assert.equal(JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection }), before, "asking for pictures changes neither the document, nor the camera, nor the selection");
	console.log("PASS a request is answered with one picture per shot, or the view, and leaves the document, camera and selection alone");
}

{
	const stage = fakeStage({ shots: [], frame: 7, size: { width: 1080, height: 1920 } });
	await running({ stage: () => stage }, async () => {
		push({ kind: "pictures", id: "no-shots" });
		assert.deepEqual(await final("no-shots"), { id: "no-shots", state: "done", of: "view", width: 1080, height: 1920, fps: 24, pictures: [{ name: "Shot camera", focalMm: 35, frame: 7, picture: "data:image/jpeg;base64,255x1080x1920" }] });
	});
	console.log("PASS a scene with no saved shot answers with one picture from the shot camera, at the scene's own size");
}

{
	// The limits: 16 shots, 4,000,000 characters a picture.
	const many = Array.from({ length: 19 }, (_, index) => ({ name: `S${index}`, startFrame: index * 10, endFrame: index * 10 + 9 }));
	const stage = fakeStage({ shots: many });
	const big = (pixels, size, format) => (pixels[0] === 10 ? `data:image/${format};base64,${"A".repeat(4_000_000)}` : pixels[0] === 20 ? null : encode(pixels, size, format));
	await running({ stage: () => stage, encode: big }, async () => {
		push({ kind: "pictures", id: "many" });
		const done = await final("many");
		assert.equal(done.pictures.length, 16);
		assert.equal(done.more, 3);
		assert.deepEqual(done.pictures[1], { name: "S1", focalMm: 35, seconds: 0.4, frame: 10 }, "a picture over the limit is left out, the shot stays");
		assert.deepEqual(done.pictures[2], { name: "S2", focalMm: 35, seconds: 0.4, frame: 20 }, "a picture that could not be made is left out");
		assert.ok(done.pictures.every((made) => !made.picture || made.picture.length <= 4_000_000));
		assert.equal(done.pictures.filter((made) => made.picture).length, 14);
	});
	console.log("PASS the report keeps its limits: 16 shots, and no picture over 4,000,000 characters");
}

{
	// No stage: a clear failure, after the wait.
	await running({ stage: () => null, waitMs: 20 }, async () => {
		push({ kind: "pictures", id: "no-stage" });
		assert.deepEqual(await final("no-stage"), { id: "no-stage", state: "failed", code: "not-ready", message: "No stage is open in the Studio." });
	});
	const blank = fakeStage({ renderFrame: () => null, renderView: () => null });
	await running({ stage: () => blank }, async () => {
		push({ kind: "pictures", id: "blank" });
		assert.deepEqual(await final("blank"), { id: "blank", state: "failed", code: "not-ready", message: "The stage could not be drawn." });
	});
	const throwing = fakeStage({ shots: [], renderView: () => { throw new Error("context lost"); } });
	await running({ stage: () => throwing }, async () => {
		push({ kind: "pictures", id: "throwing" });
		assert.equal((await final("throwing")).code, "not-ready");
	});
	// A stage that arrives while the request waits is answered.
	let late = null;
	await running({ stage: () => late }, async () => {
		push({ kind: "pictures", id: "late", of: "view" });
		await sleep(20);
		assert.equal(of("late").length, 0, "the request waits for the stage");
		late = fakeStage();
		assert.equal((await final("late")).state, "done");
	});
	console.log("PASS no stage is a clear failure, and a stage that is on its way is waited for");
}

{
	const exporting = fakeStage({ busy: true });
	await running({ stage: () => exporting }, async () => {
		push({ kind: "pictures", id: "exporting" });
		assert.deepEqual(await final("exporting"), { id: "exporting", state: "failed", code: "busy", message: "A video export is running in the Studio." });
		assert.deepEqual(exporting.drawn, [], "nothing is drawn while an export runs");
	});
	const stage = fakeStage();
	await running({ stage: () => stage }, async () => {
		push({ kind: "pictures", id: "first" });
		push({ kind: "pictures", id: "second" });
		push({ kind: "pictures", id: "first", of: "view" });
		assert.equal((await final("second")).code, "busy", "one request at a time");
		assert.equal((await final("first")).of, "shots", "a second request with a taken id is dropped");
		push({ kind: "pictures", id: "bad-of", of: "cast" });
		assert.deepEqual(await final("bad-of"), { id: "bad-of", state: "failed", code: "invalid", message: 'The request\'s of must be "shots" or "view".' });
		const count = reports.length;
		await quiet(async () => { push({ kind: "pictures" }); push("nonsense"); });
		await sleep(10);
		assert.equal(reports.length, count, "a request with no usable id is dropped");
	});
	console.log("PASS busy, invalid and repeated requests each get their one clear answer, or none");
}

{
	// A named project: answered only for it, and waited for while it opens.
	const stage = fakeStage({ project: "t-1" });
	await running({ stage: () => stage, waitMs: 30 }, async () => {
		push({ kind: "pictures", id: "other-project", project: "t-2" });
		assert.deepEqual(await final("other-project"), { id: "other-project", state: "failed", code: "project", message: "That project is not the one open in the Studio." });
		assert.deepEqual(stage.drawn, []);
	});
	await running({ stage: () => stage }, async () => {
		let opened = null;
		const stop = subscribeHostProjectOpen(() => new Promise((resolve) => { opened = resolve; }));
		openProject({ token: "t-2", name: "next.cclayproject" });
		push({ kind: "pictures", id: "opening", project: "t-2", of: "view" });
		await sleep(20);
		assert.equal(of("opening").length, 0, "the request waits while the project opens");
		stage.project = "t-2";
		opened();
		assert.equal((await final("opening")).state, "done");
		stop();
	});
	// The project changes between two pictures: what is drawn next would not be the project asked for.
	const swapping = fakeStage({ project: "t-1" });
	swapping.renderFrame = (frame) => { swapping.project = "t-9"; return new Uint8Array([frame]); };
	await running({ stage: () => swapping }, async () => {
		push({ kind: "pictures", id: "swapped", project: "t-1" });
		assert.deepEqual(await final("swapped"), { id: "swapped", state: "failed", code: "project", message: "Another project was opened in the Studio while the pictures were drawn." });
	});
	console.log("PASS a request for a named project waits for it, and fails when another one is open");
}

{
	// No host bridge: nothing subscribes and nothing throws.
	const host = globalThis.window.cozyclayHost;
	globalThis.window.cozyclayHost = {};
	const unsubscribe = runHostStagePictures({ stage: () => fakeStage() });
	assert.equal(typeof unsubscribe, "function");
	unsubscribe();
	globalThis.window.cozyclayHost = host;
	console.log("PASS without the host bridge nothing changes");
}
