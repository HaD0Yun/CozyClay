#!/usr/bin/env node
// Browser QA for the optional export folder: the Preferences Export page and
// the real save path (IndexedDB handle store, permission check, numbered
// collision, disk write), with the directory picker replaced by an OPFS folder.
//
// QA_URL=http://127.0.0.1:5181/app/ CDP_PORT=9331 QA_OUT=/tmp/cozyclay-export-workspace-qa node tools/qa-browser.mjs -- node test/qa-export-workspace-browser.mjs
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { SCENES_STORAGE_KEY } from "../src/scenes.js";

const port = Number(process.env.CDP_PORT || 9222);
const out = process.env.QA_OUT || "/tmp/cozyclay-export-workspace-qa";
const downloads = join(out, "downloads");
rmSync(downloads, { recursive: true, force: true });
mkdirSync(downloads, { recursive: true });

const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`No page target on CDP port ${port}`);
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.addEventListener("open", resolve, { once: true });
	ws.addEventListener("error", reject, { once: true });
});

let nextId = 1;
const pending = new Map();
const listeners = new Set();
const runtimeErrors = [];
let failures = 0;

ws.addEventListener("message", (event) => {
	const message = JSON.parse(event.data);
	if (message.id && pending.has(message.id)) {
		const { resolve, reject } = pending.get(message.id);
		pending.delete(message.id);
		if (message.error) reject(new Error(`${message.error.message} ${message.error.data ?? ""}`.trim()));
		else resolve(message.result);
		return;
	}
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params.exceptionDetails;
		runtimeErrors.push(details.exception?.description || details.text);
	}
	for (const listener of [...listeners]) listener(message);
});

function send(method, params = {}) {
	const id = nextId++;
	ws.send(JSON.stringify({ id, method, params }));
	return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}

function once(method, predicate = () => true, timeoutMs = 60000) {
	return new Promise((resolve, reject) => {
		const listener = (message) => {
			if (message.method !== method || !predicate(message.params)) return;
			clearTimeout(timer);
			listeners.delete(listener);
			resolve(message.params);
		};
		const timer = setTimeout(() => {
			listeners.delete(listener);
			reject(new Error(`missing CDP event ${method}`));
		}, timeoutMs);
		listeners.add(listener);
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
	return result.result.value;
}

function waitFor(expression, timeoutMs = 20000) {
	return evaluate(`new Promise((resolve, reject) => {
		const check = () => { try { return Boolean(${expression}); } catch { return false; } };
		if (check()) return resolve(true);
		const observer = new MutationObserver(() => {
			if (!check()) return;
			observer.disconnect();
			clearTimeout(timer);
			resolve(true);
		});
		const timer = setTimeout(() => {
			observer.disconnect();
			reject(new Error(${JSON.stringify(`Timed out waiting for: ${expression}`)}));
		}, ${timeoutMs});
		observer.observe(document.documentElement, { subtree: true, childList: true, attributes: true, characterData: true });
	})`);
}

function click(selector) {
	return evaluate(`(() => {
		const element = document.querySelector(${JSON.stringify(selector)});
		if (!element) throw new Error(${JSON.stringify(`Missing control: ${selector}`)});
		element.click();
		return true;
	})()`);
}

async function screenshot(name) {
	const { data } = await send("Page.captureScreenshot", { format: "png" });
	const path = join(out, name);
	writeFileSync(path, Buffer.from(data, "base64"));
	console.log(`SCREENSHOT ${path}`);
}

function expect(name, condition, detail = "") {
	if (condition) {
		console.log(`PASS ${name}`);
	} else {
		failures += 1;
		console.log(`FAIL ${name}${detail ? ` — ${detail}` : ""}`);
	}
}

const F = (x, z) => ({ pos: { x, y: 1.6, z }, yaw: 0, pitch: -0.08, fovDeg: 45 });
const shot = {
	id: "qa-shot",
	name: "QA SHOT",
	startFrame: 0,
	endFrame: 23,
	camera: { mode: "keys" },
	cameraKeys: [
		{ id: "k0", frame: 0, framing: F(0, 5) },
		{ id: "k23", frame: 23, framing: F(1.5, 3) },
	],
};
const sceneDocument = {
	version: 4,
	activeSceneId: "qa-export-scene",
	scenes: [{
		id: "qa-export-scene",
		name: "QA EXPORT",
		objects: [],
		shotDocument: { version: 4, frameCount: 24, waypoints: [], shots: [shot] },
		stage: {
			characters: [{ id: "char-a", model: "y-bot-tpose", x: 0, z: 0, rot: 0, hidden: false, pose: null, subject: "a person" }],
			hasCharSheet: false,
			shotAspect: "16:9",
		},
	}],
};

await send("Runtime.enable");
await send("Page.enable");
await send("Network.enable");
await send("Browser.setDownloadBehavior", { behavior: "allowAndName", downloadPath: downloads, eventsEnabled: true });
await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 960, deviceScaleFactor: 1, mobile: false });
await send("Page.addScriptToEvaluateOnNewDocument", {
	source: `Object.defineProperty(window, "showDirectoryPicker", {
		configurable: true,
		value: async () => (await navigator.storage.getDirectory()).getDirectoryHandle("qa-export", { create: true }),
	});`,
});

