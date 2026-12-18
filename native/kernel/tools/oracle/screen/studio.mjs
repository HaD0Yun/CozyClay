// The Studio of this tree in an owned headless Chrome: launch, open a project, wait for a drawn frame, read the page.
// Used by record.mjs and replay.mjs. The page is served by this tree's dev server (vite) on --port.
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const tools = await import(resolve(ROOT, "tools/headless-chrome.mjs"));
const { readProjectDocument } = await import(resolve(ROOT, "src/project.js"));
export { ROOT };

// Real GPU in headless mode, rendering kept alive while the display sleeps (Mac); the box passes its own CHROME_FLAGS.
export const MAC_FLAGS = "--disable-features=CalculateNativeWinOcclusion --use-angle=metal --enable-gpu --enable-webgl --ignore-gpu-blocklist --force-device-scale-factor=1";

const CHROME = [process.env.CHROME_PATH, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].filter(Boolean);

/** Headless Chrome on `cdpPort` and a CDP client for its page that also hands every event to `listen` callbacks. */
export async function launch({ cdpPort, children, cleanups }) {
	const flags = (process.env.CHROME_FLAGS || (process.platform === "darwin" ? MAC_FLAGS : "--enable-gpu --ignore-gpu-blocklist --use-angle=vulkan --password-store=basic --force-device-scale-factor=1")).split(/\s+/).filter(Boolean);
	const path = CHROME.find(existsSync);
	if (!path) throw new Error("Chrome not found; set CHROME_PATH");
	const profile = mkdtempSync(join(tmpdir(), "screen-oracle-"));
	cleanups.push(() => rmSync(profile, { recursive: true, force: true }));
	const chrome = spawn(path, ["--headless=new", `--remote-debugging-port=${cdpPort}`, `--user-data-dir=${profile}`, "--window-size=1600,1000", "--no-first-run", "--no-default-browser-check",
		"--disable-backgrounding-occluded-windows", "--disable-renderer-backgrounding", "--disable-background-timer-throttling", ...flags, "about:blank"], { stdio: "ignore" });
	children.push(chrome);
	const base = `http://127.0.0.1:${cdpPort}`;
	await tools.waitFor("chrome CDP", async () => (await fetch(`${base}/json/version`)).ok, { child: chrome, timeoutMs: 30000 });
	const page = (await (await fetch(`${base}/json`)).json()).find(t => t.type === "page" && t.webSocketDebuggerUrl);
	const ws = new WebSocket(page.webSocketDebuggerUrl);
	await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(new Error("CDP connect failed")); });
	let next = 1;
	const pending = new Map(), listeners = new Set();
	ws.onmessage = (e) => {
		const m = JSON.parse(e.data);
		if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); if (m.error) p.no(new Error(`${m.error.message} (${m.error.code})`)); else p.ok(m.result); return; }
		for (const l of listeners) l(m);
	};
	ws.onclose = () => { for (const p of pending.values()) p.no(new Error("CDP connection closed")); pending.clear(); };
	const send = (method, params = {}) => new Promise((ok, no) => { const id = next++; pending.set(id, { ok, no }); ws.send(JSON.stringify({ id, method, params })); });
	const evaluate = async (expression) => {
		const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
		if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text || "page evaluation failed");
		return r.result?.value;
	};
	const once = (method, timeoutMs = 60000) => {
		let l, timer;
		return new Promise((ok, no) => { l = (m) => { if (m.method === method) ok(m.params); }; listeners.add(l); timer = setTimeout(() => no(new Error(`${method}: none in ${timeoutMs} ms`)), timeoutMs); })
			.finally(() => { listeners.delete(l); clearTimeout(timer); });
	};
	return { send, evaluate, once, listen: (l) => listeners.add(l), close: () => ws.close() };
}

export function readProject(file) {
	const raw = readFileSync(file, "utf8");
	const parsed = readProjectDocument(raw);
	if (!parsed.ok) throw new Error(`${file}: ${parsed.reason}`);
	return { raw, project: parsed.project };
}

const sleep = ms => new Promise(r => setTimeout(r, ms));

/**
 * `frames` animation frames: what a user sees after an input. A page whose frames stop (no rAF within 2 s) is
 * reported on `cdp.stalls` and waited for by the clock instead, so one stalled frame never hangs a run.
 */
export async function settle(cdp, frames = 3) {
	const done = await cdp.evaluate(`Promise.race([new Promise(r => { let n = ${frames}; const step = () => (--n <= 0 ? r(true) : requestAnimationFrame(step)); requestAnimationFrame(step); }), new Promise(r => setTimeout(() => r(false), 2000))])`);
	if (!done) { cdp.stalls = (cdp.stalls ?? 0) + 1; if (process.env.SCREEN_ORACLE_TRACE) console.error("  stall", await cdp.evaluate("[document.visibilityState, document.hasFocus()]")); }
	return done;
}

export async function open(cdp, studioUrl, file) {
	const { raw, project } = readProject(file);
	// a confirm or alert the page raises (a delete asks) is answered "yes" at once, as a user who agrees would
	if (!cdp.dialogs) {
		cdp.dialogs = [];
		await cdp.send("Page.enable");
		cdp.listen((message) => { if (message.method === "Page.javascriptDialogOpening") { cdp.dialogs.push(message.params.type); void cdp.send("Page.handleJavaScriptDialog", { accept: true }); } });
	}
	// focus kept on the page: a headless page that loses it can turn hidden and stop drawing
	await cdp.send("Emulation.setFocusEmulationEnabled", { enabled: true });
	await tools.openStudioProject(cdp, studioUrl, project, { raw });
	await tools.waitFor("Studio hooks", async () => cdp.evaluate("Boolean(window.__cozyclay && window.__cozyclay.editorCam && window.__cozyclayProject)"), { timeoutMs: 90000 });
	// rigs mount after their model loads; wait until every cast row has one (or 20 s)
	await tools.waitFor("cast rigs", async () => cdp.evaluate(`(() => { const c = window.__cozyclay; const want = (c.characters || []).filter(e => !e.hidden).length; return Object.keys(c.rigs || {}).length >= want; })()`), { timeoutMs: 20000 }).catch(() => null);
	await sleep(500);
	await settle(cdp, 6);
	return project;
}
export { sleep };
