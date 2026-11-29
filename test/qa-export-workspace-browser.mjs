#!/usr/bin/env node
// Browser QA for the optional export folder: the Export page in Preferences and
// the real save path of src/export-workspace.js (remembered handle, permission
// check, numbered names, bytes on disk). The system folder picker is replaced by
// a folder in the page's origin private file system, so no dialog is needed.
// Start Vite separately, then:
//   QA_URL=http://127.0.0.1:5181/app/ CDP_PORT=9333 QA_OUT=/tmp/qa node tools/qa-browser.mjs -- node test/qa-export-workspace-browser.mjs
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { SCENES_STORAGE_KEY } from "../src/scenes.js";

const port = Number(process.env.CDP_PORT || 9222);
const origin = new URL(process.env.QA_URL || "http://127.0.0.1:5181/app/").origin;
const outDir = process.env.QA_OUT || "/tmp/cozyclay-export-workspace-qa";
const downloadDir = join(outDir, "downloads");
const FOLDER = "qa-export";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

rmSync(downloadDir, { recursive: true, force: true });
mkdirSync(downloadDir, { recursive: true });

// ---- DevTools connection --------------------------------------------------

const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`no page target on DevTools port ${port}`);
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.onopen = resolve;
	ws.onerror = reject;
});

let nextId = 0;
const replies = new Map();
const listeners = new Set();
const pageErrors = [];
ws.onmessage = ({ data }) => {
	const message = JSON.parse(data);
	if (message.id && replies.has(message.id)) {
		const { resolve, reject } = replies.get(message.id);
		replies.delete(message.id);
		if (message.error) reject(new Error(`${message.error.message} (${message.error.code})`));
		else resolve(message.result);
		return;
	}
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params.exceptionDetails;
		pageErrors.push(details.exception?.description || details.text);
	}
	for (const listener of [...listeners]) listener(message);
};

function send(method, params = {}) {
	return new Promise((resolve, reject) => {
		nextId += 1;
		replies.set(nextId, { resolve, reject });
		ws.send(JSON.stringify({ id: nextId, method, params }));
	});
}

