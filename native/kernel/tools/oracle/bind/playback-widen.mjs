#!/usr/bin/env node
// Widens lane bind-playback's play corpus where the recorded documents are thin: camera modes the corpus has none or
// few of over cast that walks by take v3 bodies. From each document of the furniture corpus with at least one shot,
// two variants are written, every other field as it is:
//   <id>-follow   every shot's camera in follow mode (keys and rails become follow: the follow subject's body path)
//   <id>-free     every rail shot without its aim (an aimless rail frames its subjects' bodies)
// The variants go to <out docs>/<id>.json and their ids to <out corpus>/plan.json, so playback-record.mjs records them
// as it records the furniture corpus:
//
//   node playback-widen.mjs <docs dir> <furniture corpus> <out docs> <out corpus>
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const [docsDir, corpus, outDocs, outCorpus] = process.argv.slice(2);
if (!docsDir || !corpus || !outDocs || !outCorpus) { console.error("usage: node playback-widen.mjs <docs dir> <furniture corpus> <out docs> <out corpus>"); process.exit(2); }
mkdirSync(outDocs, { recursive: true });
mkdirSync(outCorpus, { recursive: true });
const ids = JSON.parse(readFileSync(join(corpus, "plan.json"), "utf8")).map((d) => d.id);
const plan = [], counts = { follow: 0, free: 0 };
const variants = {
	follow: (camera) => (camera.mode === "follow" ? null : { ...camera, mode: "follow" }),
	free: (camera) => (camera.mode === "rail" && camera.aim ? (({ aim, ...rest }) => rest)(camera) : null),
};
for (const id of ids) {
	const file = join(docsDir, `${id}.json`);
	if (!existsSync(file)) continue;
	const project = JSON.parse(readFileSync(file, "utf8"));
	for (const [name, change] of Object.entries(variants)) {
		const copy = structuredClone(project);
		let changed = 0;
		for (const scene of copy.scenes?.scenes ?? []) {
			for (const shot of scene.shotDocument?.shots ?? []) {
				const next = change(shot.camera ?? { mode: "keys" });
				if (next) { shot.camera = next; changed++; }
			}
		}
		if (!changed) continue;
		writeFileSync(join(outDocs, `${id}-${name}.json`), JSON.stringify(copy));
		plan.push({ id: `${id}-${name}`, features: [name] });
		counts[name]++;
	}
}
writeFileSync(join(outCorpus, "plan.json"), JSON.stringify(plan, null, 1));
console.log(JSON.stringify(counts));
