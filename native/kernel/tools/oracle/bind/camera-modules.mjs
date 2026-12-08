#!/usr/bin/env node
// The camera modules the screen group did not port, called in Node on the shots of recorded documents: what the
// JS original answers (PORT-BIND.md, lane bind-camera). One JSON line per call { doc, module, fn, args, out } in
// <out>/camera-modules.jsonl. Generated ids (`<collection>-<time>-<n>`) are rewritten as `<collection>-#<n>` in
// order of appearance per call, so two runs give the same lines.
//
//   node camera-modules.mjs <out dir> <docs dir>...
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const cuts = await import(resolve(ROOT, "src/cuts.js"));
const move = await import(resolve(ROOT, "src/camera-move.js"));
const lens = await import(resolve(ROOT, "src/shot-lens.js"));
const [outDir, ...dirs] = process.argv.slice(2);
if (!outDir || !dirs.length) { console.error("usage: node camera-modules.mjs <out dir> <docs dir>..."); process.exit(2); }

const fresh = /\b([a-z][a-z-]*)-[0-9a-z]{6,}-(\d+)\b/g;
function stable(value) {
	const seen = new Map();
	const text = JSON.stringify(value === undefined ? null : value, (k, v) => (typeof v === "number" && !Number.isFinite(v) ? String(v) : v));
	return JSON.parse(text.replace(fresh, (m, kind) => { if (!seen.has(m)) seen.set(m, `${kind}-#${seen.size}`); return seen.get(m); }));
}
const lines = [];
const call = (doc, module, fn, f, args) => {
	let out;
	try { out = { value: stable(f(...args)) }; } catch (e) { out = { error: String(e?.message ?? e) }; }
	lines.push(JSON.stringify({ doc, module, fn, args: stable(args), out }));
};

