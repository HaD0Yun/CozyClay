#!/usr/bin/env node
// The module traces of the pose group: from the trace dumps of a run (raw/<project>.<phase>.jsonl[.gz]), for every sampled
// exported function, up to --keep samples spread over the projects and phases (round robin, the first distinct
// inputs of each), with the binaries they name. Writes <out>/<module path>/<function>.json:
//   { module, function, samples: [{ source: "<project>.<phase>#<call>", args, ret | thrown, after, subs, cut,
//     subsCut, async, resolved | rejected }], bins: { "<id>": { t, b64 } | { t: "string", text } } }
// and <out>/index.json (per module: functions, samples, cut samples). A binary's id is "h" and a hash of its content,
// so samples of several pages share one entry for the same mesh or take.
// Usage: node select.mjs <run dir> <out dir> [--keep 16] [--merge]
// --merge keeps the samples a traces file of <out dir> already holds and adds new ones up to --keep.
// Streams: a dump is read twice, a sample at a time; only the chosen samples and their binaries are held.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync, appendFileSync, rmSync, createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { createGunzip } from "node:zlib";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";

const [runDir, outDir] = process.argv.slice(2).filter(a => !a.startsWith("--") && !/^\d+$/.test(a));
const KEEP = Number(process.argv.includes("--keep") ? process.argv[process.argv.indexOf("--keep") + 1] : 16);
const merge = process.argv.includes("--merge");
const sha = (t) => createHash("sha1").update(t).digest("hex");
const dumps = readdirSync(join(runDir, "raw")).filter(n => /\.jsonl(\.gz)?$/.test(n)).sort();
const lines = (name) => createInterface({ input: name.endsWith(".gz") ? createReadStream(join(runDir, "raw", name)).pipe(createGunzip()) : createReadStream(join(runDir, "raw", name)), crlfDelay: Infinity });
const sourceOf = (name) => name.replace(/\.jsonl(\.gz)?$/, "");
const fileOf = (key) => { const [module, fn] = key.split("#"); return join(outDir, module, `${fn}.json`); };
const earlier = (key) => (merge && existsSync(fileOf(key)) ? JSON.parse(readFileSync(fileOf(key), "utf8")) : null);

