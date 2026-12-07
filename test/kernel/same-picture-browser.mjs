#!/usr/bin/env node
// Same picture: for every fixture document, the Studio's own frame of each shot at three frames (its first, middle and
// last), taken through the page's capture path (the live command capture_framing_png { frame }, drawn the way the video
// export draws it), beside the kernel's CPU picture of the same frame at the same size (`render { frame }` on the page's
// WASM kernel). Writes <fixture>-<shot>-f<frame>.png side by side (Studio left, kernel right) and a per-pixel
// difference: the mean absolute difference of R, G and B over all pixels (0..255) and the share of pixels where any
// channel differs by more than 48. Nothing is tuned on either side; the owner judges the look (rule 0).
//
// Run: `COZYCLAY_LIVE_PORT=5605 npx vite --host 127.0.0.1 --port 5604 --strictPort`, then
//      `STUDIO_URL=http://127.0.0.1:5604/app/ LIVE_PORT=5605 node test/kernel/same-picture-browser.mjs`
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { startLiveHub } from "../../mcp/live-hub.mjs";
import { openBrowser, loadStudio, fixture, waitFor, FIXTURES } from "./browser-harness.mjs";

const LIVE_PORT = Number(process.env.LIVE_PORT ?? 5605);
const OUT = process.env.OUT ?? "notes-ui/same-picture";
mkdirSync(OUT, { recursive: true });
const names = (process.env.FIXTURES?.split(",") ?? readdirSync(FIXTURES).filter(f => f.endsWith(".cclayproject")).map(f => f.slice(0, -13))).sort();
const hub = await startLiveHub(LIVE_PORT);
assert.ok(hub, `the live hub bound ${LIVE_PORT}`);
const b = await openBrowser();
const rows = [];
let failed = null;
try {
	for (const name of names) {
		const project = fixture(name);
		const scene = project.scenes.scenes.find(s => s.id === project.scenes.activeSceneId) ?? project.scenes.scenes[0];
		const shots = scene.shotDocument?.shots ?? [];
		if (project.form !== "box") { rows.push({ fixture: name, skipped: "not a box project" }); continue; }
		await loadStudio(b.cdp, project);
		await waitFor("kernel owner", () => b.cdp.evaluate("window.__cozyclayKernel?.bridge.mode === 'owner'"), { timeoutMs: 60000 });
		const handle = await waitFor("editor on the hub", async () => hub.workspaceHandleDetails().at(-1)?.handle, { timeoutMs: 60000 });
		await waitFor("the shot renderer", () => b.cdp.evaluate("window.__cozyclayMcpCaptureReady === true"), { timeoutMs: 60000 });
		if (!shots.length) { rows.push({ fixture: name, skipped: "no shot" }); console.log(`SKIP ${name}: no shot`); continue; }
		for (const shot of shots) {
			const frames = [...new Set([shot.startFrame, Math.round((shot.startFrame + shot.endFrame) / 2), shot.endFrame])];
			for (const frame of frames) {
				const studio = await hub.command("capture_framing_png", { frame }, handle, { timeoutMs: 60000 });
				const joined = await b.cdp.evaluate(`(async () => {
					const k = window.__cozyclayKernel.bridge, studio = ${JSON.stringify(studio.dataUrl)};
					const image = src => new Promise((resolve, reject) => { const i = new Image(); i.onload = () => resolve(i); i.onerror = reject; i.src = src; });
					const left = await image(studio), width = left.naturalWidth, height = left.naturalHeight;
					const t0 = performance.now();
					const drawn = k.call("render", { shot: ${JSON.stringify(shot.id)}, frame: ${frame}, width: Math.min(4096, width), height: Math.min(4096, height) });
					const ms = performance.now() - t0;
					const right = await image("data:image/png;base64," + drawn.png);
					const canvas = document.createElement("canvas"); canvas.width = width * 2; canvas.height = height;
					const ctx = canvas.getContext("2d", { willReadFrequently: true });
					ctx.drawImage(left, 0, 0); ctx.drawImage(right, width, 0, width, height);
					const a = ctx.getImageData(0, 0, width, height).data, b = ctx.getImageData(width, 0, width, height).data;
					let sum = 0, over = 0;
					for (let i = 0; i < a.length; i += 4) {
						const d = Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]);
						sum += d / 3;
						if (Math.max(Math.abs(a[i] - b[i]), Math.abs(a[i + 1] - b[i + 1]), Math.abs(a[i + 2] - b[i + 2])) > 48) over++;
					}
					return { png: canvas.toDataURL("image/png"), width, height, kernelWidth: drawn.width, kernelHeight: drawn.height, meanAbs: sum / (a.length / 4), overShare: over / (a.length / 4), kernelMs: ms };
				})()`);
				const file = `${name}-${shot.id}-f${frame}.png`;
				writeFileSync(`${OUT}/${file}`, Buffer.from(joined.png.split(",")[1], "base64"));
				const row = { fixture: name, shot: shot.id, frame, file, width: joined.width, height: joined.height, meanAbsDifference: Number(joined.meanAbs.toFixed(2)), pixelsOver48: Number(joined.overShare.toFixed(4)), kernelRenderMs: Math.round(joined.kernelMs) };
				rows.push(row);
				console.log(`${file}: ${row.width}x${row.height}, mean |d| ${row.meanAbsDifference} / 255, ${(row.pixelsOver48 * 100).toFixed(1)} % of pixels differ by more than 48, kernel ${row.kernelRenderMs} ms`);
			}
		}
	}
} catch (error) { failed = error; console.error(error); }
finally {
	writeFileSync(`${OUT}/differences.json`, JSON.stringify({ rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2));
	await b.close();
	hub.server?.close?.();
}
process.exit(failed ? 1 : 0);
