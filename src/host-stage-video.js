// The open scene as a video for a host app, beside its pictures
// (src/host-stage-pictures.js). A host that shows the Studio in its own window
// (the desktop app) may expose `window.cozyclayHost.stageVideo` from its
// preload. When it does, the host can ask for the scene's camera movement and
// blocking as an MP4, to hand on as a motion reference; in a plain browser the
// object is absent and nothing changes. The launcher advertises this as the
// "stage-video" capability (bin/host-contract.mjs).
//
// By default the video is the Export menu's "AI video reference"
// (src/ai-reference-export.js): the shot cameras' view, cut by cut, under the
// blurmove treatment (src/blurmove-ref.js) at that export's own size, with the
// text its prompt.txt carries. A model copies whatever its reference shows, so
// the plain previs is only sent when asked for: that one is what the user's
// video export draws (src/offscreen-export.js). Both have no gizmo, no
// selection cage and no preview inset. They are drawn off screen and nothing of
// the export shows: no export panel, no zip, no download, no export telemetry.
// The viewport, the user's camera, the selection, the playhead and the
// document all stay as they are.
//
// The bridge:
//   onRequest(listener) -> unsubscribe   host -> page; a request made before a listener exists waits for one
//   report(status)      -> void          page -> host
//
// Request (unknown fields are ignored):
//   { kind: "video", id, as?, of?, shot?, height?, project? }
//   id        the host's name for the request, 1 to 128 of [A-Za-z0-9._-]; one request, one id
//   as        "reference" (the default): the AI video reference, over the span of the shots, at its own size
//             (BLURMOVE.baseWidth wide at the scene's aspect; height is ignored). "plain": the video export
//   of        "scene" (the default): with "plain", the whole timeline as the shot cameras see it, cut by cut, and a
//             scene with no saved shot is drawn from the shot camera as it stands; with "reference", the shots'
//             span, and a scene needs a shot. "shot": one shot's frame range
//   shot      with of "shot": the shot's 0-based index in timeline order (required then)
//   height    with "plain": 480, 720 (the default) or 1080 pixels; the width follows the scene's delivery aspect
//   project   a token from projectFiles.onOpen (src/host-project-files.js): the request is answered only
//             for that project, and waits up to 20 s for it while it is still opening
//
// Reports, each { id, state, ... }; a request gets exactly one:
//   done      { as, of, shot?, name?, width, height, fps, frames, seconds, shots, video, prompt?, images? }: `shot` and `name` say which
//             shot was drawn when of is "shot"; frames and seconds are the video's length; shots lists at most 16
//             of the shots it covers, in timeline order, as { name, caption?, focalMm?, seconds }; video is the
//             MP4 as a data:video/mp4;base64 URL of at most 40,000,000 characters. With "reference" only: prompt is
//             the text the pack's prompt.txt carries for these shots (@vid1 is the video, times from its first
//             frame; no setting line, which the Export menu's dialog asks the operator for), and images lists the
//             cast its @img1, @img2... stand for, in that order, as { id, name }
//   failed    { code, message }. code: "invalid" (the request broke the rules above, or names a shot the scene
//             does not have), "busy" (another request is being answered, or a video export or a pictures request
//             is running), "not-ready" (no stage is open, it could not be drawn, or a reference was asked of a
//             scene with no shot), "project" (that project is
//             not the one open), "unsupported" (this browser has no H.264 encoder), "too-large" (the MP4 is over
//             the limit)
// A page that reloads meanwhile reports nothing: the host treats a page that
// went away as failed.
import { useEffect, useRef } from "react";
import { hostProjectOpening } from "./host-project-files.js";

const ID = /^[A-Za-z0-9._-]{1,128}$/;
const SHOTS_MAX = 16;
const VIDEO_MAX_CHARS = 40_000_000;
const PREFIX = "data:video/mp4;base64,";
const WAIT_MS = 20_000;
const POLL_MS = 250;
const AS = ["reference", "plain"];
const OF = ["scene", "shot"];
const HEIGHTS = [480, 720, 1080];

function bridge() {
	const host = globalThis.window?.cozyclayHost?.stageVideo;
	return typeof host?.onRequest === "function" && typeof host.report === "function" ? host : null;
}

/** A host request, checked once here: { request } holding only the fields above, or { message } saying why it is
 * refused, with the `id` when the page can still answer it. An optional field may also be null. */
