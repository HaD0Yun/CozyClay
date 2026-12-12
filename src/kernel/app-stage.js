// The page side of the app's native stage (native/app/src/native_stage.rs). Inside the app's window, unless
// the app was started with COZYCLAY_APP_STAGE=web: the app answers `stage.hello`, and from then on the stage under
// the page is drawn by the kernel on this machine's GPU. The page keeps its viewport session (view-wasm.js) for every
// answer it reads and stops painting; it forwards, in order, the state-changing requests it makes of the viewport module and every
// stored file it hands it, so the app's twin of the session holds the same state (the kernel is deterministic), and
// tells the app where the stage lies (`stage.show`). In a browser tab inApp() is false and nothing here runs.
import { appCall, inApp } from "./app-host.js";

let mode = "unknown"; // "unknown" (hello not answered), "native", "off"
let hello = null, scheduled = false, failed = null, shown = null;
const queue = [];
const fallbacks = new Set();

function fail(error) {
	if (mode === "off") return;
	failed = String(error?.message ?? error);
	mode = "off";
	queue.length = 0;
	if (shown) void appCall("stage.show", { view: JSON.parse(shown)[0], rect: null }, 3000).catch(() => {});
	shown = null;
	for (const fallback of fallbacks) fallback(failed);
}

/** A stopped renderer leaves the session in the page available to draw immediately. */
export function onStageFailure(fallback) {
	fallbacks.add(fallback);
	return () => fallbacks.delete(fallback);
}

/** Asks the app once whether it draws the stage; resolves true when it does. Before the answer, items are held. */
export function nativeStage() {
	if (!inApp()) return Promise.resolve(false);
	if (mode === "off") return Promise.resolve(false);
	window.__cozyclayStageFailed = fail;
	hello ??= appCall("stage.hello", null, 5000).then(answer => {
		if (mode === "off") return false;
		mode = answer && answer.on === true && !answer.error ? "native" : "off";
		if (mode === "off") queue.length = 0;
		else flush();
		return mode === "native";
	}, error => { fail(error); return false; });
	return hello;
}

/** Whether the app draws the stage (known only after `nativeStage()` resolved). */
export const nativeStageOn = () => mode === "native";

function schedule() {
	if (mode !== "native" || scheduled) return;
	scheduled = true;
	queueMicrotask(flush);
}

/** Sends what is held as one `stage.calls`, in the order the page made it. */
export function flush() {
	scheduled = false;
	if (mode !== "native" || !queue.length) return;
	const items = queue.splice(0);
	appCall("stage.calls", { items }, 15000).then(answer => {
		if (answer?.error || answer?.refused || answer?.taken !== items.length) fail(answer?.error ?? "the stage missed an update");
	}, fail);
}

/** A request text the page gave the viewport module's `call`, for the app's twin. */
export function forwardCall(text, { method = "", params } = {}) {
	if (mode === "off") return;
	// These operate on a separate math session, return a read-only result, or
	// maintain the DOM pointer lock. None changes the stage under the page.
	if (params?.view === "camera-modules" || method.startsWith("measure.") ||
		(method === "view.draw" && !Number.isFinite(params?.frame)) ||
		["view.state", "view.pick", "view.furniture", "pose.state"].includes(method) ||
		(method === "view.camera" && ["navLock", "shotLook"].includes(params?.op))) return;
	queue.push({ call: text });
	schedule();
}

function base64(bytes) {
	const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes.buffer ?? bytes, bytes.byteOffset ?? 0, bytes.byteLength ?? bytes.length);
	let text = "";
	for (let i = 0; i < view.length; i += 0x8000) text += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
	return btoa(text);
}

/** A stored file the page handed the viewport module (sh-assets.js doors), for the app's twin. */
export function forwardAsset(op, fields, bytes = null) {
	if (mode === "off") return;
	queue.push({ asset: { op, ...fields, ...(bytes ? { bytes: base64(bytes) } : {}) } });
	schedule();
}

/** The stage rectangle for session `view`: the main pane in window pixels (CSS pixels times the pixel ratio). */
export function stageRect() {
	const pane = globalThis.__cozyclay?.mainPane?.getBoundingClientRect?.();
	if (!pane) return null;
	const dpr = globalThis.devicePixelRatio || 1;
	return [pane.x * dpr, pane.y * dpr, pane.width * dpr, pane.height * dpr].map(n => Math.round(n));
}

/** Tells the app which session to show and where (sent only when it changed); what is held goes first. */
export function showStage(view, rect = stageRect()) {
	if (mode !== "native") return;
	const key = JSON.stringify([view, rect]);
	if (key === shown) return;
	shown = key;
	flush();
	appCall("stage.show", { view, rect }, 5000).then(answer => {
		if (answer?.error || (rect && !answer?.shown)) fail(answer?.error ?? "the stage is not visible");
	}, fail);
}

/**
 * The page lets the stage under it show through: the viewport canvas and the elements around it (up to the root) draw
 * no background of their own. Answers the undo.
 */
export function seeThrough(canvas) {
	const changed = [];
	for (let el = canvas; el && el.style; el = el.parentElement) {
		changed.push([el, el.style.background]);
		el.style.background = "transparent";
	}
	// One-off paints into the canvas for thumbnails and annotations must never
	// cover a later native frame. Opacity keeps the pointer target in place.
	const opacity = canvas.style.opacity;
	canvas.style.opacity = "0";
	document.documentElement.dataset.appStage = "native";
	return () => {
		for (const [el, background] of changed) el.style.background = background;
		canvas.style.opacity = opacity;
		delete document.documentElement.dataset.appStage;
	};
}

/** The app's stage: its frame times and what it took (`stage.times`); `reset` starts the times again. */
export const stageTimes = (reset = false) => appCall("stage.times", { reset });

/** What the page side knows: the mode, items held, the last failure. */
export const stageInfo = () => ({ mode, held: queue.length, failed });
