// Headless Chrome on the lane's own ports with a box (or human) project seeded the way the Studio boots one
// (tools/headless-chrome.mjs): the scenes document, the project session with its form, before the bundle runs.
// Used by the kernel browser checks in this folder. STUDIO_URL (default http://127.0.0.1:5601/app/) and CDP_PORT
// (default 5603) name the ports; the dev server is started by the caller.
import { mkdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startChrome, waitFor } from "../../tools/headless-chrome.mjs";
import { PROJECT_SESSION_KEY } from "../../src/project.js";
import { SCENES_STORAGE_KEY } from "../../src/scenes.js";

export const STUDIO_URL = process.env.STUDIO_URL ?? "http://127.0.0.1:5601/app/";
export const CDP_PORT = Number(process.env.CDP_PORT ?? 5603);
export const FIXTURES = new URL("../../native/kernel/fixtures/", import.meta.url);

/** Where a check writes its record: OUT, else `name` in a folder of the system's temporary folder. */
export function outFile(name) {
	if (process.env.OUT) return process.env.OUT;
	const dir = join(tmpdir(), "cozyclay-kernel-checks");
	mkdirSync(dir, { recursive: true });
	return join(dir, name);
}

export const fixture = name => JSON.parse(readFileSync(new URL(`${name}.cclayproject`, FIXTURES), "utf8"));

export function seedScript(project) {
	const session = { name: project.name ?? "Kernel check", castStyle: project.castStyle ?? "hybrid", form: project.form ?? "human", updatedAt: Date.now() };
	return [[SCENES_STORAGE_KEY, project.scenes], [PROJECT_SESSION_KEY, session]]
		.map(([key, value]) => `localStorage.setItem(${JSON.stringify(key)}, ${JSON.stringify(JSON.stringify(value))});`).join("\n");
}

/** Chrome with one page; `close()` stops it. */
export async function openBrowser() {
	const children = [], cleanups = [];
	const cdp = await startChrome({ port: CDP_PORT, children, cleanups });
	await cdp.send("Page.enable");
	await cdp.send("Runtime.enable");
	return {
		cdp,
		async close() {
			try { cdp.close(); } catch { /* gone */ }
			for (const child of children) try { child.kill("SIGKILL"); } catch { /* gone */ }
			for (const cleanup of cleanups) try { cleanup(); } catch { /* gone */ }
		},
	};
}

/** Seed `project` (a parsed .cclayproject) and load the Studio; `keep` keeps what the page stored before (a reload). */
export async function loadStudio(cdp, project, { keep = false } = {}) {
	const origin = new URL(STUDIO_URL).origin;
	if (!keep) {
		await cdp.send("Storage.clearDataForOrigin", { origin, storageTypes: "all" });
		// seeded once per load: a later reload keeps what the page stored; the next load seeds its own project
		if (cdp.seedId) await cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: cdp.seedId });
		const flag = `kernel-check-seeded-${Date.now()}-${Math.random()}`;
		const { identifier } = await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: `if (!sessionStorage.getItem(${JSON.stringify(flag)})) { sessionStorage.setItem(${JSON.stringify(flag)}, "1"); ${seedScript(project)} }` });
		cdp.seedId = identifier;
	}
	const loaded = cdp.once("Page.loadEventFired");
	if (keep) await cdp.send("Page.reload", {});
	else await cdp.send("Page.navigate", { url: STUDIO_URL });
	await loaded;
	await waitFor("Studio canvas", async () => cdp.evaluate("Boolean(document.querySelector('canvas')) && Boolean(window.__cozyclay)"), { timeoutMs: 90000 });
}

export { waitFor };
