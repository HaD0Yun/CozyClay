#!/usr/bin/env node
// Joins the shard outputs of a told oracle (--shard i/n, one out dir each) into one out dir: the record folders
// (seq, pairs, img, meshes) are moved over and the index files joined in record order.
//   node join.mjs <out dir> <shard dir>...
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [out, ...shards] = process.argv.slice(2);
if (!out || !shards.length) { console.error("usage: node join.mjs <out dir> <shard dir>..."); process.exit(2); }
const index = [];
for (const s of shards) {
	for (const folder of ["seq", "pairs", "img", "meshes"]) {
		if (!existsSync(join(s, folder))) continue;
		mkdirSync(join(out, folder), { recursive: true });
		for (const f of readdirSync(join(s, folder))) if (!existsSync(join(out, folder, f))) renameSync(join(s, folder, f), join(out, folder, f));
	}
	index.push(...JSON.parse(readFileSync(join(s, "index.json"), "utf8")));
}
index.sort((a, b) => (a.k < b.k ? -1 : 1));
writeFileSync(join(out, "index.json"), JSON.stringify(index, null, 1));
console.log(JSON.stringify({ records: index.length, shards: shards.length }));
