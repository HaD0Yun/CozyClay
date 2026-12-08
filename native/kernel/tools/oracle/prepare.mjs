#!/usr/bin/env node
// Turns (scene, spec) pairs into the oracle's corpus lines { id, def, spec }: def is the scene as the engine takes it,
// made by the tree's own motion tool (src/lowvis/pi/compile-tool.mjs, as a writer's compile makes it: moves, the bodies'
// scales, the assist switch) with no look (COZYCLAY_FIGURE removed). A pair the tool refuses is listed, not written.
//   node prepare.mjs <in.jsonl | words> <out pairs.jsonl> [--tree <dir>]
// in.jsonl: one { id, scene, spec, variant?, off? } a line (each character's scale is the world size the engine builds:
// a recording's scene with the writer's body multiplied in). "words": words.mjs (WORDS through the tool; REFUSALS as given).
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const argv = process.argv.slice(2), opt = n => { const i = argv.indexOf(n); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../..")), [input, out] = argv;
if (!input || !out) { console.error("usage: node prepare.mjs <in.jsonl | words> <out pairs.jsonl> [--tree <dir>]"); process.exit(2); }
delete process.env.COZYCLAY_FIGURE;
const { createCompileTool } = await import(pathToFileURL(join(tree, "src/lowvis/pi/compile-tool.mjs")).href);
let items, given = [];
if (input === "words") { const w = await import("./words.mjs"); items = w.WORDS; given = w.REFUSALS; }
else items = readFileSync(input, "utf8").split("\n").filter(Boolean).map(l => JSON.parse(l));
const scratch = mkdtempSync(join(tmpdir(), "motion-prepare-")), lines = [], refused = [];
for (const it of items) {
	try {
		const tool = createCompileTool({ name: "pair", outDir: scratch, clipFile: join(scratch, "clip.json"), variant: it.variant ?? "base", off: it.off ?? [], bodies: {} });
		const r = tool.call({ scene: structuredClone(it.scene), spec: structuredClone(it.spec) });
		if (r.status !== "ok") { refused.push({ id: it.id, error: String(r.error).slice(0, 300) }); continue; }
		lines.push({ id: it.id, def: tool.state.last.scene, spec: it.spec });
	} catch (e) { refused.push({ id: it.id, error: `threw: ${String(e?.message ?? e).slice(0, 300)}` }); }
}
for (const g of given) lines.push({ id: g.id, def: g.def, spec: g.spec });
mkdirSync(resolve(out, ".."), { recursive: true });
writeFileSync(out, lines.map(l => JSON.stringify(l)).join("\n") + "\n");
console.log(JSON.stringify({ written: lines.length, refused }, null, 1));
