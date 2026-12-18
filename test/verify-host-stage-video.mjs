#!/usr/bin/env node
// The open scene as a video for a host app (src/host-stage-video.js): the
// request rules, the bridge, and the answer drawn through the stage's own AI
// video reference or its plain video export. Whatever happens to a request, the host hears exactly one report, and
// asking never changes the document, the camera or the selection.
import assert from "node:assert/strict";

const reports = [];
let push = null;
let openProject = null;
const stageVideo = { onRequest: (listener) => { push = listener; return () => { push = null; }; }, report: (status) => { reports.push(status); } };
const projectFiles = { pickForOpen: async () => null, pickForSave: async () => null, read: async () => ({ text: "{}" }), write: async () => {}, onOpen: (listener) => { openProject = listener; return () => {}; } };
globalThis.window = { cozyclayHost: { stageVideo, projectFiles } };

const { parseHostVideoRequest, runHostStageVideo, hostStageVideoBusy } = await import("../src/host-stage-video.js");
const { subscribeHostProjectOpen } = await import("../src/host-project-files.js");
const { exportOffscreenVideo } = await import("../src/offscreen-export.js");
const { aiReferenceHostPrompt } = await import("../src/ai-reference-export.js");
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
const mp4 = (text) => `data:video/mp4;base64,${Buffer.from(text).toString("base64")}`;

// A stage as App.jsx hands it over. The video it makes is a blob naming the range and size; the document, the
// user's camera and the selection are plain data, and a render parks the camera for the draw and puts it back.
function fakeStage(overrides = {}) {
	const stage = {
		document: { scenes: [{ id: "s1", shots: [{ id: "b", name: " Wide ", caption: " Jin walks in. ", startFrame: 48, endFrame: 95 }, { id: "a", name: "", startFrame: 0, endFrame: 47 }, { id: "bad", name: "Broken", startFrame: 9, endFrame: 2 }] }] },
		camera: { position: [0, 1.6, 6], yaw: 0.2 },
		selection: ["jin"],
		drawn: [],
		ready: true, busy: false, project: null, fps: 24, lastFrame: 71, size: { width: 1920, height: 1080 },
		// "reference" is drawn at the pack's own size (1280 wide), with the pack's prompt and its cast.
		async renderVideo({ as, startFrame, endFrame, width, height }) {
			const before = stage.camera;
			stage.camera = { position: [startFrame, 0, 0], yaw: 0 };
			const size = as === "reference" ? { width: 1280, height: Math.round((1280 * stage.size.height) / stage.size.width / 2) * 2 } : { width, height };
			stage.drawn.push({ as, startFrame, endFrame, ...size });
			stage.camera = before;
			const blob = new Blob([`${as}:${startFrame}-${endFrame}@${size.width}x${size.height}`], { type: "video/mp4" });
			return { blob, frameCount: endFrame - startFrame + 1, ...size, ...(as === "reference" ? { prompt: `@img1 is Jin. @vid1 ${startFrame}-${endFrame}`, images: [{ id: "jin", name: " Jin " }, { name: "Character 2" }] } : {}) };
		},
		focalAt: (frame) => (frame < 48 ? 35 : 50.04),
		...overrides,
	};
	stage.shots = overrides.shots ?? stage.document.scenes[0].shots;
	return stage;
}
async function running(options, run) {
	const unsubscribe = runHostStageVideo({ waitMs: 20_000, pollMs: 2, ...options });
	try { await run(); } finally { unsubscribe(); }
}

assert.ok(HOST_CAPABILITIES.includes("stage-video") && HOST_CAPABILITIES.includes("stage-pictures"), "the launcher advertises both capabilities");

