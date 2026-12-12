// Clean pictures of the open scene for a host app (#1319). A host that shows
// the Studio in its own window (the desktop app) may expose
// `window.cozyclayHost.stagePictures` from its preload. When it does, the host
// can ask for the scene as its shot cameras see it, and the Studio answers
// with the pictures; in a plain browser the object is absent and nothing
// changes. The launcher advertises this as the "stage-pictures" capability
// (bin/host-contract.mjs).
//
// A picture is the frame the video export draws (src/stage-capture.jsx): the
// shot camera's framed view at the scene's delivery size (1920x1080 for 16:9),
// with no gizmo, no selection cage and no preview inset. It is drawn off
// screen: the viewport, the user's camera, the selection, the playhead and the
// document all stay as they are.
//
// The bridge:
//   onRequest(listener) -> unsubscribe   host -> page; a request made before a listener exists waits for one
//   report(status)      -> void          page -> host
//
// Request (unknown fields are ignored):
//   { kind: "pictures", id, of?, at?, format?, project? }
//   id        the host's name for the request, 1 to 128 of [A-Za-z0-9._-]; one request, one id
//   of        "shots" (the default): one picture per shot of the open scene, in timeline order; a scene with
//             no saved shot answers as "view" does. "view": one picture from the shot camera as it stands now
//   at        the frame of each shot that is drawn: "start" (the default), "middle" or "end"
//   format    "jpeg" (the default) or "png"; a PNG over the size limit is sent as a JPEG instead
//   project   a token from projectFiles.onOpen (src/host-project-files.js): the request is answered only
//             for that project, and waits up to 20 s for it while it is still opening
//
// Reports, each { id, state, ... }; a request gets exactly one:
//   done      { of, width, height, fps, pictures, more? }: `of` says what was drawn ("view" when the scene had
//             no shot); width and height are the size of every picture; pictures holds at most 16 of
//             { name, caption?, focalMm?, seconds?, frame?, picture? }: the shot's name, its caption when it carries one, the lens
//             in millimetres, how long the shot runs on the timeline, the timeline frame that was drawn, and
//             the picture as a PNG or JPEG data URL of at most 4,000,000 characters. A shot whose picture
//             could not be drawn within that limit comes without one. more counts the shots past the 16th
//   failed    { code, message }. code: "invalid" (the request broke the rules above), "busy" (another request
//             is being answered, or a video export or a host video request is running), "not-ready" (no stage is open, or it could
//             not be drawn), "project" (that project is not the one open)
// A page that reloads meanwhile reports nothing: the host treats a page that
// went away as failed.
import { useEffect, useRef } from "react";
import { hostProjectOpening } from "./host-project-files.js";

const ID = /^[A-Za-z0-9._-]{1,128}$/;
const SHOTS_MAX = 16;
const PICTURE_MAX_CHARS = 4_000_000;
const JPEG_QUALITY = 0.92;
const WAIT_MS = 20_000;
const POLL_MS = 250;
const OF = ["shots", "view"];
const AT = ["start", "middle", "end"];
const FORMAT = ["jpeg", "png"];

function bridge() {
	const host = globalThis.window?.cozyclayHost?.stagePictures;
	return typeof host?.onRequest === "function" && typeof host.report === "function" ? host : null;
}

/** A host request, checked once here: { request } holding only the fields above, or { message } saying why it is
 * refused, with the `id` when the page can still answer it. An optional field may also be null. */
export function parseHostPicturesRequest(value) {
	if (value === null || typeof value !== "object" || Array.isArray(value)) return { message: "A host pictures request must be an object." };
	const id = typeof value.id === "string" && ID.test(value.id) ? value.id : null;
	const refuse = (message) => ({ message, ...(id ? { id } : {}) });
	if (!id) return refuse("A host pictures id is 1 to 128 characters of A-Z, a-z, 0-9, dot, underscore or hyphen.");
	if (value.kind !== "pictures") return refuse('A host pictures request has the kind "pictures".');
	if (value.of != null && !OF.includes(value.of)) return refuse('The request\'s of must be "shots" or "view".');
	if (value.at != null && !AT.includes(value.at)) return refuse('The request\'s at must be "start", "middle" or "end".');
	if (value.format != null && !FORMAT.includes(value.format)) return refuse('The request\'s format must be "jpeg" or "png".');
	if (value.project != null && (typeof value.project !== "string" || !value.project)) return refuse("The request's project must be a host project token.");
	return { request: { kind: "pictures", id, of: value.of ?? "shots", at: value.at ?? "start", format: value.format ?? "jpeg", project: value.project ?? null } };
}

function report(status) {
	try {
		bridge()?.report(status);
	} catch (error) {
		console.warn(`cozyclay: the host app did not take a pictures report: ${error.message}`);
	}
}

/** Read-back pixels (rows bottom-up, as WebGL gives them) of `size` as a data URL in `format`, a PNG over the limit as
 * a JPEG; null when it cannot be made within the limit. */
function pixelsToDataUrl(pixels, size, format) {
	if (!pixels || typeof document === "undefined") return null;
	const canvas = document.createElement("canvas");
	canvas.width = size.width;
	canvas.height = size.height;
	const context = canvas.getContext("2d");
	const image = context.createImageData(size.width, size.height);
	const row = size.width * 4;
	for (let y = 0; y < size.height; y += 1) image.data.set(pixels.subarray((size.height - 1 - y) * row, (size.height - y) * row), y * row);
	context.putImageData(image, 0, 0);
	const png = format === "png" ? canvas.toDataURL("image/png") : null;
	if (png && png.length <= PICTURE_MAX_CHARS) return png;
	const jpeg = canvas.toDataURL("image/jpeg", JPEG_QUALITY);
	return jpeg.length <= PICTURE_MAX_CHARS ? jpeg : null;
}

