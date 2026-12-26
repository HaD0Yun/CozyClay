#!/usr/bin/env node
// Project menu, keyboard dismissal and file round trips in the built editor.
// npm run test:project-menu runs in an isolated profile.
import { readFileSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";

const port = Number(process.env.CDP_PORT || 9222);
const out = process.env.QA_OUT || "/tmp/cozyclay-project-menu-qa";
await mkdir(`${out}/shots`, { recursive: true });
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((target) => target.type === "page" && target.webSocketDebuggerUrl);
if (!page) throw new Error("no page target on the QA browser");

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.onopen = resolve;
	ws.onerror = reject;
});

let nextId = 1;
const pending = new Map();
ws.onmessage = (event) => {
	const message = JSON.parse(event.data);
	if (!message.id || !pending.has(message.id)) return;
	const { resolve, reject } = pending.get(message.id);
	pending.delete(message.id);
	if (message.error) reject(new Error(JSON.stringify(message.error)));
	else resolve(message.result);
};
const send = (method, params = {}) => new Promise((resolve, reject) => {
	const id = nextId++;
	pending.set(id, { resolve, reject });
	ws.send(JSON.stringify({ id, method, params }));
});
const screenshot = async (name) => {
	const result = await send("Page.captureScreenshot", { format: "png" });
	const path = `${out}/shots/${name}.png`;
	await writeFile(path, Buffer.from(result.data, "base64"));
	return path;
};
const evaluate = async (expression) => {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || "evaluate failed");
	return result.result.value;
};
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (expression, timeoutMs = 10000) => {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		if (await evaluate(expression).catch(() => false)) return true;
		await sleep(100);
	}
	return false;
};

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};

const rectCentre = async (selector) => {
	const centre = await evaluate(
		`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return null;` +
			` const r = el.getBoundingClientRect(); return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) }; })()`,
	);
	// Fail by name: destructuring null a few frames later blames the wrong line.
	if (!centre) throw new Error(`no element matches ${selector} — is the QA browser on the scene page (/scene/)?`);
	return centre;
};
const mouse = (type, x, y) =>
	send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1, buttons: type === "mousePressed" ? 1 : 0 });
const clickAt = async ({ x, y }) => {
	await mouse("mousePressed", x, y);
	await mouse("mouseReleased", x, y);
};
const press = async (key, windowsVirtualKeyCode) => {
	for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key, code: key, windowsVirtualKeyCode });
};
const pressEscape = () => press("Escape", 27);

// Subscribe to the exact DOM change BEFORE acting, then await it (bounded).
// The observer resolves "closed"/"open" on the mutation, "timeout" otherwise.
const armMenuGone = () =>
	evaluate(`window.__menuGone = new Promise((resolve) => {
		if (!document.querySelector('[data-menu=main]')) { resolve('already-closed'); return; }
		const obs = new MutationObserver(() => {
			if (!document.querySelector('[data-menu=main]')) { obs.disconnect(); clearTimeout(t); resolve('closed'); }
		});
		obs.observe(document.body, { childList: true, subtree: true });
		const t = setTimeout(() => { obs.disconnect(); resolve('timeout'); }, 4000);
	}), true`);
const armMenuShown = () =>
	evaluate(`window.__menuShown = new Promise((resolve) => {
		if (document.querySelector('[data-menu=main]')) { resolve('already-open'); return; }
		const obs = new MutationObserver(() => {
			if (document.querySelector('[data-menu=main]')) { obs.disconnect(); clearTimeout(t); resolve('open'); }
		});
		obs.observe(document.body, { childList: true, subtree: true });
		const t = setTimeout(() => { obs.disconnect(); resolve('timeout'); }, 4000);
	}), true`);
const menuGone = () => evaluate("window.__menuGone");
const menuShown = () => evaluate("window.__menuShown");
const menuOpen = () => evaluate("!!document.querySelector('[data-menu=main]')");
const openMenu = async () => {
	await armMenuShown();
	await clickAt(await rectCentre("[data-testid=menu-main]"));
	return menuShown();
};

