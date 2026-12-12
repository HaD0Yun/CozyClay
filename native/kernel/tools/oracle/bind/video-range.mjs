#!/usr/bin/env node
// The kernel's video of a corpus document against the JS export's range (PORT-FULL.md line 5): `cozykernel video` over
// frames a..b at the export's size (1920 x 1080) and rate (24), then ffprobe -count_frames for the count, size and
// rate, and the video's frames at the captured frames of the range decoded to PNG beside the JS captures, for
// compare.mjs (line 4 per frame; the encoding's own loss is measured too, against the kernel's still of that frame).
//   node video-range.mjs --corpus <picture corpus> --doc <id> --out <dir> [--from a --to b] [--kernel <cozykernel>] [--tree <dir>]
// Writes <out>/<doc>.mp4, <out>/video/<doc>/<finish>-f<frame>.png, <out>/stills/<doc>/<finish>-f<frame>.png and
// <out>/<doc>.json (the answer, the probe, the times). The range defaults to the plan's first to last captured frame.
// The kernel is launched with the figure look the plan says the JS reference was launched with (its COZYCLAY_FIGURE, as
// run-js.mjs starts the Studio); `--look <name>` names another.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.corpus || !opt.doc || !opt.out) { console.error("usage: node video-range.mjs --corpus <dir> --doc <id> --out <dir> [--from a --to b] [--kernel <cozykernel>] [--tree <dir>] [--look name]"); process.exit(2); }
const HERE = dirname(fileURLToPath(import.meta.url));
const KERNEL = resolve(opt.kernel ?? join(HERE, "../../../target/release/cozykernel"));
const CORPUS = resolve(opt.corpus), OUT = resolve(opt.out), TREE = resolve(opt.tree ?? join(HERE, "../../../../.."));
const { readShotAuthoringDocument, createShotAuthoringDocument } = await import(join(TREE, "src/shot-authoring.js"));
const plan = JSON.parse(readFileSync(join(CORPUS, "plan.json"), "utf8"));
const d = plan.docs.find((x) => x.id === opt.doc);
if (!d) { console.error(`${opt.doc}: not in the plan`); process.exit(2); }
// the launch look of the reference (figure.js launchValue: the environment's COZYCLAY_FIGURE)
const env = { ...process.env }, look = opt.look ?? d.look ?? "";
if (look) env.COZYCLAY_FIGURE = look; else delete env.COZYCLAY_FIGURE;
const from = Number(opt.from ?? Math.min(...d.frames)), to = Number(opt.to ?? Math.max(...d.frames));
mkdirSync(OUT, { recursive: true });
// the file as the page holds it after opening (video-frames.mjs asOpened)
const doc = JSON.parse(readFileSync(join(CORPUS, "docs", `${d.id}.json`), "utf8"));
for (const scene of doc?.scenes?.scenes ?? []) { const sd = scene.shotDocument; if (sd && sd.version < 8) { const r = readShotAuthoringDocument(sd); if (r.state) scene.shotDocument = createShotAuthoringDocument(r.state); } }
const file = join(OUT, `${d.id}.cclayproject`);
writeFileSync(file, JSON.stringify(doc));
const mp4 = join(OUT, `${d.id}.mp4`);
const t0 = Date.now();
const made = spawnSync(KERNEL, ["video", file, "--out", mp4, "--from", String(from), "--to", String(to), "--view", "timeline", "--width", "1920", "--height", "1080", "--fps", "24"], { encoding: "utf8", env });
const ms = Date.now() - t0;
let answer = null; try { answer = JSON.parse(made.stdout.trim().split("\n").at(-1)); } catch { /* reported */ }
const probe = spawnSync("ffprobe", ["-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames,width,height,r_frame_rate", "-of", "json", mp4], { encoding: "utf8" });
let stream = null; try { stream = JSON.parse(probe.stdout).streams[0]; } catch { /* no video */ }
const want = { frames: to - from + 1, width: 1920, height: 1080, rate: "24/1" };
const got = stream ? { frames: Number(stream.nb_read_frames), width: stream.width, height: stream.height, rate: stream.r_frame_rate } : null;
const same = got && got.frames === want.frames && got.width === want.width && got.height === want.height && got.rate === want.rate;
// the captured frames inside the range: decoded from the video, and drawn as stills by the kernel
const finish = d.finish, inside = d.frames.filter((f) => f >= from && f <= to);
mkdirSync(join(OUT, "video", d.id), { recursive: true });
mkdirSync(join(OUT, "stills", d.id), { recursive: true });
for (const f of inside) {
	spawnSync("ffmpeg", ["-y", "-loglevel", "error", "-i", mp4, "-vf", `select=eq(n\\,${f - from})`, "-frames:v", "1", join(OUT, "video", d.id, `${finish}-f${f}.png`)]);
	const tmp = join(OUT, "tmp");
	spawnSync(KERNEL, ["frames", file, "--dir", tmp, "--from", String(f), "--to", String(f), "--view", "timeline", "--width", "1920", "--height", "1080"], { encoding: "utf8", env });
	const png = join(tmp, `frame-${String(f).padStart(6, "0")}.png`);
	if (existsSync(png)) renameSync(png, join(OUT, "stills", d.id, `${finish}-f${f}.png`));
	rmSync(tmp, { recursive: true, force: true });
}
const record = { doc: d.id, from, to, ms, exit: made.status, answer, want, got, same, captured: inside };
writeFileSync(join(OUT, `${d.id}.json`), JSON.stringify(record, null, "\t"));
console.log(JSON.stringify({ doc: d.id, frames: got?.frames ?? null, same, ms, renderer: answer?.renderer?.sign ?? null }));
process.exit(same ? 0 : 1);