export function parseHostVideoRequest(value) {
	if (value === null || typeof value !== "object" || Array.isArray(value)) return { message: "A host video request must be an object." };
	const id = typeof value.id === "string" && ID.test(value.id) ? value.id : null;
	const refuse = (message) => ({ message, ...(id ? { id } : {}) });
	if (!id) return refuse("A host video id is 1 to 128 characters of A-Z, a-z, 0-9, dot, underscore or hyphen.");
	if (value.kind !== "video") return refuse('A host video request has the kind "video".');
	if (value.as != null && !AS.includes(value.as)) return refuse('The request\'s as must be "reference" or "plain".');
	if (value.of != null && !OF.includes(value.of)) return refuse('The request\'s of must be "scene" or "shot".');
	const of = value.of ?? "scene";
	if (value.shot != null && !(Number.isInteger(value.shot) && value.shot >= 0)) return refuse("The request's shot must be a 0-based shot index.");
	if (of === "shot" && value.shot == null) return refuse('A request with of "shot" names the shot by its index.');
	if (value.height != null && !HEIGHTS.includes(value.height)) return refuse("The request's height must be 480, 720 or 1080.");
	if (value.project != null && (typeof value.project !== "string" || !value.project)) return refuse("The request's project must be a host project token.");
	return { request: { kind: "video", id, as: value.as ?? "reference", of, ...(of === "shot" ? { shot: value.shot } : {}), height: value.height ?? 720, project: value.project ?? null } };
}

function report(status) {
	try {
		bridge()?.report(status);
	} catch (error) {
		console.warn(`cozyclay: the host app did not take a video report: ${error.message}`);
	}
}

/** The length of the data URL of `bytes` bytes. */
const dataUrlLength = (bytes) => PREFIX.length + 4 * Math.ceil(bytes / 3);

/** An MP4 blob as a data URL. */
async function blobToDataUrl(blob) {
	const bytes = new Uint8Array(await blob.arrayBuffer());
	let binary = "";
	for (let at = 0; at < bytes.length; at += 0x8000) binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
	return PREFIX + btoa(binary);
}

const text = (value) => (typeof value === "string" ? value.trim() : "");
const whole = (value) => (Number.isFinite(Number(value)) ? Math.round(Number(value)) : null);
const tenths = (frames, fps) => Math.round((frames / fps) * 10) / 10;

// The shots that can be drawn, in timeline order.
function drawable(shots) {
	return (Array.isArray(shots) ? shots : [])
		.map((shot, index) => ({ shot, index, start: whole(shot?.startFrame), end: whole(shot?.endFrame) }))
		.filter(({ start, end }) => start !== null && end !== null && end >= start)
		.sort((a, b) => a.start - b.start || a.index - b.index);
}

function entry({ name, caption, focalMm, seconds }) {
	const lens = Number(focalMm);
	return {
		name,
		...(text(caption) ? { caption: text(caption) } : {}),
		...(Number.isFinite(lens) && lens > 0 ? { focalMm: Math.round(lens * 10) / 10 } : {}),
		seconds,
	};
}

// The request this page is answering. Like the ids taken, it belongs to the
// page, not to one subscription.
let active = null;
const taken = new Set();

/** Whether a host video request is being answered: a pictures request waits its turn behind it (App.jsx). */
export const hostStageVideoBusy = () => active !== null;