await send("Page.enable");
await send("Page.addScriptToEvaluateOnNewDocument", { source: 'localStorage.setItem("cozyclay.locale", "en");' });
await send("Page.reload");
if (!await waitFor("document.documentElement.lang === 'en' && !!document.querySelector('[data-testid=menu-main]')", 30000)) throw new Error("English studio did not load");
expect("the project's name is text, and one button opens the menu", await evaluate("!document.querySelector('.topbar .project-name button') && document.querySelectorAll('[data-testid=menu-main]').length === 1"));
// #523 (G7): Save and Export moved into the top bar's File menu.
await clickAt(await rectCentre("[data-testid=menu-main]"));
expect("File › Save is the direct Save action", await waitFor("!!document.querySelector('.menubar-menu [data-testid=topbar-save]')"));
// #193: the Export action is the Export ▸ menu trigger. It keeps the
// data-testid and carries the menu handle as an id, and — R3 — it is never
// disabled: a project without shots simply gets a shorter menu.
expect("File renders the Export menu trigger", await waitFor("!!document.querySelector('[data-testid=topbar-export]#export-menu-trigger')"));
expect(
	"the Export trigger is enabled in a fresh project",
	(await evaluate("document.querySelector('[data-testid=topbar-export]').disabled")) === false,
);
await clickAt(await rectCentre("[data-testid=menu-main]"));
expect("clicking File again closes it", await waitFor("!document.querySelector('.menubar-menu')"));
expect(
	"the status bar exposes an understandable save status",
	Boolean(await evaluate("document.querySelector('[data-testid=project-save-status]')?.textContent.trim()")),
);
expect("the menu starts closed", !(await menuOpen()));

/* ------------------------------------------------ Escape closes ------ */
expect("clicking the trigger opens the menu", (await openMenu()) === "open");
await armMenuGone();
await pressEscape();
expect("Escape closes the menu", (await menuGone()) === "closed");

/* -------------------------------------- outside pointerdown closes --- */
expect("the menu reopens after Escape", (await openMenu()) === "open");
await armMenuGone();
const outside = await rectCentre("#stage canvas");
await mouse("mousePressed", outside.x, outside.y);
expect("a pointerdown outside the menu closes the menu", (await menuGone()) === "closed");
await mouse("mouseReleased", outside.x, outside.y);

/* ------------------------- presses inside the wrap keep working ------ */
expect("the menu reopens after the outside press", (await openMenu()) === "open");
const trigger = await rectCentre("[data-testid=menu-main]");
await mouse("mousePressed", trigger.x, trigger.y);
expect("a pointerdown inside the wrap does NOT close the menu", await menuOpen());
await armMenuGone();
await mouse("mouseReleased", trigger.x, trigger.y);
expect("completing the trigger click still toggles the menu closed", (await menuGone()) === "closed");
expect(
	"the trigger reports the collapsed state",
	(await evaluate("document.querySelector('[data-testid=menu-main]').getAttribute('aria-expanded')")) === "false",
);

/* The picker must open in the trusted click, without a full-screen intermediary. */
const newItem = "[data-testid=menubar-new]", openItem = "[data-testid=menubar-open]";
await evaluate(`window.picks = [];
	window.showOpenFilePicker = async () => {
		window.picks.push(navigator.userActivation.isActive);
		throw new DOMException("Cancelled", "AbortError");
	};
	window.showSaveFilePicker = window.showOpenFilePicker; true`);
const priorName = await evaluate("document.querySelector('.project-title').textContent");
expect("the menu reopens after the toggle", (await openMenu()) === "open");
expect("the empty recent list takes no space", await evaluate("!document.querySelector('.project-recent')"));
await clickAt(await rectCentre(openItem));
expect("Open goes directly to the native picker", await waitFor("window.picks.length === 1 && window.picks[0]"));
expect("selecting an item closes the menu", !(await menuOpen()));
expect("cancelling preserves the project", await evaluate("document.querySelector('.project-title').textContent") === priorName);