// Registered before the action that causes the event, so it cannot be missed.
function nextEvent(methods, accept = () => true, ms = 60000) {
	return new Promise((resolve, reject) => {
		const listener = (message) => {
			if (!methods.includes(message.method) || !accept(message.params)) return;
			clearTimeout(timer);
			listeners.delete(listener);
			resolve(message.params);
		};
		const timer = setTimeout(() => {
			listeners.delete(listener);
			reject(new Error(`no ${methods.join(" or ")} event within ${ms} ms`));
		}, ms);
		listeners.add(listener);
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
	if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
	return result.result?.value;
}

async function poll(expression, ms) {
	const deadline = Date.now() + ms;
	while (Date.now() < deadline) {
		try {
			if (await evaluate(expression)) return true;
		} catch { /* page between documents */ }
		await sleep(150);
	}
	return false;
}

async function waitFor(expression, label, ms = 20000) {
	if (!await poll(expression, ms)) throw new Error(`timed out waiting for ${label}`);
}

// ---- reporting ------------------------------------------------------------

let failures = 0;
function check(name, ok, detail) {
	if (ok) {
		console.log(`PASS ${name}`);
		return;
	}
	failures += 1;
	console.log(detail === undefined ? `FAIL ${name}` : `FAIL ${name} - ${typeof detail === "string" ? detail : JSON.stringify(detail)}`);
}

async function screenshot(file) {
	const { data } = await send("Page.captureScreenshot", { format: "png" });
	const path = join(outDir, file);
	writeFileSync(path, Buffer.from(data, "base64"));
	console.log(`SCREENSHOT ${path}`);
}

// ---- page controls --------------------------------------------------------

const byTestId = (id) => `document.querySelector('[data-testid="${id}"]')`;
const exportNavItem = "[...document.querySelectorAll('[data-testid=preferences-nav-item]')].find((item) => item.textContent.trim() === 'Export')";
const folderName = `(${byTestId("preferences-export-folder-name")}?.textContent || '').trim()`;
const accessWarning = `!!${byTestId("preferences-export-folder")}?.querySelector('[role=status]')`;
const STUDIO_READY = "!!window.__cozyclay?.rigA && !!document.querySelector('.v2-topbar')";

async function click(expression, label) {
	const point = await evaluate(`(() => {
		const el = ${expression};
		if (!el) return null;
		const r = el.getBoundingClientRect();
		return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
	})()`);
	if (!point) throw new Error(`missing control: ${label}`);
	for (const type of ["mousePressed", "mouseReleased"]) {
		await send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
	}
}

async function openPreferences() {
	await click(byTestId("menu-edit"), "Edit menu");
	await waitFor("!!document.querySelector('.menubar-menu[data-menu=edit]')", "the Edit menu");
	await click(byTestId("menu-preferences"), "Preferences item");
	await waitFor("!!document.querySelector('.v2-preferences__dialog')", "the Preferences dialog");
	await click(exportNavItem, "Export page");
	await waitFor(`(${exportNavItem})?.getAttribute('aria-current') === 'page' && !!${byTestId("settings-export-folder-choose")}`, "the Export page");
}

async function closePreferences() {
	for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
	await waitFor("!document.querySelector('.v2-preferences__dialog')", "Preferences to close");
}

async function exportFromMenu(itemId) {
	await click(byTestId("menu-file"), "File menu");
	await waitFor("!!document.getElementById('export-menu-trigger')", "the Export trigger");
	// Alt shows the extra formats.
	await evaluate("document.getElementById('export-menu-trigger').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, altKey: true })), true");
	await waitFor("!!document.querySelector('.export-menu')", "the export menu");
	await click(byTestId(itemId), itemId);
}

async function waitForExport() {
	const phase = `${byTestId("export-status")}?.dataset.phase`;
	// A fast export may finish before any working phase is seen; that is fine.
	await poll(`['preparing', 'encoding', 'finalizing'].includes(${phase})`, 15000);
	await waitFor(`${phase} === 'completed'`, "the export to complete", 90000);
}

const listFolder = () => evaluate(`(async () => {
	const root = await navigator.storage.getDirectory();
	const folder = await root.getDirectoryHandle(${JSON.stringify(FOLDER)}, { create: true });
	const files = [];
	for await (const [name, handle] of folder.entries()) {
		if (handle.kind !== 'file') continue;
		const file = await handle.getFile();
		const head = new Uint8Array(await file.slice(0, 2).arrayBuffer());
		files.push({ name, size: file.size, head: String.fromCharCode(...head) });
	}
	return files.sort((a, b) => a.name.localeCompare(b.name));
})()`);
const zipCount = `(async () => { const root = await navigator.storage.getDirectory(); const folder = await root.getDirectoryHandle(${JSON.stringify(FOLDER)}, { create: true }); let count = 0; for await (const name of folder.keys()) if (name.endsWith('.zip')) count += 1; return count; })()`;
const downloads = () => readdirSync(downloadDir);

// ---- page setup -----------------------------------------------------------

const camera = (id, frame, x, z) => ({ id, frame, framing: { pos: { x, y: 1.6, z }, yaw: 0, pitch: -0.08, fovDeg: 45 } });
const sceneDocument = {
	version: 4,
	activeSceneId: "qa-export-scene",
	scenes: [{
		id: "qa-export-scene",
		name: "QA EXPORT",
		objects: [],
		shotDocument: {
			version: 4,
			frameCount: 24,
			waypoints: [],
			shots: [{ id: "qa-shot", name: "QA SHOT", startFrame: 0, endFrame: 23, camera: { mode: "keys" }, cameraKeys: [camera("k0", 0, 0, 5), camera("k23", 23, 1.5, 3)] }],
		},
		stage: { characters: [{ id: "char-a", model: "y-bot-tpose", x: 0, z: 0, rot: 0, hidden: false, pose: null, subject: "a person" }], hasCharSheet: false, shotAspect: "16:9" },
	}],
};

// The picker hands back an OPFS folder: real File System Access handles, no dialog.
const PICKER_STUB = `window.showDirectoryPicker = async () => (await navigator.storage.getDirectory()).getDirectoryHandle(${JSON.stringify(FOLDER)}, { create: true });`;

// queryPermission answers a page-held value, so the re-allow flow can be shown.
const PERMISSION_PATCH = `(() => {
	const proto = window.FileSystemDirectoryHandle?.prototype;
	if (!proto) return "no FileSystemDirectoryHandle";
	try {
		window.__qaPermission = "prompt";
		Object.defineProperty(proto, "queryPermission", { configurable: true, writable: true, value: async () => window.__qaPermission });
		Object.defineProperty(proto, "requestPermission", { configurable: true, writable: true, value: async () => { window.__qaPermission = "granted"; return "granted"; } });
		return "";
	} catch (error) {
		return String(error?.message || error);
	}
})()`;

async function loadStudio(navigate) {
	await navigate();
	await waitFor(STUDIO_READY, "the Studio", 60000);
}

try {
	await send("Runtime.enable");
	await send("Page.enable");
	await send("Network.enable");
	await send("Browser.setDownloadBehavior", { behavior: "allowAndName", downloadPath: downloadDir, eventsEnabled: true });
	await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 960, deviceScaleFactor: 1, mobile: false });
	await send("Page.addScriptToEvaluateOnNewDocument", { source: PICKER_STUB });

	await send("Page.navigate", { url: `${origin}/favicon.ico` });
	await waitFor("document.readyState === 'complete'", "the favicon page");
	await evaluate(`(async () => {
		localStorage.setItem("cozyclay.locale", "en");
		localStorage.setItem("cozyclay.project-session.v1", JSON.stringify({ name: "QA", updatedAt: Date.now() }));
		localStorage.setItem(${JSON.stringify(SCENES_STORAGE_KEY)}, ${JSON.stringify(JSON.stringify(sceneDocument))});
		const root = await navigator.storage.getDirectory();
		try { await root.removeEntry(${JSON.stringify(FOLDER)}, { recursive: true }); } catch { /* nothing left over */ }
		return true;
	})()`);
	await loadStudio(() => send("Page.navigate", { url: `${origin}/app/` }));

	// 1. A fresh profile saves to the browser's downloads.
	await openPreferences();
	const before = await evaluate(folderName);
	check("a fresh profile shows Browser downloads", before === "Browser downloads", before);
	await screenshot("preferences-export-before.png");

	// 2. Choosing a folder remembers it with access.
	await click(byTestId("settings-export-folder-choose"), "Choose folder");
	await poll(`${folderName} === ${JSON.stringify(FOLDER)}`, 10000);
	const chosen = await evaluate(folderName);
	check("choosing a folder shows its name", chosen === FOLDER, chosen);
	check("a chosen folder needs no re-allow", !await evaluate(accessWarning));
	await screenshot("preferences-export-after.png");
	await closePreferences();

	// 3. After a reload the folder is still remembered; demoted access can be re-allowed.
	await loadStudio(() => send("Page.reload"));
	const patchProblem = await evaluate(PERMISSION_PATCH);
	await openPreferences();
	const reloaded = await evaluate(folderName);
	check("the folder survives a reload", reloaded === FOLDER, reloaded);
	if (patchProblem) {
		console.log(`SKIP demoted-permission UI: ${patchProblem}`);
	} else {
		check("demoted access shows a warning", await evaluate(accessWarning));
		check("demoted access offers Allow", await evaluate(`!!${byTestId("settings-export-folder-allow")}`));
		await screenshot("preferences-export-reallow.png");
		await click(byTestId("settings-export-folder-allow"), "Allow");
		await poll(`!${accessWarning}`, 10000);
		check("Allow removes the warning", !await evaluate(accessWarning));
		const permission = await evaluate("window.__qaPermission");
		check("Allow asks the browser for access", permission === "granted", permission);
	}
	await screenshot("preferences-export-after-reload.png");
	await closePreferences();

	// 4. A keyframe pack goes into the folder, not to downloads.
	await exportFromMenu("export-keyframe-pack");
	await waitForExport();
	await poll(`${zipCount}.then((count) => count >= 1)`, 20000);
	const firstFiles = await listFolder();
	const firstZip = firstFiles.find((file) => file.name.endsWith(".zip"));
	check("a keyframe pack is written into the folder", !!firstZip, firstFiles);
	check("the written pack is a non-empty zip", firstZip?.size > 0 && firstZip?.head === "PK", firstZip);
	check("nothing went to downloads", downloads().length === 0, downloads());

	// 5. A second pack gets a numbered name beside the first.
	await exportFromMenu("export-keyframe-pack");
	await waitForExport();
	await poll(`${zipCount}.then((count) => count >= 2)`, 20000);
	const secondFiles = await listFolder();
	check("a second pack gets a numbered name", secondFiles.some((file) => file.name.includes(" (1).zip")), secondFiles);
	check("the folder holds exactly two packs", secondFiles.filter((file) => file.name.endsWith(".zip")).length === 2, secondFiles);
	await screenshot("workspace-after-two-exports.png");

	// 6. Use Downloads forgets the folder.
	await openPreferences();
	await click(byTestId("settings-export-folder-clear"), "Use Downloads");
	await poll(`${folderName} === 'Browser downloads'`, 10000);
	const cleared = await evaluate(folderName);
	check("Use Downloads goes back to Browser downloads", cleared === "Browser downloads", cleared);
	await closePreferences();

	// 7. Without a folder the cut list is a browser download.
	// Both waiters exist before the click: a small file can complete at once.
	const began = nextEvent(["Browser.downloadWillBegin", "Page.downloadWillBegin"]);
	const finished = nextEvent(["Browser.downloadProgress", "Page.downloadProgress"], (params) => params.state === "completed");
	await exportFromMenu("export-otio");
	const start = await began;
	check("the cut list download is an .otio file", String(start.suggestedFilename).endsWith(".otio"), start.suggestedFilename);
	await finished;
	await sleep(250);
	check("downloads holds exactly one file", downloads().length === 1, downloads());

	// 8. Errors
	check("no page runtime exceptions", pageErrors.length === 0, pageErrors);
} finally {
	ws.close();
}

if (failures) {
	console.log(`${failures} FAILURE(S)`);
	process.exitCode = 1;
} else {
	console.log("all export workspace browser checks PASS");
}