let docs = 0;
for (const dir of dirs) for (const name of readdirSync(dir).filter((n) => /\.(json|cclayproject)$/.test(n) && !/requests|req-/.test(n)).sort()) {
	let doc; try { doc = JSON.parse(readFileSync(join(dir, name), "utf8")); } catch { continue; }
	const id = name.replace(/\.(json|cclayproject)$/, "");
	for (const scene of (doc.scenes ?? doc.scenesDocument)?.scenes ?? []) {
		const sd = scene.shotDocument; const shots = sd?.shots;
		if (!Array.isArray(shots) || !shots.length) continue;
		docs++;
		const fc = Number.isFinite(sd.frameCount) ? sd.frameCount : 240;
		const cast = (scene.stage?.characters ?? []).find((c) => !c.hidden);
		const subject = { x: Number(cast?.x) || 0, z: Number(cast?.z) || 0 };
		const filmback = { sensorId: scene.stage?.sensorId, aspectRatio: scene.stage?.shotAspect };
		const frames = [-1, 0, fc - 1, fc]; for (let f = 3; f < fc; f += 9) frames.push(f);
		for (const f of frames) {
			call(id, "cuts.js", "shotIndexAtFrame", cuts.shotIndexAtFrame, [shots, f]);
			call(id, "cuts.js", "cameraAtFrame", cuts.cameraAtFrame, [shots, subject, f, filmback]);
		}
		const mid = Math.floor(fc / 2);
		const framing = cuts.cameraAtFrame(shots, subject, mid, filmback) ?? shots[0].cameraKeys?.[0]?.framing ?? null;
		for (const s of shots) {
			const span = s.endFrame - s.startFrame;
			call(id, "cuts.js", "cutAtFrame", cuts.cutAtFrame, [shots, s.id, s.startFrame + Math.floor(span / 2), framing]);
			call(id, "cuts.js", "cutAtFrame", cuts.cutAtFrame, [shots, s.id, s.startFrame, framing]);
			for (const [edge, d] of [["start", 10], ["start", -10], ["end", 10], ["end", -10], ["middle", 0]]) call(id, "cuts.js", "resizeShot", cuts.resizeShot, [shots, s.id, edge, (edge === "end" ? s.endFrame : s.startFrame) + d, fc]);
			call(id, "cuts.js", "removeShot", cuts.removeShot, [shots, s.id]);
			for (const n of ["Renamed", "  spaced  ", "", 7]) call(id, "cuts.js", "renameShot", cuts.renameShot, [shots, s.id, n]);
			for (const d of [15, -15, fc]) call(id, "cuts.js", "reorderShot", cuts.reorderShot, [shots, s.id, s.startFrame + d, fc]);
			call(id, "cuts.js", "duplicateShot", cuts.duplicateShot, [shots, s.id, fc]);
			call(id, "cuts.js", "duplicateShot", cuts.duplicateShot, [shots, s.id, fc * 2]);
			const keys = s.cameraKeys ?? [];
			if (keys.length) {
				call(id, "cuts.js", "moveCameraKey", cuts.moveCameraKey, [keys, keys[0].id, keys[0].frame + 3]);
				if (keys.length > 1) call(id, "cuts.js", "moveCameraKey", cuts.moveCameraKey, [keys, keys[0].id, keys[1].frame]);
				call(id, "cuts.js", "removeCameraKey", cuts.removeCameraKey, [keys, keys[keys.length - 1].id]);
				call(id, "camera-move.js", "cameraMoveAt", move.cameraMoveAt, [keys, subject, s.startFrame + Math.floor(span / 3), filmback]);
				call(id, "shot-lens.js", "shotWithLens", lens.shotWithLens, [s, keys[0].frame, 30, 50]);
			}
			call(id, "shot-lens.js", "shotWithLens", lens.shotWithLens, [s, s.startFrame + 1, 42, 35]);
			if (keys.length > 1) {
				const segs = [];
				for (let i = 0; i + 1 < keys.length; i++) {
					const seg = move.classifyMove(keys[i].framing, keys[i + 1].framing, subject, { durationS: (keys[i + 1].frame - keys[i].frame) / 24, sensorId: filmback.sensorId, aspectRatio: filmback.aspectRatio });
					segs.push(seg);
					call(id, "camera-move.js", "classifyMove", move.classifyMove, [keys[i].framing, keys[i + 1].framing, subject, { durationS: (keys[i + 1].frame - keys[i].frame) / 24, sensorId: filmback.sensorId, aspectRatio: filmback.aspectRatio }]);
					call(id, "camera-move.js", "moveSlate", move.moveSlate, [seg]);
					for (const t of [0, 0.25, 0.5, 1]) call(id, "camera-move.js", "interpolateFraming", (a, b, an, tt, fb) => move.interpolateFraming(a, b, an, tt, undefined, fb), [keys[i].framing, keys[i + 1].framing, subject, t, filmback]);
				}
				call(id, "camera-move.js", "moveSequenceSlate", move.moveSequenceSlate, [segs]);
				call(id, "camera-move.js", "moveSequencePhrase", move.moveSequencePhrase, [segs]);
			}
		}
		for (const f of [0, mid, fc - 1]) call(id, "cuts.js", "addShotAtFrame", cuts.addShotAtFrame, [shots, f, fc, framing]);
		call(id, "cuts.js", "appendShotGrowingTake", cuts.appendShotGrowingTake, [shots, fc, framing, fc + 200]);
		call(id, "cuts.js", "appendShotGrowingTake", cuts.appendShotGrowingTake, [shots, fc, framing, fc]);
		for (const p of Object.keys(move.CAMERA_PRESETS)) {
			call(id, "camera-move.js", "cameraPresetFraming", move.cameraPresetFraming, [p, { ...subject, height: 1.49 }, filmback]);
			call(id, "camera-move.js", "cameraPresetFraming", move.cameraPresetFraming, [p, {}, {}]);
		}
		if (framing) call(id, "camera-move.js", "captureFraming", move.captureFraming, [framing]);
	}
}
for (const a of [0, 1, -1, 3.2, -3.2, 6.3, Math.PI, -Math.PI]) for (const b of [0, 2, -2, 6.28]) call("-", "camera-move.js", "shortestArc", move.shortestArc, [a, b]);
for (const t of [0, 0.1, 0.5, 0.9, 1, -0.5, 1.5]) call("-", "camera-move.js", "easeInOut", move.easeInOut, [t]);
mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, "camera-modules.jsonl"), lines.join("\n") + "\n");
const by = {}; for (const l of lines) { const { fn, out } = JSON.parse(l); by[fn] = by[fn] ?? { calls: 0, errors: 0 }; by[fn].calls++; if (out.error) by[fn].errors++; }
writeFileSync(join(outDir, "camera-modules-count.json"), JSON.stringify({ docs, calls: lines.length, by }, null, 1));
console.log(JSON.stringify({ docs, calls: lines.length, by }));
