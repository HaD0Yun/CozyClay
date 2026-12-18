// The screen corpus: project documents to replay gestures on. Reads earlier extracted corpora only (no run logs):
// the projects of the render corpus (.cclayproject, page arm and kernel arm) and the last document of each view-corpus
// session journal. Writes <out>/projects/<id>.cclayproject (identical documents once) and <out>/projects.json.
// Usage: node extract.mjs <earlier corpus root: render/ and view/> <out dir>
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [from, out] = process.argv.slice(2);
if (!from || !out) { console.error("usage: node extract.mjs <corpus root> <out dir>"); process.exit(2); }
mkdirSync(join(out, "projects"), { recursive: true });
const seen = new Map(), rows = [];
function keep(id, source, doc) {
	const text = JSON.stringify(doc);
	const hash = createHash("sha256").update(text).digest("hex").slice(0, 16);
	if (seen.has(hash)) return;
	seen.set(hash, id);
	writeFileSync(join(out, "projects", `${id}.cclayproject`), text);
	const scene = doc.scenes?.scenes?.find(s => s.id === doc.scenes?.activeSceneId) ?? doc.scenes?.scenes?.[0];
	rows.push({ id, source, hash, form: doc.form ?? null, objects: scene?.objects?.length ?? 0, characters: scene?.stage?.characters?.length ?? 0, shots: scene?.shotDocument?.shots?.length ?? 0, frameCount: scene?.shotDocument?.frameCount ?? 360 });
}
for (const arm of ["old", "new"]) {
	const dir = join(from, "render", arm);
	for (const name of readdirSync(dir).filter(n => n.endsWith(".cclayproject")).sort()) keep(`render-${arm}-${name.replace(/\.cclayproject$/, "")}`, `render/${arm}/${name}`, JSON.parse(readFileSync(join(dir, name), "utf8")));
}
const viewDir = join(from, "view");
for (const name of readdirSync(viewDir).filter(n => n.endsWith(".json")).sort()) {
	const session = JSON.parse(readFileSync(join(viewDir, name), "utf8"));
	const docs = (session.journal ?? []).filter(e => e && e.document).map(e => e.document);
	if (!docs.length) continue;
	keep(`view-${name.replace(/\.json$/, "").replace(/[^A-Za-z0-9-]+/g, "-")}`, `view/${name}`, docs[docs.length - 1]);
}
writeFileSync(join(out, "projects.json"), JSON.stringify(rows, null, 1));
const count = (k) => rows.reduce((n, r) => n + (r[k] ?? 0), 0);
console.log(JSON.stringify({ projects: rows.length, human: rows.filter(r => r.form === "human").length, box: rows.filter(r => r.form === "box").length, other: rows.filter(r => r.form !== "human" && r.form !== "box").length, objects: count("objects"), characters: count("characters"), shots: count("shots") }));