await openMenu();
await clickAt(await rectCentre(newItem));
expect("New starts an empty scene without a launcher", await waitFor(`!document.querySelector('.project-browser, .v2-start-screen, .tl-shot-block, [data-node-id^="object:"]')
	&& document.activeElement.matches('.project-name-input') && document.activeElement.value === 'Untitled Project'
	&& window.__cozyclay?.tlFrame === 0`));
await send("Input.insertText", { text: "Empty scene QA" });
await press("Enter", 13);
expect("the project title accepts a name in place", await waitFor("document.querySelector('.project-title')?.textContent === 'Empty scene QA'"));

/* ------------------- an old storyboard file opens as a copy ------------- */
await evaluate(`(async () => {
	const project = ${readFileSync(new URL("./fixtures/previs-v5.cclayproject", import.meta.url), "utf8")};
	project.name = "Storyboard QA";
	project.previsMode = "storyboard";
	const scene = project.scenes.scenes[0];
	scene.objects = [];
	project.resources = { assets: [], motions: [] };
	scene.shotDocument = {
		version: 6,
		frameCount: 144,
		waypoints: [],
		shots: [0, 1, 2].map(index => ({
			id: "still-" + index,
			name: "Panel " + (index + 1),
			startFrame: index * 48,
			endFrame: index * 48 + 47,
			cameraKeys: [],
			camera: null,
			kind: "still",
			caption: "Panel " + (index + 1),
			cast: { hero: { x: index, z: index + 1, rot: index * 10 } },
			stylizedAssetId: null,
		})),
	};
	const root = await navigator.storage.getDirectory();
	const file = await root.getFileHandle("story.cclayproject", { create: true });
	const writer = await file.createWritable();
	await writer.write(JSON.stringify(project));
	await writer.close();
	window.showOpenFilePicker = async () => [file];
	window.showSaveFilePicker = async () => root.getFileHandle("copy.cclayproject", { create: true });
	return true;
})()`);
await openMenu();
await clickAt(await rectCentre(openItem));
expect("the copy carries the new name", await waitFor("(document.querySelector('.project-title')?.textContent || '').includes('Storyboard QA - Animation')"));
expect("one toast says it is a copy", await waitFor("[...document.querySelectorAll('.toast, [role=status]')].some((node) => node.textContent.includes('This is a copy: the original file is unchanged.'))"));
await clickAt(await rectCentre("[data-testid=menu-main]"));
await clickAt(await rectCentre("[data-testid=topbar-save]"));
expect("the animation copy saves under its own name", await waitFor("document.querySelector('.project-title')?.textContent.includes('copy')"));
expect(
	"the storyboard file opens as an animation copy with three plain shots",
	await evaluate(`(async () => {
		const root = await navigator.storage.getDirectory();
		const read = async name => JSON.parse(await (await (await root.getFileHandle(name + ".cclayproject")).getFile()).text());
		const project = await read("copy");
		if ((await read("story")).previsMode !== "storyboard") return false;
		const scene = project.scenes.scenes.find(row => row.id === project.scenes.activeSceneId) || project.scenes.scenes[0];
		return !("previsMode" in project) && scene.shotDocument.shots.length === 3 && scene.shotDocument.shots.every(shot => !("kind" in shot) && !("caption" in shot));
	})()`),
);
await clickAt(await rectCentre("[data-testid=menu-main]"));
expect("the File menu reopens after saving", await waitFor("!!document.querySelector('[data-menu=main] [data-testid=menubar-new]')"));
expect("the File menu has no Export as Animation project", !(await evaluate("!!document.querySelector('[data-testid=export-animation-project]')")));
const copyShot = await screenshot("storyboard-open-as-copy");
console.log(`QA_SCREENSHOT ${copyShot}`);
await clickAt(await rectCentre(newItem));
expect("File > New shares the inline project name", await waitFor("document.activeElement.matches('.project-name-input')"));
await pressEscape();
expect("Escape accepts the localized default name", await waitFor("document.querySelector('.project-title')?.textContent === 'Untitled Project'"));
await openMenu();
const recent = ".project-recent-row button:first-child";
expect("the saved file appears once in the compact menu", await waitFor("document.querySelector('.project-recent-row')?.textContent.includes('copy') && document.querySelectorAll('.project-recent-row').length === 1"));
console.log("QA_SCREENSHOT", await screenshot("compact-recent-menu"));
await clickAt(await rectCentre(recent));
expect("the recent file opens directly under its name", await waitFor("document.querySelector('.project-title')?.textContent === 'copy' && !document.querySelector('[data-menu=main]')"));
await evaluate("window.showSaveFilePicker = async () => (await navigator.storage.getDirectory()).getFileHandle('second.cclayproject', {create: true}); true");
await openMenu();
await clickAt(await rectCentre("[data-testid=menubar-save-as]"));
expect("Save As creates another recent file", await waitFor("document.querySelector('.project-title')?.textContent === 'second'"));
await openMenu();
await waitFor("document.querySelectorAll('.project-forget').length === 2");
await clickAt(await rectCentre(".project-forget"));
expect("removing a row focuses its neighbor", await waitFor("document.querySelectorAll('.project-forget').length === 1 && document.activeElement === document.querySelector('.project-recent-row button')"));
await clickAt(await rectCentre(".project-forget"));
expect("forgetting a recent entry keeps the menu and file", await waitFor("!!document.querySelector('[data-menu=main]') && !document.querySelector('.project-recent')") &&
	await evaluate("(async () => !!await (await navigator.storage.getDirectory()).getFileHandle('copy.cclayproject'))()"));