const text = (value) => (typeof value === "string" ? value.trim() : "");
const whole = (value) => (Number.isFinite(Number(value)) ? Math.round(Number(value)) : null);

// The shots that can be drawn, in timeline order.
function drawable(shots) {
	return (Array.isArray(shots) ? shots : [])
		.map((shot, index) => ({ shot, index, start: whole(shot?.startFrame), end: whole(shot?.endFrame) }))
		.filter(({ start, end }) => start !== null && end !== null && end >= start)
		.sort((a, b) => a.start - b.start || a.index - b.index);
}

// One entry of the report. `draw` reads the pixels back (at once or later), or answers null.
async function entry({ name, caption, focalMm, seconds, frame }, draw, size, format, encode) {
	let picture = null;
	try {
		picture = encode(await draw(), size, format);
	} catch { /* the entry goes without its picture */ }
	const lens = Number(focalMm);
	return {
		name,
		...(text(caption) ? { caption: text(caption) } : {}),
		...(Number.isFinite(lens) && lens > 0 ? { focalMm: Math.round(lens * 10) / 10 } : {}),
		...(Number.isFinite(seconds) ? { seconds } : {}),
		...(Number.isFinite(frame) ? { frame } : {}),
		...(typeof picture === "string" && picture.startsWith("data:image/") && picture.length <= PICTURE_MAX_CHARS ? { picture } : {}),
	};
}

// The request this page is answering. Like the ids taken, it belongs to the
// page, not to one subscription.
let active = null;
const taken = new Set();

/** Whether a host pictures request is being answered: a video request waits its turn behind it (App.jsx). */
export const hostStagePicturesBusy = () => active !== null;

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
		if (now.busy) return fail("busy", "A video export is running in the Studio.");
		const size = { width: now.size.width, height: now.size.height };
		const project = now.project;
		const fps = Number(now.fps) > 0 ? Number(now.fps) : 24;
		const shots = request.of === "shots" ? drawable(now.shots) : [];
		const pictures = [];
		if (!shots.length) {
			const frame = whole(now.frame);
			const at = drawable(now.shots).find(({ start, end }) => frame !== null && frame >= start && frame <= end);
			pictures.push(await entry({ name: text(at?.shot.name) || "Shot camera", caption: at?.shot.caption, focalMm: frame === null ? null : now.focalAt(frame), frame: frame ?? undefined }, () => now.renderView(), size, request.format, encode));
		}
		for (const [count, { shot, index, start, end }] of shots.slice(0, SHOTS_MAX).entries()) {
			// Each picture is a full frame: the page gets a moment to breathe between two of them.
			if (count) await pause();
			const current = stage();
			if (!current?.ready || current.project !== project) return fail("project", "Another project was opened in the Studio while the pictures were drawn.");
			if (current.busy) return fail("busy", "A video export is running in the Studio.");
			const frame = request.at === "end" ? end : request.at === "middle" ? Math.round((start + end) / 2) : start;
			pictures.push(await entry({ name: text(shot.name) || `Shot ${index + 1}`, caption: shot.caption, focalMm: current.focalAt(frame), seconds: Math.round(((end - start + 1) / fps) * 10) / 10, frame }, () => current.renderFrame(frame), size, request.format, encode));
		}
		if (!pictures.some((made) => made.picture)) return fail("not-ready", "The stage could not be drawn.");
		finish({ state: "done", of: shots.length ? "shots" : "view", ...size, fps, pictures, ...(shots.length > SHOTS_MAX ? { more: shots.length - SHOTS_MAX } : {}) });
	} catch (error) {
		fail("not-ready", String(error?.message || error));
	}
}

/** Answers the host's requests for pictures. `stage()` is the stage as it is now, or nothing when none is open:
 * { ready (the capture rig and the shot camera are there), busy (a video export is running), project (the host's
 * token of the open project file, or null), shots, fps, frame (the playhead), size ({ width, height } of a
 * picture), renderFrame(frame) (that timeline frame as the video export draws it, read back as pixels with the
 * editor put back as it was), renderView() (the shot camera as it stands, read back), focalAt(frame) (the lens
 * there, in millimetres) }. Returns the unsubscribe function. */
export function runHostStagePictures({ stage, encode = pixelsToDataUrl, waitMs = WAIT_MS, pollMs = POLL_MS }) {
	const host = bridge();
	if (!host) return () => {};
	const unsubscribe = host.onRequest((value) => {
		const { request, message, id = request?.id } = parseHostPicturesRequest(value);
		if (!id) { console.warn(`cozyclay: ${message}`); return; }
		// One id is one request: a second one with it is dropped, whatever it holds.
		if (taken.has(id)) return;
		taken.add(id);
		if (!request) report({ id, state: "failed", code: "invalid", message });
		else if (active) report({ id, state: "failed", code: "busy", message: "Another pictures request is being answered in the Studio." });
		else void answer(request, { stage, encode, waitMs, pollMs });
	});
	return typeof unsubscribe === "function" ? unsubscribe : () => {};
}

/** The editor's side (App.jsx): `stage` is called at each request, from the latest render. */
export function useHostStagePictures(stage) {
	const latest = useRef(stage);
	useEffect(() => { latest.current = stage; });
	useEffect(() => runHostStagePictures({ stage: () => latest.current() }), []);
}