async function answer(request, { stage, encode, waitMs, pollMs }) {
	active = request.id;
	const finish = (status) => {
		if (active !== request.id) return;
		active = null;
		report({ id: request.id, ...status });
	};
	const fail = (code, message) => finish({ state: "failed", code, message });
	const pause = (ms = 0) => new Promise((resolve) => setTimeout(resolve, ms));
	try {
		// A host asks as soon as the page loads, while the stage and the project it just asked for are still on their way.
		const deadline = Date.now() + waitMs;
		let now = null;
		while (true) {
			now = stage();
			const here = !hostProjectOpening() && (!request.project || now?.project === request.project);
			if (now?.ready && here) break;
			if (Date.now() >= deadline) {
				if (request.project && now?.ready) return fail("project", "That project is not the one open in the Studio.");
				return fail("not-ready", "No stage is open in the Studio.");
			}
			await pause(pollMs);
		}
		if (now.busy) return fail("busy", "A video export or a pictures request is running in the Studio.");
		const fps = Number(now.fps) > 0 ? Number(now.fps) : 24;
		const shots = drawable(now.shots);
		const reference = request.as === "reference";
		if (reference && !shots.length) return fail("not-ready", "Add at least one shot in the Studio before asking for an AI video reference.");
		let range;
		let covered;
		if (request.of === "shot") {
			const target = shots[request.shot];
			if (!target) return fail("invalid", `The scene has ${shots.length} shot${shots.length === 1 ? "" : "s"}; there is no shot ${request.shot}.`);
			range = { start: target.start, end: target.end };
			covered = [target];
		} else {
			range = reference ? { start: shots[0].start, end: Math.max(...shots.map(({ end }) => end)) }
				: { start: 0, end: Math.max(0, whole(now.lastFrame) ?? 0, ...shots.map(({ end }) => end)) };
			covered = shots.filter(({ start, end }) => end >= range.start && start <= range.end);
		}
		const height = request.height;
		const width = Math.max(2, Math.round((height * now.size.width) / now.size.height / 2) * 2);
		const listed = covered.length
			? covered.slice(0, SHOTS_MAX).map(({ shot, index, start, end }) => entry({ name: text(shot.name) || `Shot ${index + 1}`, caption: shot.caption, focalMm: now.focalAt(start), seconds: tenths(end - start + 1, fps) }))
			: [entry({ name: "Shot camera", focalMm: now.focalAt(range.start), seconds: tenths(range.end - range.start + 1, fps) })];
		let made;
		try {
			made = await now.renderVideo({ as: request.as, startFrame: range.start, endFrame: range.end, width, height });
		} catch (error) {
			if (error?.exportFailureCode === "unsupported_codec") return fail("unsupported", "This browser has no H.264 video encoder, so the Studio cannot make an MP4.");
			if (error?.hostStageBusy) return fail("busy", "A video export or a pictures request is running in the Studio.");
			throw error;
		}
		if (!made?.blob) return fail("not-ready", "The stage could not be drawn.");
		const length = dataUrlLength(made.blob.size);
		if (length > VIDEO_MAX_CHARS) {
			const smaller = reference ? [] : HEIGHTS.filter((each) => each < height);
			const megabytes = Math.round((made.blob.size / 1_000_000) * 10) / 10;
			return fail("too-large", `The video is ${megabytes} MB (${length} characters as a data URL), over the limit of ${VIDEO_MAX_CHARS}. ${smaller.length ? `Ask with a smaller height (${smaller.join(" or ")})` : "Ask for one shot"} or a shorter range.`);
		}
		const video = await encode(made.blob);
		if (typeof video !== "string" || !video.startsWith(PREFIX) || video.length > VIDEO_MAX_CHARS) return fail("not-ready", "The video could not be encoded.");
		const target = request.of === "shot" ? covered[0] : null;
		const frames = whole(made.frameCount) ?? range.end - range.start + 1;
		finish({
			state: "done", as: request.as, of: request.of,
			...(target ? { shot: request.shot, name: listed[0].name } : {}),
			width: made.width ?? width, height: made.height ?? height, fps, frames, seconds: tenths(frames, fps),
			shots: listed, video,
			...(reference && typeof made.prompt === "string" && made.prompt.trim() ? { prompt: made.prompt } : {}),
			...(reference ? { images: (Array.isArray(made.images) ? made.images : []).map((image) => ({ ...(text(image?.id) ? { id: text(image.id) } : {}), name: text(image?.name) })) } : {}),
		});
	} catch (error) {
		fail("not-ready", String(error?.message || error));
	}
}

/** Answers the host's requests for a video. `stage()` is the stage as it is now, or nothing when none is open:
 * { ready (the capture rig and the shot camera are there), busy (a video export or a host pictures request is
 * running), project (the host's token of the open project file, or null), shots, fps (the export's), lastFrame (the
 * last frame the video export records), size ({ width, height } of the delivery frame), focalAt(frame) (the lens
 * there, in millimetres), renderVideo({ as, startFrame, endFrame, width, height }) (that inclusive range as the AI video reference at its
 * own size, or as the video export at width x height, off screen and quiet: { blob, frameCount, width, height,
 * prompt?, images? }; an error with exportFailureCode
 * "unsupported_codec" when there is no encoder, or hostStageBusy when an export got there first) }. Returns the
 * unsubscribe function. */
export function runHostStageVideo({ stage, encode = blobToDataUrl, waitMs = WAIT_MS, pollMs = POLL_MS }) {
	const host = bridge();
	if (!host) return () => {};
	const unsubscribe = host.onRequest((value) => {
		const { request, message, id = request?.id } = parseHostVideoRequest(value);
		if (!id) { console.warn(`cozyclay: ${message}`); return; }
		// One id is one request: a second one with it is dropped, whatever it holds.
		if (taken.has(id)) return;
		taken.add(id);
		if (!request) report({ id, state: "failed", code: "invalid", message });
		else if (active) report({ id, state: "failed", code: "busy", message: "Another video request is being answered in the Studio." });
		else void answer(request, { stage, encode, waitMs, pollMs });
	});
	return typeof unsubscribe === "function" ? unsubscribe : () => {};
}

/** The editor's side (App.jsx): `stage` is called at each request, from the latest render. */
export function useHostStageVideo(stage) {
	const latest = useRef(stage);
	useEffect(() => { latest.current = stage; });
	useEffect(() => runHostStageVideo({ stage: () => latest.current() }), []);
}