{
	const ask = { kind: "video", id: "v-1.a_B" };
	assert.deepEqual(parseHostVideoRequest(ask), { request: { ...ask, as: "reference", of: "scene", height: 720, project: null } });
	assert.deepEqual(parseHostVideoRequest({ ...ask, as: "plain", of: "shot", shot: 1, height: 1080, project: "t-1", later: 1 }).request, { ...ask, as: "plain", of: "shot", shot: 1, height: 1080, project: "t-1" }, "unknown fields are left out");
	assert.deepEqual(parseHostVideoRequest({ ...ask, as: null, of: null, shot: null, height: null, project: null }).request, { ...ask, as: "reference", of: "scene", height: 720, project: null });
	assert.deepEqual(parseHostVideoRequest({ ...ask, shot: 3 }).request, { ...ask, as: "reference", of: "scene", height: 720, project: null }, "a shot index means nothing for the whole scene");
	const refused = [
		[null, /must be an object/], [[], /must be an object/], [{ kind: "video" }, /id is 1 to 128/], [{ ...ask, id: "a b" }, /id is 1 to 128/], [{ ...ask, id: "i".repeat(129) }, /id is 1 to 128/],
		[{ ...ask, kind: "pictures" }, /kind "video"/], [{ ...ask, as: "previs" }, /as must be/], [{ ...ask, of: "view" }, /of must be/], [{ ...ask, of: "shot" }, /names the shot/], [{ ...ask, of: "shot", shot: -1 }, /0-based/],
		[{ ...ask, of: "shot", shot: 1.5 }, /0-based/], [{ ...ask, of: "shot", shot: "1" }, /0-based/], [{ ...ask, height: 360 }, /height must be/], [{ ...ask, height: "720" }, /height must be/], [{ ...ask, project: "" }, /project must be/],
	];
	for (const [value, why] of refused) {
		const parsed = parseHostVideoRequest(value);
		assert.equal(parsed.request, undefined);
		assert.match(parsed.message, why);
	}
	assert.equal(parseHostVideoRequest({ ...ask, height: 360 }).id, ask.id, "a refusal the page can answer names its id");
	console.log("PASS a video request is checked once: defaults, known fields only, clear refusals");
}

{
	// The default: the AI video reference over the shots' span, at the pack's own size, with its prompt and cast.
	const stage = fakeStage({ lastFrame: 200 });
	const before = JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection });
	await running({ stage: () => stage }, async () => {
		push({ kind: "video", id: "ref-1", height: 480 });
		assert.deepEqual(await final("ref-1"), { id: "ref-1", state: "done", as: "reference", of: "scene", width: 1280, height: 720, fps: 24, frames: 96, seconds: 4, shots: [
			{ name: "Shot 2", focalMm: 35, seconds: 2 },
			{ name: "Wide", caption: "Jin walks in.", focalMm: 50, seconds: 2 },
		], video: mp4("reference:0-95@1280x720"), prompt: "@img1 is Jin. @vid1 0-95", images: [{ id: "jin", name: "Jin" }, { name: "Character 2" }] }, "the shots' span, not the timeline, and the height is the pack's own");
		push({ kind: "video", id: "ref-shot", of: "shot", shot: 1 });
		const one = await final("ref-shot");
		assert.deepEqual([one.as, one.shot, one.name, one.frames, one.video, one.prompt], ["reference", 1, "Wide", 48, mp4("reference:48-95@1280x720"), "@img1 is Jin. @vid1 48-95"]);
		assert.deepEqual(stage.drawn, [{ as: "reference", startFrame: 0, endFrame: 95, width: 1280, height: 720 }, { as: "reference", startFrame: 48, endFrame: 95, width: 1280, height: 720 }]);
	});
	await running({ stage: () => fakeStage({ shots: [] }) }, async () => {
		push({ kind: "video", id: "ref-no-shots" });
		assert.deepEqual(await final("ref-no-shots"), { id: "ref-no-shots", state: "failed", code: "not-ready", message: "Add at least one shot in the Studio before asking for an AI video reference." });
	});
	assert.equal(JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection }), before);
	console.log("PASS the default answer is the AI video reference with its prompt and the cast its images stand for");
}

