#!/usr/bin/env node
// What an agent reads of box persons through the page (the base's box tools: run_action receipts' boxFacts and
// inspect_studio { scope: "entities", fields: ["id", "boxFacts"] }), the base page beside this page: the same hub
// commands, sent as a sidecar sends them over a real live hub, on each box fixture. An object is added under the
// first person, the person is seated, the object moved away, a seated pin added; after each command the receipt's
// facts and the entity rows' facts are read, at once and again after the stage has drawn. Ids a page makes from its
// clock are replaced by their order. Writes every difference to OUT.
// BASE_URL + BASE_LIVE_PORT (a base page whose hub port is that one) and STUDIO_URL + LIVE_PORT.
import { writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { startLiveHub } from "../../mcp/live-hub.mjs";
import { openBrowser, fixture, waitFor, seedScript, outFile } from "./browser-harness.mjs";

const SIDES = [
	{ side: "base", url: process.env.BASE_URL ?? "http://127.0.0.1:5606/app/", port: Number(process.env.BASE_LIVE_PORT ?? 5607) },
	{ side: "ui", url: process.env.STUDIO_URL ?? "http://127.0.0.1:5604/app/", port: Number(process.env.LIVE_PORT ?? 5605) },
];
const OUT = outFile("receipts-base-vs-kernel.json");
const NAMES = (process.env.FIXTURES ?? "01-sit-walk,02-lie,03-multi-shot,04-stacked-nested,05-overlap-gap").split(",");
const b = await openBrowser();
const pause = ms => b.cdp.evaluate(`new Promise(r => setTimeout(r, ${ms}))`);

async function load(url, project) {
	const origin = new URL(url).origin;
	await b.cdp.send("Storage.clearDataForOrigin", { origin, storageTypes: "all" });
	if (b.cdp.seedId) await b.cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: b.cdp.seedId });
	const flag = `seed-${Date.now()}-${Math.random()}`;
	b.cdp.seedId = (await b.cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: `if (!sessionStorage.getItem(${JSON.stringify(flag)})) { sessionStorage.setItem(${JSON.stringify(flag)}, "1"); ${seedScript(project)} }` })).identifier;
	const loaded = b.cdp.once("Page.loadEventFired");
	await b.cdp.send("Page.navigate", { url });
	await loaded;
	await waitFor("Studio", () => b.cdp.evaluate("Boolean(document.querySelector('canvas')) && Boolean(window.__cozyclay)"), { timeoutMs: 90000 });
	await waitFor("the stage drew the set", () => b.cdp.evaluate("window.__cozyclayMcpCaptureReady === true"), { timeoutMs: 60000 });
	await pause(2500);
}

