// Recent projects appear directly in the File menu at both desktop and narrow sizes.
import assert from "node:assert/strict";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const ready = "window.__cozyclay?.editorCam && !!document.querySelector('.project-title')";

async function click(selector) {
	await b.waitFor(`!!document.querySelector(${JSON.stringify(selector)})`);
	await b.click(selector);
	await b.afterPaint();
}

async function exercise(width, height) {
	await b.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
	await b.navigate(b.base);
	await b.waitFor(ready);
	await b.evaluate(`(async () => {
		const root = await navigator.storage.getDirectory();
		window.__saveName = "recent-a.cclayproject";
		window.showSaveFilePicker = async () => root.getFileHandle(window.__saveName, { create: true });
	})()`);
	await click("[data-testid=menu-file]");
	await click("[data-testid=topbar-save]");
	await b.waitFor("document.querySelector('.project-title')?.textContent === 'recent-a'");
	await b.evaluate("window.__saveName = 'recent-b.cclayproject'; true");
	await click("[data-testid=menu-file]");
	await click("[data-testid=menubar-save-as]");
	await b.waitFor("document.querySelector('.project-title')?.textContent === 'recent-b'");

	// Open File directly without touching the Outliner (hidden at 788x598).
	await click("[data-testid=menu-file]");
	await b.waitFor("document.querySelectorAll('[data-menu=file] .project-recent-row').length >= 2");
	const names = await b.evaluate("[...document.querySelectorAll('[data-menu=file] .project-recent-row button:first-child')].map(n => n.textContent.trim())");
	assert.ok(names.includes("recent-a") && names.includes("recent-b"), `${width}x${height}: expected both recent files in File menu, got ${JSON.stringify(names)}`);

	// Open recent-a from the File menu and verify it loads and dismisses the menu.
	const idx = names.indexOf("recent-a");
	const pos = await b.evaluate(`(() => { const n = document.querySelectorAll('[data-menu=file] .project-recent-row button:first-child')[${idx}]; const r = n.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
	await b.mouse("mouseMoved", pos);
	await b.mouse("mousePressed", { ...pos, button: "left", buttons: 1, clickCount: 1 });
	await b.mouse("mouseReleased", { ...pos, button: "left", buttons: 0, clickCount: 1 });
	await b.waitFor("document.querySelector('.project-title')?.textContent === 'recent-a' && !document.querySelector('[data-menu=file]')");
	console.log(`PASS File menu lists and opens recent projects at ${width}x${height}`);
}

try {
	await exercise(1440, 900);
	await exercise(788, 598);
} finally {
	b.close();
}