expect("removing the last row focuses the preceding command", await evaluate("document.activeElement.matches('[data-testid=menubar-save-as]')"));
await pressEscape();

async function nameWithHiddenOutliner(name) {
	await clickAt(await rectCentre("[data-testid=menu-main]"));
	await clickAt(await rectCentre(newItem));
	expect(name + " shows a focused name field", await waitFor("document.activeElement.matches('.project-name-input') && document.activeElement.offsetWidth > 0"));
	await send("Input.insertText", { text: name });
	await press("Enter", 13);
	expect(name + " accepts the typed title", await waitFor("document.querySelector('.project-title')?.textContent === " + JSON.stringify(name)));
}
await clickAt(await rectCentre("[data-testid=shell-left-toggle]"));
await nameWithHiddenOutliner("Folded Outliner");
await clickAt(await rectCentre("[data-testid=shell-left-toggle]"));
const desktop = await evaluate("({ width: innerWidth, height: innerHeight })");
// A resize moves the menu's trigger and closes an open menu, and innerWidth changes before the page hears of it:
// go on once the page has, and is laid out.
async function resizeTo(size) {
	await evaluate("window.__resized = new Promise(done => addEventListener('resize', () => requestAnimationFrame(() => requestAnimationFrame(() => done(true))), { once: true })); true");
	await send("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: 1, mobile: false });
	await evaluate("window.__resized");
}
await resizeTo({ width: 390, height: 844 });
await nameWithHiddenOutliner("Narrow window");
await resizeTo(desktop);
expect("the desktop outliner is visible before selecting an object", await waitFor("innerWidth === " + desktop.width + " && document.querySelector('.v2-outliner')?.offsetWidth > 0"));

await clickAt(await rectCentre("[data-testid=viewport-add]"));
await clickAt(await rectCentre(".add-object-group .add-object-item:first-of-type"));
const selection = `!!document.querySelector('[data-node-id^="object:"][aria-selected=true]')`;
expect("an added object is selected", await waitFor(selection));
await openMenu();
await press("Delete", 46);
await press("Backspace", 8);
expect("menu keystrokes leave the selected object intact", await evaluate(selection) && await menuOpen());
await pressEscape();
await press("Delete", 46);
expect("Delete still works after dismissal", await waitFor(`!document.querySelector('[data-node-id^="object:"]')`));

ws.close();
if (failures > 0) {
	console.error(`\n${failures} project-menu browser check(s) failed`);
	process.exit(1);
}
console.log("\nAll project-menu browser checks passed");