/** One side: the commands on one fixture, each answer's facts as texts. */
async function run({ url, port }, name) {
	const hub = await startLiveHub(port);
	if (!hub) throw new Error(`the live hub did not bind ${port}`);
	try {
		const project = fixture(name);
		await load(url, project);
		const handle = await waitFor("the page's workspace", async () => [...hub.editors.keys()].at(-1), { timeoutMs: 30000 });
		const invoke = (tool, args) => hub.command(tool, args, handle);
		const scene = project.scenes.scenes.find(s => s.id === project.scenes.activeSceneId) ?? project.scenes.scenes[0];
		const people = scene.stage.characters.filter(c => c.model === "proxy-figure"), first = people[0];
		const steps = [];
		const facts = async label => {
			const r = await invoke("inspect_studio", { scope: "entities", ids: people.map(c => c.id), fields: ["id", "boxFacts"] });
			steps.push({ label, facts: (r?.entities ?? []).flatMap(e => (e.boxFacts ?? []).map(f => `${e.id}: ${f.text}`)) });
		};
		const act = async (label, action, args) => {
			let r;
			try {
				// admitted as the sidecar admits an edit (bin/agent/studio-tools.mjs): the page's identity and the scene's revision now
				const at = await invoke("inspect_studio", { scope: "entities", limit: 1, fields: ["id"] });
				if (process.env.SHOW_HEAD && !steps.shown) { steps.shown = true; console.log("head", JSON.stringify(at).slice(0, 600)); }
				const host = Object.fromEntries(["workspaceId", "documentEpoch", "sceneId", "sceneEpoch"].map(key => [key, at.host[key]]));
				r = await invoke("run_action", { name: "run_action", args: { action, args }, commandId: randomUUID(), host, expectedRevision: at.revision?.scene ?? at.revision });
			} catch (error) { r = { ok: false, code: error.code, message: error.message }; }
			steps.push({ label: `${label}: receipt`, ok: r?.ok ?? null, code: r?.code ?? null, ...(r?.ok === false ? { message: String(r.message ?? "").slice(0, 200) } : {}), facts: (r?.boxFacts ?? []).map(f => `${f.characterId}: ${f.text}`), leftOut: r?.boxFactsLeftOut ?? 0 });
			await facts(`${label}: rows at once`);
			await pause(1200);
			await facts(`${label}: rows after the stage drew`);
			return r;
		};
		await facts("as opened");
		const added = await act("a bench under the first person", "object.sculpt", { name: "new bench", recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: [1.2, 0.45, 0.5], position: [0, 0.225, 0], rotation: [0, 0, 0], color: "#8a5a3c", roundness: 0.1 }] }, placement: { x: first.x, y: 0, z: first.z, rot: 0 } });
		const bench = added?.affectedIds?.find(id => !scene.objects.some(o => o.id === id)) ?? added?.output?.id ?? null;
		await act("the first person sits", "character.update", { characterId: first.id, patch: { posture: "sit" } });
		if (bench) await act("the bench moves 3 m away", "object.update", { id: bench, patch: { x: first.x + 3 } });
		await act("a seated pin a metre on", "character.addWaypoint", { characterId: first.id, position: { x: Math.max(-10, Math.min(10, first.x + 1)), z: first.z }, frame: 340, posture: "sit" });
		await act("the first person lies", "character.update", { characterId: first.id, patch: { posture: "lie" } });
		// the page's own ids by order
		const known = new Set(JSON.stringify(project).match(/"(?:sculpt|character|shot|camera-key|waypoint)[^"]*"/g)?.map(s => s.slice(1, -1)) ?? []), map = new Map();
		const text = JSON.stringify(steps).replace(/\b((?:sculpt|character|waypoint|object)-[A-Za-z0-9-]+)\b/g, id => known.has(id) ? id : (map.has(id) || map.set(id, `made-${map.size + 1}`), map.get(id)));
		return JSON.parse(text);
	} finally { await hub.close?.(); hub.server?.close?.(); await pause(300); }
}

const rows = [], tally = { steps: 0, same: 0, facts: { base: 0, ui: 0 } };
let failed = null;
try {
	for (const name of NAMES) {
		const base = await run(SIDES[0], name), ui = await run(SIDES[1], name);
		for (let i = 0; i < base.length; i++) {
			const a = base[i], c = ui[i] ?? {};
			const same = JSON.stringify(a) === JSON.stringify(c);
			tally.steps++; if (same) tally.same++;
			tally.facts.base += a.facts.length; tally.facts.ui += (c.facts ?? []).length;
			rows.push({ fixture: name, label: a.label, same, ...(same ? { facts: a.facts.length } : { base: a, ui: c }) });
			console.log(`${same ? "same" : "DIFF"} ${name} ${a.label} (${a.facts.length} facts${a.ok === false ? `, refused ${a.code}: ${a.message}` : ""})`);
			if (!same) {
				const mine = new Set(c.facts ?? []), theirs = new Set(a.facts);
				for (const f of a.facts) if (!mine.has(f)) console.log(`   base only: ${f}`);
				for (const f of c.facts ?? []) if (!theirs.has(f)) console.log(`   ui only  : ${f}`);
				if (a.ok !== c.ok || a.code !== c.code) console.log(`   base ok ${a.ok} ${a.code ?? ""} | ui ok ${c.ok} ${c.code ?? ""}`);
			}
		}
	}
	console.log(`${tally.steps} answers compared, ${tally.same} the same, ${tally.steps - tally.same} different; facts told: base ${tally.facts.base}, ui ${tally.facts.ui}`);
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ tally, rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