// pass 1: per function and dump, the first --keep samples (line number and a hash of the arguments)
const pools = new Map();
for (const name of dumps) {
	const source = sourceOf(name);
	let n = -1;
	for await (const line of lines(name)) {
		n++;
		if (!line.startsWith('{"sample"')) continue;
		const key = /"fn":"([^"]+)"/.exec(line)[1];
		if (!pools.has(key)) pools.set(key, new Map());
		const p = pools.get(key);
		if (!p.has(source)) p.set(source, []);
		if (p.get(source).length >= KEEP) continue;
		const { sample } = JSON.parse(line);
		p.get(source).push({ n, hash: sha(JSON.stringify(sample.args)) });
	}
}
// choose: round robin over the dumps, skipping inputs already chosen
const chosen = new Map(), wanted = new Map(); // wanted: dump -> Map(line -> key)
for (const [key, bySource] of pools) {
	const before = earlier(key), seen = new Set((before?.samples ?? []).map(x => sha(JSON.stringify(x.args))));
	const room = KEEP - (before?.samples.length ?? 0), list = [], sources = [...bySource.keys()].sort();
	for (let round = 0; room > 0 && list.length < room; round++) {
		let any = false;
		for (const s of sources) {
			const at = bySource.get(s)[round];
			if (!at) continue;
			any = true;
			if (seen.has(at.hash)) continue;
			seen.add(at.hash); list.push({ s, n: at.n });
			if (!wanted.has(s)) wanted.set(s, new Map());
			wanted.get(s).set(at.n, key);
			if (list.length >= room) break;
		}
		if (!any) break;
	}
	chosen.set(key, list);
}
// pass 2: the chosen samples (to a scratch file per function) and the binaries they name
const scratch = join(outDir, ".select");
rmSync(scratch, { recursive: true, force: true }); mkdirSync(scratch, { recursive: true });
const scratchOf = (key) => join(scratch, `${sha(key)}.jsonl`);
const binContent = new Map(), usedBy = new Map(); // content id -> bin; key -> Set(content id)
for (const name of dumps) {
	const source = sourceOf(name), want = wanted.get(source);
	if (!want) continue;
	const need = new Map(); // dump bin id -> [keys]
	let n = -1;
	for await (const line of lines(name)) {
		n++;
		if (line.startsWith('{"sample"') && want.has(n)) {
			const key = want.get(n), { sample } = JSON.parse(line);
			JSON.stringify(sample, (k, v) => { if (v && typeof v === "object" && (v.$ === "bin" || v.$ === "str")) { if (!need.has(v.id)) need.set(v.id, new Set()); need.get(v.id).add(key); } return v; });
			appendFileSync(scratchOf(key), JSON.stringify({ s: source, sample }) + "\n");
		} else if (line.startsWith('{"bin"')) {
			const id = /"bin":"([^"]+)"/.exec(line)[1];
			if (!need.has(id)) continue;
			const { bin, ...rest } = JSON.parse(line), content = `h${sha(JSON.stringify(rest)).slice(0, 20)}`;
			binContent.set(content, rest);
			appendFileSync(join(scratch, `${sha(source)}.ids`), `${id} ${content}\n`);
			for (const key of need.get(id)) { if (!usedBy.has(key)) usedBy.set(key, new Set()); usedBy.get(key).add(`${source}:${id}`); }
		}
	}
}
const idMap = new Map();
for (const name of dumps) { const f = join(scratch, `${sha(sourceOf(name))}.ids`); if (!existsSync(f)) continue; for (const l of readFileSync(f, "utf8").split("\n")) if (l) { const [id, c] = l.split(" "); idMap.set(`${sourceOf(name)}:${id}`, c); } }
const index = {};
for (const [key, list] of [...chosen].sort(([a], [b]) => a.localeCompare(b))) {
	if (!list.length) continue;
	const [module, fn] = key.split("#"), used = {};
	const samples = readFileSync(scratchOf(key), "utf8").split("\n").filter(Boolean).map(l => {
		const { s, sample } = JSON.parse(l);
		const text = JSON.stringify(sample, (k, v) => { if (v && typeof v === "object" && (v.$ === "bin" || v.$ === "str")) { const id = idMap.get(`${s}:${v.id}`) ?? `${s}:${v.id}`; if (binContent.has(id)) used[id] = binContent.get(id); return { ...v, id }; } return v; });
		const { key: _k, fn: _f, call, ...rest } = JSON.parse(text);
		return { source: `${s}#${call}`, ...rest };
	});
	const file = fileOf(key), before = earlier(key);
	mkdirSync(dirname(file), { recursive: true });
	if (before) { samples.unshift(...before.samples); Object.assign(used, before.bins); }
	writeFileSync(file, JSON.stringify({ module, function: fn, samples, bins: used }));
}
rmSync(scratch, { recursive: true, force: true });
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(join(dir, e.name)) : e.name.endsWith(".json") && e.name !== "index.json" ? [join(dir, e.name)] : []);
for (const file of walk(outDir)) {
	const t = JSON.parse(readFileSync(file, "utf8"));
	(index[t.module] ??= {})[t.function] = { samples: t.samples.length, cut: t.samples.filter(x => x.cut).length, threw: t.samples.filter(x => x.thrown).length };
}
writeFileSync(join(outDir, "index.json"), JSON.stringify(index, null, 1));
const fns = Object.values(index).reduce((n, m) => n + Object.keys(m).length, 0), all = Object.values(index).reduce((n, m) => n + Object.values(m).reduce((a, f) => a + f.samples, 0), 0);
console.log(JSON.stringify({ modules: Object.keys(index).length, functions: fns, samples: all }));