{
	// The prompt App.jsx hands over for a reference is the pack's own prompt.txt, with times counted from the video's start.
	const shots = [{ id: "a", name: "Open", startFrame: 0, endFrame: 47, caption: "Jin waits." }, { id: "b", name: "Wide", startFrame: 48, endFrame: 95, caption: "Jin walks in." }];
	const app = { tlFps: 24, shotFramingAtFrame: () => ({ pos: { x: 0, y: 1.6, z: 5 }, yaw: 0, pitch: 0, fovDeg: 40 }), cameraSubjectsAt: () => [], filmback: { sensorId: "super35", aspectRatio: 16 / 9 }, sceneCast: null, characters: [] };
	const job = { request: { context: { shots, characters: [{ id: "jin", subject: "Jin, a lean man" }, { id: "c2" }], output: { width: 1280, height: 720 } } } };
	const whole = aiReferenceHostPrompt(app, job, { startFrame: 0, endFrame: 95 });
	assert.deepEqual(whole.images, [{ id: "jin", name: "Jin, a lean man" }, { id: "c2", name: "Character 2" }], "the images in the order of the prompt's @img tags");
	assert.match(whole.prompt, /^@img1 is Jin, a lean man\. @img2 is Character 2\./);
	assert.match(whole.prompt, /@vid1 is a badly compressed/);
	assert.match(whole.prompt, /Shot 1 \(0-2 s\)[^\n]*Jin waits\. Cut to shot 2 \(2-4 s\)[^\n]*Jin walks in\./);
	const one = aiReferenceHostPrompt(app, job, { startFrame: 48, endFrame: 95 }).prompt;
	assert.match(one, /Shot 1 \(0-2 s\)[^\n]*Jin walks in\./, "one shot's prompt starts at the video's first frame");
	assert.doesNotMatch(one, /Jin waits|Cut to/);
	console.log("PASS a reference's prompt is the pack's prompt.txt for the shots drawn, timed from the video's start");
}

{
	const stage = fakeStage();
	const before = JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection });
	await running({ stage: () => stage }, async () => {
		push({ kind: "video", id: "scene-1", as: "plain" });
		assert.deepEqual(await final("scene-1"), { id: "scene-1", state: "done", as: "plain", of: "scene", width: 1280, height: 720, fps: 24, frames: 96, seconds: 4, shots: [
			{ name: "Shot 2", focalMm: 35, seconds: 2 },
			{ name: "Wide", caption: "Jin walks in.", focalMm: 50, seconds: 2 },
		], video: mp4("plain:0-95@1280x720") }, "the whole timeline, out to the last shot, with the shots it covers in timeline order; no prompt");
		push({ kind: "video", id: "shot-1", as: "plain", of: "shot", shot: 1, height: 1080 });
		assert.deepEqual(await final("shot-1"), { id: "shot-1", state: "done", as: "plain", of: "shot", shot: 1, name: "Wide", width: 1920, height: 1080, fps: 24, frames: 48, seconds: 2, shots: [
			{ name: "Wide", caption: "Jin walks in.", focalMm: 50, seconds: 2 },
		], video: mp4("plain:48-95@1920x1080") }, "one shot's range, the shot named by its place in the timeline");
		push({ kind: "video", id: "shot-9", as: "plain", of: "shot", shot: 2 });
		assert.deepEqual(await final("shot-9"), { id: "shot-9", state: "failed", code: "invalid", message: "The scene has 2 shots; there is no shot 2." });
		assert.deepEqual(stage.drawn, [{ as: "plain", startFrame: 0, endFrame: 95, width: 1280, height: 720 }, { as: "plain", startFrame: 48, endFrame: 95, width: 1920, height: 1080 }], "each request is drawn once, through the export");
	});
	assert.equal(JSON.stringify({ document: stage.document, camera: stage.camera, selection: stage.selection }), before, "asking for a video changes neither the document, nor the camera, nor the selection");
	console.log("PASS a plain request is answered with the scene or one shot as the video export, and leaves the document, camera and selection alone");
}