const appUrl = new URL(process.env.QA_URL || "http://127.0.0.1:5181/app/");
const appReady = "window.__cozyclay?.rigA && document.querySelector('.v2-topbar')";

let loaded = once("Page.loadEventFired");
await send("Page.navigate", { url: `${appUrl.origin}/favicon.ico` });
await loaded;
await evaluate(`(async () => {
	localStorage.setItem("cozyclay.locale", "en");
	localStorage.setItem("cozyclay.project-session.v1", ${JSON.stringify(JSON.stringify({ name: "QA", updatedAt: Date.now() }))});
	localStorage.setItem(${JSON.stringify(SCENES_STORAGE_KEY)}, ${JSON.stringify(JSON.stringify(sceneDocument))});
	try { await (await navigator.storage.getDirectory()).removeEntry("qa-export", { recursive: true }); } catch {}
	return true;
})()`);
loaded = once("Page.loadEventFired");
await send("Page.navigate", { url: `${appUrl.origin}/app/` });
await loaded;
await waitFor(appReady, 60000);

const folderName = "document.querySelector('[data-testid=preferences-export-folder-name]')?.textContent.trim()";
const accessWarning = "document.querySelector('[data-testid=preferences-export-folder] [role=status]')";

async function openPreferences() {
	await click("[data-testid=menu-edit]");
	await waitFor("document.querySelector('.menubar-menu[data-menu=edit]')");
	await click("[data-testid=menu-preferences]");
	await waitFor("document.querySelector('.v2-preferences__dialog')");
	await evaluate(`(() => {
		const item = [...document.querySelectorAll('[data-testid=preferences-nav-item]')].find((node) => node.textContent.trim() === "Export");
		if (!item) throw new Error("Missing control: Export preferences page");
		item.click();
		return true;
	})()`);
	await waitFor("[...document.querySelectorAll('[data-testid=preferences-nav-item]')].some((node) => node.textContent.trim() === 'Export' && node.getAttribute('aria-current') === 'page')");
	await waitFor("document.querySelector('[data-testid=settings-export-folder-choose]')");
}

async function closePreferences() {
	await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
	await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
	await waitFor("!document.querySelector('.v2-preferences__dialog')");
}

async function reload() {
	const reloaded = once("Page.loadEventFired");
	await send("Page.reload", { ignoreCache: false });
	await reloaded;
	await waitFor(appReady, 60000);
}

async function openExportMenu() {
	await click("[data-testid=menu-file]");
	await waitFor("document.querySelector('#export-menu-trigger')");
	// Alt held: the menu also lists its other formats (the keyframe pack, one shot's video, the cut list).
	await evaluate("document.querySelector('#export-menu-trigger').dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, altKey: true })), true");
	await waitFor("document.querySelector('.export-menu')");
}

function workspaceFiles() {
	return evaluate(`(async () => {
		const root = await navigator.storage.getDirectory();
		const folder = await root.getDirectoryHandle("qa-export", { create: true });
		const names = [];
		for await (const name of folder.keys()) names.push(name);
		return names.sort();
	})()`);
}

async function waitForExport() {
	const phase = "document.querySelector('[data-testid=export-status]')?.dataset.phase";
	try {
		await waitFor(`["preparing", "encoding", "finalizing"].includes(${phase})`, 15000);
	} catch {
		// A fast export can finish before a working phase is seen.
	}
	await waitFor(`${phase} === "completed"`, 90000);
}

// 1. The Export page starts on browser downloads.
await openPreferences();
expect("the Export page starts on browser downloads", await evaluate(folderName) === "Browser downloads", String(await evaluate(folderName)));
await screenshot("preferences-export-before.png");

