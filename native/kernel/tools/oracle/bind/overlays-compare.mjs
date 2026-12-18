#!/usr/bin/env node
// The overlays' measure (lane page-overlays): the session's draw (crate cc-viewport example overlays-list) against
// the JS viewport's draw of the same show (overlays-record.mjs), by PORT-FULL.md line 1 (numbers within 1e-5
// relative; strings, booleans, null and key sets exactly).
//
// Overlay items are the draw's items an overlay adds: the ghosts' skinned meshes and their depth twins (layer 5,
// SkinnedMesh), the carried records' copies (layer 5 meshes at the slots' render orders 40..63), the draft label (a Sprite at render order 1000), the physics overlay's meshes (layer 8, render order
// 70 or 71). They are compared whole, item by item in draw order; each shown slot's bones (its rig's bone world
// matrices in traverse order) against the JS slot's; the ghost entries and the draft state as numbers; the physics
// overlay's drawn parts (`overlay.last`: com, support, arcs, trails) where the session answers them. The rest of the
// draw (the document and the furniture) is counted apart: its item count only (session-compare.mjs measures it).
//
//   node overlays-compare.mjs <js dir> <session dir> [--report file.json]
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [jsDir, rsDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const reportFile = opt("--report", null), tol = 1e-5;

function diff(x, y, path = "") {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : { path, a: x, b: y };
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : { path, a: x, b: y };
		return Math.abs(x - y) <= tol * Math.max(1, Math.abs(x), Math.abs(y)) ? null : { path, a: x, b: y };
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : { path, a: x, b: y };
	if (Array.isArray(x) !== Array.isArray(y)) return { path, a: "array/object", b: "object/array" };
	if (Array.isArray(x)) {
		if (x.length !== y.length) return { path: `${path}.length`, a: x.length, b: y.length };
		for (let i = 0; i < x.length; i++) { const d = diff(x[i], y[i], `${path}[${i}]`); if (d) return d; }
		return null;
	}
	const kx = Object.keys(x).filter((k) => x[k] !== undefined).sort(), ky = Object.keys(y).filter((k) => y[k] !== undefined).sort();
	if (kx.join("\0") !== ky.join("\0")) return { path: `${path}{keys}`, a: kx.filter((k) => !ky.includes(k)), b: ky.filter((k) => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`); if (d) return d; }
	return null;
}

const overlayKind = (it) => {
	if (it.layers === 32 && it.kind === "SkinnedMesh") return "ghost";
	// a carried record's copy in a slot (ghost-set.js fillProps): its matcap mesh and depth twin at a slot's orders
	if (it.layers === 32 && it.kind === "Mesh" && it.renderOrder >= 40 && it.renderOrder < 64 && !Object.keys(it.owner ?? {}).length && ["MeshMatcapMaterial", "MeshBasicMaterial"].includes(it.materials?.[0]?.type)) return "prop";
	if (it.kind === "Sprite" && it.renderOrder === 1000 && it.layers === 32) return "label";
	if (it.layers === 8 && (it.renderOrder === 70 || it.renderOrder === 71)) return "physics";
	return null;
};
const kindOfShow = (show) => (show.startsWith("ghosts") ? "ghosts" : show.startsWith("physics") ? "physics" : show === "draft" ? "draft" : "rest");
// the first differing field's family (`[3].world[12]` -> world)
const family = (path) => (path.match(/^\[\d+\]\.(\w+)/)?.[1] ?? path.replace(/\[\d+\]/g, "[]").split(".").slice(0, 2).join("."));

const count = {};
const kinds = {}, examples = [];
const figures = { shows: 0, same: 0, items: 0, itemsSame: 0 };
const bump = (o, k, n = 1) => { o[k] = (o[k] ?? 0) + n; };
const note = (key, ex) => { bump(kinds, key); if (examples.filter((e) => e.key === key).length < 3) examples.push({ key, ...ex }); };

for (const doc of readdirSync(jsDir).filter((d) => existsSync(join(jsDir, d, "done.json"))).sort()) {
	for (const name of readdirSync(join(jsDir, doc)).filter((n) => n.endsWith(".json") && n !== "done.json").sort()) {
		const rsFile = join(rsDir, doc, name);
		const js = JSON.parse(readFileSync(join(jsDir, doc, name), "utf8"));
		const kind = kindOfShow(js.show);
		const c = (count[kind] ??= { shows: 0, same: 0, different: 0, jsDrawn: 0, overlayItems: 0, overlayItemsSame: 0, docCountSame: 0, bones: 0, bonesSame: 0 });
		c.shows++;
		if (!existsSync(rsFile)) { c.different++; note(`${kind}: no session output`, { doc, show: js.show }); continue; }
		const rs = JSON.parse(readFileSync(rsFile, "utf8"));
		const jsItems = js.draw.items ?? [], rsItems = rs.draw.items ?? [];
		const jsOver = jsItems.filter(overlayKind), rsOver = rsItems.filter(overlayKind);
		const jsRest = jsItems.length - jsOver.length, rsRest = rsItems.length - rsOver.length;
		if (jsRest === rsRest) c.docCountSame++;
		if (jsOver.length) c.jsDrawn++;
		c.overlayItems += jsOver.length;
		const problems = [];
		if (jsOver.length && !rsOver.length) problems.push([`${kind}: not drawn`, {}]);
		else if (jsOver.length !== rsOver.length) problems.push([`${kind}: overlay item count`, { a: jsOver.length, b: rsOver.length }]);
		else {
			jsOver.forEach((it, i) => {
				let rsIt = rsOver[i], jsIt = it;
				// a carried record's copy shares the record's geometry: the session's document record of a sculpt part has
				// no geometry summary (the scene lane's summary, session-compare.mjs); counted, the rest compared
				if (overlayKind(it) === "prop" && rsIt?.geometry === null && it.geometry !== null) { bump(kinds, `${kind}: prop geometry summary null (the document's record)`); jsIt = { ...it, geometry: null }; }
				const d = diff(jsIt, rsIt, `[${i}]`);
				if (!d) c.overlayItemsSame++;
				else problems.push([`${kind}: item ${overlayKind(it)} ${family(d.path)}`, d]);
			});
		}
		// the overlays' own numbers
		const o = js.overlay ?? {}, r = rs.overlay ?? {};
		if (kind === "ghosts" && o.ghosts?.shown) {
			const d = diff(o.ghosts.entries, r.ghosts?.entries ?? []);
			if (d) problems.push(["ghosts: entries", d]);
			const jsBones = o.ghosts.slots.filter((s) => s.visible).map((s) => s.bones), rsBones = r.ghosts?.bones ?? [];
			jsBones.forEach((b, i) => { c.bones++; const d = diff(b, rsBones[i] ?? null); if (!d) c.bonesSame++; else problems.push(["ghosts: slot bones", { slot: i, ...d }]); });
		}
		if (kind === "draft" && o.draft?.on) {
			const d = diff(o.draft.state, r.draft?.state ?? null);
			if (d) problems.push(["draft: state", d]);
			c.bones++;
			const db = diff(o.draft.slot?.bones ?? null, r.draft?.bones?.[0] ?? null);
			if (!db) c.bonesSame++; else problems.push(["draft: slot bones", db]);
		}
		if (kind === "physics" && o.physics?.drawn) {
			const d = diff(o.physics.drawn, r.physics?.drawn ?? null);
			if (d) problems.push(["physics: drawn parts", { path: d.path }]);
		}
		// the figures: the drawn look of every rig character (owner characterPick), compared without materials (the
		// session writes a document item's materials as their type only, session-compare.mjs)
		const fig = (items) => items.filter((it) => !overlayKind(it) && it.owner?.characterPick !== undefined).map(({ materials, ...rest }) => rest);
		const jsFig = fig(jsItems), rsFig = fig(rsItems);
		figures.shows++; figures.items += jsFig.length;
		if (jsFig.length !== rsFig.length) note("figure: item count", { doc, show: js.show, look: js.look, a: jsFig.length, b: rsFig.length });
		else {
			let all = true;
			jsFig.forEach((it, i) => { const d = diff(it, rsFig[i], `[${i}]`); if (!d) figures.itemsSame++; else { all = false; bump(kinds, `figure: ${family(d.path)}`); if (examples.filter((e) => e.key === "figure").length < 3) examples.push({ key: "figure", doc, show: js.show, look: js.look, ...d }); } });
			if (all) figures.same++;
		}
		if (jsRest !== rsRest) note(`${kind}: other items' count (not an overlay)`, { doc, show: js.show, a: jsRest, b: rsRest });
		if (problems.length) { c.different++; for (const [key, ex] of problems.slice(0, 1)) note(key, { doc, show: js.show, ...ex }); for (const [key] of problems.slice(1)) bump(kinds, `${key} (after the first)`); }
		else c.same++;
	}
}
const report = { count, figures, kinds, examples };
console.log(JSON.stringify({ count, figures, kinds }, null, 1));
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