{
	const stage = fakeStage({ shots: [], lastFrame: 119, size: { width: 1080, height: 1920 } });
	await running({ stage: () => stage }, async () => {
		push({ kind: "video", id: "no-shots", as: "plain", height: 480 });
		assert.deepEqual(await final("no-shots"), { id: "no-shots", state: "done", as: "plain", of: "scene", width: 270, height: 480, fps: 24, frames: 120, seconds: 5, shots: [{ name: "Shot camera", focalMm: 35, seconds: 5 }], video: mp4("plain:0-119@270x480") });
		push({ kind: "video", id: "no-shot-0", as: "plain", of: "shot", shot: 0 });
		assert.equal((await final("no-shot-0")).code, "invalid");
	});
	const wide = fakeStage({ size: { width: 2390, height: 1000 } });
	await running({ stage: () => wide }, async () => {
		push({ kind: "video", id: "wide", as: "plain", height: 1080 });
		const done = await final("wide");
		assert.deepEqual([done.width, done.height], [2582, 1080], "the width follows the delivery aspect, rounded to an even number");
	});
	console.log("PASS a plain video of a scene with no saved shot is drawn from the shot camera over the whole timeline, at the scene's own aspect");
}

{
	// The limits: 16 shots listed, 40,000,000 characters of video.
	const many = Array.from({ length: 19 }, (_, index) => ({ name: `S${index}`, startFrame: index * 10, endFrame: index * 10 + 9 }));
	await running({ stage: () => fakeStage({ shots: many }) }, async () => {
		push({ kind: "video", id: "many" });
		const done = await final("many");
		assert.equal(done.shots.length, 16);
		assert.equal(done.frames, 190);
	});
	const huge = fakeStage({ renderVideo: async ({ startFrame, endFrame, width, height }) => ({ blob: { size: 30_000_001 }, frameCount: endFrame - startFrame + 1, width, height }) });
	let encoded = 0;
	await running({ stage: () => huge, encode: async () => { encoded += 1; return "never"; } }, async () => {
		push({ kind: "video", id: "huge", as: "plain", height: 1080 });
		const failed = await final("huge");
		assert.equal(failed.code, "too-large");
		assert.match(failed.message, /30 MB/);
		assert.match(failed.message, /smaller height \(480 or 720\)/);
		push({ kind: "video", id: "huge-480", as: "plain", height: 480 });
		assert.match((await final("huge-480")).message, /Ask for one shot/);
		push({ kind: "video", id: "huge-ref" });
		const ref = await final("huge-ref");
		assert.deepEqual([ref.code, /Ask for one shot/.test(ref.message)], ["too-large", true], "a reference has one size: the way down is a shorter range");
		assert.equal(encoded, 0, "a video over the limit is never encoded");
	});
	console.log("PASS the report keeps its limits: 16 shots, and no video over 40,000,000 characters");
}

{
	// No stage, no encoder, a failed draw: each a clear failure.
	await running({ stage: () => null, waitMs: 20 }, async () => {
		push({ kind: "video", id: "no-stage" });
		assert.deepEqual(await final("no-stage"), { id: "no-stage", state: "failed", code: "not-ready", message: "No stage is open in the Studio." });
	});
	// The real export with no WebCodecs: the stage hands its error on, and the host hears "unsupported".
	const plain = fakeStage({ renderVideo: (range) => exportOffscreenVideo({ ...range, fps: 24, capture: () => new Uint8Array(range.width * range.height * 4), VideoEncoderClass: undefined }) });
	await running({ stage: () => plain }, async () => {
		push({ kind: "video", id: "no-codec" });
		assert.deepEqual(await final("no-codec"), { id: "no-codec", state: "failed", code: "unsupported", message: "This browser has no H.264 video encoder, so the Studio cannot make an MP4." });
	});
	const throwing = fakeStage({ renderVideo: async () => { throw new Error("context lost"); } });
	await running({ stage: () => throwing }, async () => {
		push({ kind: "video", id: "throwing" });
		assert.deepEqual(await final("throwing"), { id: "throwing", state: "failed", code: "not-ready", message: "context lost" });
	});
	const empty = fakeStage({ renderVideo: async () => null });
	await running({ stage: () => empty }, async () => {
		push({ kind: "video", id: "empty" });
		assert.equal((await final("empty")).message, "The stage could not be drawn.");
	});
	// A stage that arrives while the request waits is answered.
	let late = null;
	await running({ stage: () => late }, async () => {
		push({ kind: "video", id: "late" });
		await sleep(20);
		assert.equal(of("late").length, 0, "the request waits for the stage");
		late = fakeStage();
		assert.equal((await final("late")).state, "done");
	});
	console.log("PASS no stage, no encoder and a failed draw are clear failures, and a stage that is on its way is waited for");
}

