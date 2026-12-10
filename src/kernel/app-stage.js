// The page side of the app's native stage (native/app/src/native_stage.rs). Only inside the app's window, and only when
// the app was started with COZYCLAY_APP_STAGE=native: the app answers `stage.hello`, and from then on the stage under
// the page is drawn by the kernel on this machine's GPU. The page keeps its viewport session (view-wasm.js) for every
// answer it reads and stops painting; it forwards, in order, every request it makes of the viewport module and every
// stored file it hands it, so the app's twin of the session holds the same state (the kernel is deterministic), and
// tells the app where the stage lies (`stage.show`). In a browser tab inApp() is false and nothing here runs.
import { appCall, inApp } from "./app-host.js";

let mode = "unknown"; // "unknown" (hello not answered), "native", "off"
let hello = null, scheduled = false, failed = null, shown = null;
const queue = [];

/** Asks the app once whether it draws the stage; resolves true when it does. Before the answer, items are held. */
export function nativeStage() {
	if (!inApp()) return Promise.resolve(false);
	hello ??= appCall("stage.hello").then(answer => {
		mode = answer && answer.on === true && !answer.error ? "native" : "off";
		if (mode === "off") queue.length = 0;
		else flush();
		return mode === "native";
	}, () => { mode = "off"; queue.length = 0; return false; });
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
	appCall("stage.calls", { items }).then(answer => { if (answer?.error) failed = answer.error; }, error => { failed = String(error?.message ?? error); });
}

/** A request text the page gave the viewport module's `call`, for the app's twin. */
export function forwardCall(text) {
	if (mode === "off") return;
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
	appCall("stage.show", { view, rect }).catch(error => { failed = String(error?.message ?? error); });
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
	document.documentElement.dataset.appStage = "native";
	return () => {
		for (const [el, background] of changed) el.style.background = background;
		delete document.documentElement.dataset.appStage;
	};
}

/** The app's stage: its frame times and what it took (`stage.times`); `reset` starts the times again. */
export const stageTimes = (reset = false) => appCall("stage.times", { reset });

/** What the page side knows: the mode, items held, the last failure. */
export const stageInfo = () => ({ mode, held: queue.length, failed });
