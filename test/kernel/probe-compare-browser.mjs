#!/usr/bin/env node
// Box person measurement in the page: the kernel's (what a box project's receipts and entity rows read now,
// src/kernel/kernel-probe.js) beside the base's drawn-scene one (src/box-person-probe.js setView over the stage the page
// drew, with src/box-person-path.js), on every box fixture: every person's facts, and the rest height of a sitting
// and a lying figure on a grid of spots and four headings. Counts what is equal, what differs within 0.01 m, and
// lists the rest (the kernel reads each part as its flat box, the page drew rounded edges: CONTRACT.md 4.2).
import { writeFileSync } from "node:fs";
import { openBrowser, loadStudio, fixture, waitFor } from "./browser-harness.mjs";

const OUT = process.env.OUT ?? "notes-ui/probe-compare.json";
const NAMES = (process.env.FIXTURES ?? "01-sit-walk,02-lie,03-multi-shot,04-stacked-nested,05-overlap-gap").split(",");
const b = await openBrowser();
const out = [];
let failed = null;
try {
	for (const name of NAMES) {
		await loadStudio(b.cdp, fixture(name));
		await waitFor("kernel owner", () => b.cdp.evaluate("window.__cozyclayKernel?.bridge.mode === 'owner'"), { timeoutMs: 60000 });
		await waitFor("the stage drew the set", () => b.cdp.evaluate("window.__cozyclayMcpCaptureReady === true"), { timeoutMs: 60000 });
		await b.cdp.evaluate("new Promise(r => setTimeout(r, 1500))");
		const row = await b.cdp.evaluate(`(async () => {
			const { setView } = await import("/src/box-person-probe.js");
			const { boxPersonFacts, restHeight } = await import("/src/box-person-path.js");
			let scene = window.__cozyclaySculptSketch?.root ?? null;
			while (scene?.parent) scene = scene.parent;
			if (!scene?.isScene) return { error: "no drawn scene found" };
			const k = window.__cozyclayKernel, s = k.pageScene(), objects = s.objects, characters = s.stage.characters, frameCount = s.shotDocument?.frameCount ?? 360;
			const drawn = boxPersonFacts({ characters, objects, frameCount, set: setView(scene, objects) });
			const kernel = window.__cozyclayBoxPerson.boxPersonFacts({ characters, objects, frameCount });
			const facts = { drawn: 0, kernel: 0, equal: 0, other: [] };
			for (const [id, list] of drawn) {
				const mine = kernel.get(id) ?? [];
				facts.drawn += list.length; facts.kernel += mine.length;
				const key = f => JSON.stringify(f);
				const theirs = new Set(mine.map(key));
				for (const f of list) if (theirs.has(key(f))) facts.equal++; else facts.other.push({ drawn: key(f), kernel: key(mine.find(m => m.kind === f.kind && m.frames[0] === f.frames[0]) ?? null) });
			}
			const rest = { queries: 0, equal: 0, within: 0, other: [] }, set = setView(scene, objects);
			const xs = objects.flatMap(o => [o.x - 0.3, o.x, o.x + 0.3]), zs = objects.flatMap(o => [o.z - 0.2, o.z, o.z + 0.2]);
			for (let i = 0; i < Math.min(xs.length, 24); i++) for (const posture of ["sit", "lie"]) for (const heading of [0, 90, 180, -45]) {
				const x = xs[i], z = zs[i];
				const a = restHeight({ posture, x, z, heading, scale: 1, set }), c = window.__cozyclayBoxPerson.restHeight(posture, x, z, heading, 1);
				rest.queries++;
				if (a.y === c.y && a.on === c.on) rest.equal++;
				else if (Math.abs(a.y - c.y) <= 0.0100001) rest.within++;
				else rest.other.push({ posture, x, z, heading, drawn: a, kernel: c });
			}
			return { facts, rest };
		})()`);
		out.push({ fixture: name, ...row });
		console.log(`${name}: facts drawn ${row.facts?.drawn} kernel ${row.facts?.kernel} equal ${row.facts?.equal}; rest ${row.rest?.queries} queries, ${row.rest?.equal} equal, ${row.rest?.within} within 0.01 m, ${row.rest?.other.length} other${row.error ? " " + row.error : ""}`);
		for (const other of row.facts?.other ?? []) console.log(`   drawn : ${other.drawn}\n   kernel: ${other.kernel}`);
		for (const other of (row.rest?.other ?? []).slice(0, 4)) console.log(`   rest ${JSON.stringify(other)}`);
	}
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ out, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