{
	const exporting = fakeStage({ busy: true });
	await running({ stage: () => exporting }, async () => {
		push({ kind: "video", id: "exporting" });
		assert.deepEqual(await final("exporting"), { id: "exporting", state: "failed", code: "busy", message: "A video export or a pictures request is running in the Studio." });
		assert.deepEqual(exporting.drawn, [], "nothing is drawn while an export runs");
	});
	// An export that got there between the check and the draw.
	const raced = fakeStage({ renderVideo: async () => { throw Object.assign(new Error("An export is already running"), { hostStageBusy: true }); } });
	await running({ stage: () => raced }, async () => {
		push({ kind: "video", id: "raced" });
		assert.equal((await final("raced")).code, "busy");
	});
	let release = null;
	const slow = fakeStage();
	const draw = slow.renderVideo;
	slow.renderVideo = async (range) => { await new Promise((resolve) => { release = resolve; }); return draw(range); };
	await running({ stage: () => slow }, async () => {
		push({ kind: "video", id: "first" });
		await until(() => release, "the first draw");
		assert.equal(hostStageVideoBusy(), true, "a pictures request sees the video request running");
		push({ kind: "video", id: "second" });
		push({ kind: "video", id: "first", of: "shot", shot: 0 });
		assert.equal((await final("second")).code, "busy", "one request at a time");
		release();
		assert.equal((await final("first")).of, "scene", "a second request with a taken id is dropped");
		assert.equal(hostStageVideoBusy(), false);
		push({ kind: "video", id: "bad-height", height: 360 });
		assert.deepEqual(await final("bad-height"), { id: "bad-height", state: "failed", code: "invalid", message: "The request's height must be 480, 720 or 1080." });
		const count = reports.length;
		await quiet(async () => { push({ kind: "video" }); push("nonsense"); });
		await sleep(10);
		assert.equal(reports.length, count, "a request with no usable id is dropped");
	});
	console.log("PASS busy, invalid and repeated requests each get their one clear answer, or none");
}

{
	// A named project: answered only for it, and waited for while it opens.
	const stage = fakeStage({ project: "t-1" });
	await running({ stage: () => stage, waitMs: 30 }, async () => {
		push({ kind: "video", id: "other-project", project: "t-2" });
		assert.deepEqual(await final("other-project"), { id: "other-project", state: "failed", code: "project", message: "That project is not the one open in the Studio." });
		assert.deepEqual(stage.drawn, []);
	});
	await running({ stage: () => stage }, async () => {
		let opened = null;
		const stop = subscribeHostProjectOpen(() => new Promise((resolve) => { opened = resolve; }));
		openProject({ token: "t-2", name: "next.cclayproject" });
		push({ kind: "video", id: "opening", project: "t-2" });
		await sleep(20);
		assert.equal(of("opening").length, 0, "the request waits while the project opens");
		stage.project = "t-2";
		opened();
		assert.equal((await final("opening")).state, "done");
		stop();
	});
	console.log("PASS a request for a named project waits for it, and fails when another one is open");
}

{
	// No host bridge: nothing subscribes and nothing throws.
	const host = globalThis.window.cozyclayHost;
	globalThis.window.cozyclayHost = {};
	const unsubscribe = runHostStageVideo({ stage: () => fakeStage() });
	assert.equal(typeof unsubscribe, "function");
	unsubscribe();
	globalThis.window.cozyclayHost = host;
	console.log("PASS without the host bridge nothing changes");
}