// 2. Choosing a folder shows its name without an access warning.
await click("[data-testid=settings-export-folder-choose]");
await waitFor(`${folderName} === "qa-export"`, 10000).catch(() => {});
expect("choosing a folder shows its name", await evaluate(folderName) === "qa-export", String(await evaluate(folderName)));
expect("a granted folder shows no access warning", !(await evaluate(`Boolean(${accessWarning})`)));
await screenshot("preferences-export-after.png");
await closePreferences();

// 3. The folder survives a reload, and a demoted permission can be allowed again.
await reload();
const patched = await evaluate(`(() => {
	try {
		window.__qaPermission = "prompt";
		const proto = FileSystemDirectoryHandle.prototype;
		Object.defineProperty(proto, "queryPermission", { configurable: true, value: async () => window.__qaPermission });
		Object.defineProperty(proto, "requestPermission", { configurable: true, value: async () => { window.__qaPermission = "granted"; return "granted"; } });
		return true;
	} catch {
		return false;
	}
})()`);
await openPreferences();
expect("the chosen folder survives a reload", await evaluate(folderName) === "qa-export", String(await evaluate(folderName)));
if (patched) {
	expect("a folder that needs permission shows a warning", await evaluate(`Boolean(${accessWarning})`));
	expect("a folder that needs permission offers Allow", await evaluate("Boolean(document.querySelector('[data-testid=settings-export-folder-allow]'))"));
	await screenshot("preferences-export-reallow.png");
	await click("[data-testid=settings-export-folder-allow]");
	await waitFor(`!${accessWarning}`, 10000).catch(() => {});
	expect("Allow clears the access warning", !(await evaluate(`Boolean(${accessWarning})`)));
	expect("Allow asked the browser for permission", await evaluate("window.__qaPermission === 'granted'"));
} else {
	console.log("SKIP demoted-permission UI: queryPermission could not be patched in this browser");
}
await screenshot("preferences-export-after-reload.png");
await closePreferences();

// 4. A keyframe pack goes into the folder, not to the browser downloads.
await openExportMenu();
await click("[data-testid=export-keyframe-pack]");
await waitForExport();
let files = await workspaceFiles();
const zipName = files.find((name) => name.endsWith(".zip"));
expect("the keyframe pack is written into the folder", Boolean(zipName), files.join(", "));
if (zipName) {
	const zip = await evaluate(`(async () => {
		const root = await navigator.storage.getDirectory();
		const folder = await root.getDirectoryHandle("qa-export");
		const file = await (await folder.getFileHandle(${JSON.stringify(zipName)})).getFile();
		const head = new Uint8Array(await file.slice(0, 2).arrayBuffer());
		return { size: file.size, head: String.fromCharCode(...head) };
	})()`);
	expect("the written keyframe pack is a zip", zip.size > 0 && zip.head === "PK", JSON.stringify(zip));
}
expect("no browser download happened", readdirSync(downloads).length === 0, readdirSync(downloads).join(", "));

// 5. A second pack is numbered instead of overwriting the first.
await openExportMenu();
await click("[data-testid=export-keyframe-pack]");
await waitForExport();
files = await workspaceFiles();
expect("a second pack gets a numbered name", files.some((name) => name.includes(" (1).zip")), files.join(", "));
expect("both packs are in the folder", files.filter((name) => name.endsWith(".zip")).length === 2, files.join(", "));
await screenshot("workspace-after-two-exports.png");

// 6. Use Downloads forgets the folder.
await openPreferences();
await click("[data-testid=settings-export-folder-clear]");
await waitFor(`${folderName} === "Browser downloads"`, 10000).catch(() => {});
expect("Use Downloads returns to browser downloads", await evaluate(folderName) === "Browser downloads", String(await evaluate(folderName)));
await closePreferences();

// 7. Without a folder, an export is an ordinary browser download.
await openExportMenu();
const willBegin = once("Browser.downloadWillBegin");
await click("[data-testid=export-otio]");
const began = await willBegin;
expect("the cut list starts a browser download", String(began.suggestedFilename).endsWith(".otio"), began.suggestedFilename);
await once("Browser.downloadProgress", (params) => params.state === "completed");
expect("the browser download lands in the downloads folder", readdirSync(downloads).length === 1, readdirSync(downloads).join(", "));

// 8. No runtime exceptions.
expect("the page raised no runtime exceptions", runtimeErrors.length === 0, runtimeErrors.join(" | "));

ws.close();
console.log(failures ? `${failures} FAILURE(S)` : "all export workspace browser checks PASS");
if (failures) process.exitCode = 1;
