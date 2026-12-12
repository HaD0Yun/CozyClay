#!/usr/bin/env node
// The kernel arm's video drawn again by this tree's cozykernel from the recorded runs' documents, against the Studio's
// video of the same document (the host lane's measure, 024d notes-host/tools/video-measure.mjs, on the same frames).
//   node video-host.mjs extract <runs dir> <corpus dir>
//       from <runs>/raw/<id>/project.json keeps only the document's drawing part (app, kind, version, form,
//       castStyle, scenes, resources) as <corpus>/<id>.cclayproject, and from the recorded videos the frame counts as
//       <corpus>/videos.json. No other field and no other file is read.
//   node video-host.mjs measure <runs dir> <corpus dir> <out dir> <sheets dir> [--kernel <cozykernel>]
//       per document: `cozykernel video --view timeline` at the recorded kernel video's size and count, then frames at
//       0.1, 0.5 and 0.9 of the Studio video read at 480 x 270 from both and compared by PORT-FULL.md line 4 (as the
//       host lane read them), and one sheet per frame (Studio left, kernel right). Writes <out>/video-host.json.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [mode, runs, corpus, out, sheets, ...rest] = process.argv.slice(2);
const HERE = dirname(fileURLToPath(import.meta.url));
const opt = {}; for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, "")] = rest[i + 1];
const KERNEL = resolve(opt.kernel ?? join(HERE, "../../../target/release/cozykernel"));
const probe = (file) => { const r = spawnSync("ffprobe", ["-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames,width,height,r_frame_rate", "-of", "json", file], { encoding: "utf8" }); try { const s = JSON.parse(r.stdout).streams[0]; return { frames: Number(s.nb_read_frames), width: s.width, height: s.height, rate: s.r_frame_rate }; } catch { return null; } };

if (mode === "extract") {
	mkdirSync(corpus, { recursive: true });
	const videos = {};
	for (const id of readdirSync(join(runs, "raw")).filter((d) => existsSync(join(runs, "raw", d, "video-kernel.mp4"))).sort()) {
		const doc = JSON.parse(readFileSync(join(runs, "raw", id, "project.json"), "utf8"));
		const keep = {};
		for (const k of ["app", "kind", "version", "form", "castStyle", "scenes", "resources"]) if (k in doc) keep[k] = doc[k];
		writeFileSync(join(corpus, `${id}.cclayproject`), JSON.stringify(keep));
		videos[id] = { studio: probe(join(runs, `${id}.mp4`)), kernel: probe(join(runs, "raw", id, "video-kernel.mp4")) };
	}
	writeFileSync(join(corpus, "videos.json"), JSON.stringify(videos, null, "\t"));
	console.log(JSON.stringify({ documents: Object.keys(videos).length, corpus }));
	process.exit(0);
}
if (mode !== "measure" || !out || !sheets) { console.error("usage: node video-host.mjs extract <runs> <corpus> | measure <runs> <corpus> <out> <sheets> [--kernel <bin>]"); process.exit(2); }
mkdirSync(out, { recursive: true }); mkdirSync(sheets, { recursive: true });
const W = 480, H = 270;
const frame = (file, n) => spawnSync("ffmpeg", ["-v", "error", "-i", file, "-vf", `select=eq(n\\,${n}),scale=${W}:${H}`, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], { maxBuffer: 1 << 26 }).stdout;
const videos = JSON.parse(readFileSync(join(corpus, "videos.json"), "utf8"));
const rows = [], runsOut = [];
for (const [id, v] of Object.entries(videos)) {
	const mp4 = join(out, `${id}.mp4`), k = v.kernel;
	const t0 = Date.now();
	const made = spawnSync(KERNEL, ["video", join(corpus, `${id}.cclayproject`), "--out", mp4, "--view", "timeline", "--from", "0", "--to", String(k.frames - 1), "--width", String(k.width), "--height", String(k.height), "--fps", "24"], { encoding: "utf8" });
	let answer = null; try { answer = JSON.parse(made.stdout.trim().split("\n").at(-1)); } catch { /* reported */ }
	const got = probe(mp4);
	runsOut.push({ id, ms: Date.now() - t0, exit: made.status, renderer: answer?.renderer ?? null, error: answer?.error ?? null, got, studio: v.studio, sameShape: Boolean(got && v.studio && got.frames === v.studio.frames && got.width === v.studio.width && got.height === v.studio.height && got.rate === v.studio.rate) });
	if (!got) continue;
	const studio = join(runs, `${id}.mp4`), ns = v.studio.frames, nk = got.frames;
	for (const at of [0.1, 0.5, 0.9]) {
		const n = Math.min(Math.floor(at * ns), ns - 1, nk - 1);
		const a = frame(studio, n), b = frame(mp4, n);
		if (a.length !== W * H * 3 || b.length !== W * H * 3) { rows.push({ id, n, error: "frame not read" }); continue; }
		let within = 0, sum = 0;
		for (let p = 0; p < W * H; p++) { const d = Math.max(Math.abs(a[3 * p] - b[3 * p]), Math.abs(a[3 * p + 1] - b[3 * p + 1]), Math.abs(a[3 * p + 2] - b[3 * p + 2])); sum += d; if (d <= 8) within++; }
		const share = within / (W * H), mean = sum / (W * H);
		rows.push({ id, n, share_within_8: Number(share.toFixed(4)), mean: Number(mean.toFixed(2)), pass: share >= 0.99 && mean <= 2 });
		const sheet = join(sheets, `${id}-f${String(n).padStart(4, "0")}.png`), ta = join(sheets, ".a.raw"), tb = join(sheets, ".b.raw");
		writeFileSync(ta, a); writeFileSync(tb, b);
		spawnSync("ffmpeg", ["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", `${W}x${H}`, "-i", ta, "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", `${W}x${H}`, "-i", tb, "-filter_complex", "hstack", "-frames:v", "1", sheet]);
		unlinkSync(ta); unlinkSync(tb);
	}
}
const summary = { videos: runsOut.length, sameShape: runsOut.filter((r) => r.sameShape).length, frames: rows.length, pass: rows.filter((r) => r.pass).length, medianMean: [...rows.map((r) => r.mean)].sort((a, b) => a - b)[Math.floor(rows.length / 2)], drawSeconds: runsOut.reduce((s, r) => s + r.ms, 0) / 1000 };
writeFileSync(join(out, "video-host.json"), JSON.stringify({ summary, runs: runsOut, rows }, null, "\t"));
console.log(JSON.stringify(summary));
