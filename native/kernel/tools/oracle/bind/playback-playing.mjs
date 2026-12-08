#!/usr/bin/env node
// Lane bind-playback's measure of playing: the recorded play runs (playback-record.mjs) against the kernel viewport's
// view.tick fed the same clock reads (cargo test -p cc-view, test `measure_playing` of page/slots/playback.rs).
//
//   node playback-playing.mjs <runs dir> <answers dir> [--run] [--report file.json]
//
// Per tick: the playhead after it and the frames it advanced, exactly. Per drawn frame read after a tick (the JS
// playhead store and the shot camera after R3F drew): when the playhead then is the tick's, the kernel's shot camera
// after that tick by PORT-FULL.md line 1 (position, quaternion, fov within 1e-5 relative).
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { diff } from "./playback-compare.mjs";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [runs, answers] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--") && argv[i - 1] !== "--run"));
const reportFile = opt("--report", null);
const kernel = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

if (argv.includes("--run")) {
	const t0 = Date.now();
	const r = spawnSync("cargo", ["test", "-j", "2", "--release", "-p", "cc-view", "--lib", "page::slots::playback::tests::measure_playing", "--", "--nocapture"], {
		cwd: kernel, env: { ...process.env, CC_BIND_PLAYING: resolve(runs), CC_BIND_PLAYING_OUT: resolve(answers) }, encoding: "utf8", maxBuffer: 1 << 26,
	});
	const line = (r.stdout ?? "").split("\n").find((l) => l.startsWith("{\"runs\""));
	if (r.status !== 0 || !line) { console.error(r.stderr?.slice(-4000)); process.exit(1); }
	console.log("kernel run", line, "wall ms", Date.now() - t0);
}

const count = { runs: 0, refused: 0, ticks: 0, ticksSame: 0, draws: 0, drawsCompared: 0, drawsSame: 0, drawsSkipped: 0 };
const kinds = {}, rows = [];
for (const name of readdirSync(runs).filter((n) => n.endsWith(".json") && !n.startsWith("log-")).sort()) {
	const js = JSON.parse(readFileSync(join(runs, name), "utf8"));
	const file = join(answers, name);
	if (!existsSync(file)) continue;
	const rs = JSON.parse(readFileSync(file, "utf8"));
	count.runs++;
	if (rs.refused) { count.refused++; rows.push({ id: js.id, refused: rs.refused }); continue; }
	const firsts = [];
	js.ticks.forEach((t, i) => {
		count.ticks++;
		const k = rs.ticks[i];
		const steps = t.frame - t.before;
		if (k && k.frame === t.frame) count.ticksSame++;
		else { kinds["tick:frame"] = (kinds["tick:frame"] ?? 0) + 1; firsts.push({ tick: i, js: t.frame, rust: k?.frame, jsSteps: steps, rustSteps: k?.steps }); }
	});
	for (const d of js.draws) {
		count.draws++;
		const t = js.ticks[d.tick], k = rs.ticks[d.tick];
		if (!t || !k || d.frame !== t.frame || k.frame !== d.frame || !d.shot) { count.drawsSkipped++; continue; }
		count.drawsCompared++;
		const dd = diff(d.shot, k.shot);
		if (!dd) count.drawsSame++;
		else { const kind = `shot:${dd.path.replace(/\[\d+\]/g, "[]")}`; kinds[kind] = (kinds[kind] ?? 0) + 1; firsts.push({ draw: d.tick, frame: d.frame, ...dd }); }
	}
	rows.push({ id: js.id, differ: firsts.slice(0, 5) });
}
const summary = { ...count, kinds };
console.log(JSON.stringify(summary, null, 1));
if (reportFile) writeFileSync(reportFile, JSON.stringify({ summary, rows }, null, 1));
