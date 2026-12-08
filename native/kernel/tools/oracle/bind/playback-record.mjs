#!/usr/bin/env node
// Lane bind-playback's reference for playback while playing (PORT-BIND.md "not recorded yet"): the JS Studio of this
// tree in a headless Chrome plays each document from frame 0 (Space, as a user starts it) and the page's own clock is
// read at every tick of the timeline's timer, with the shot camera on the next drawn frame.
//
//   node playback-record.mjs <docs dir> <furniture corpus> <out dir> [--port 5875] [--cdp 5876] [--ms 3000] [--only id]
//
// Documents: those of the furniture corpus (its plan.json), read from <docs dir>/<id>.json. Per document it writes
// <out>/<id>.json { id, setup, start, fps, startMs, ticks: [{ now, steps, frame }], draws: [{ frame, shot }] }:
//   start    the oracle state at frame 0 before play (page.js STATE)
//   startMs  the clock's start (motion/playback-clock.js createPlaybackClock's startMs): the performance.now() the
//            timeline's play effect read (the last one before its timer was made, or the one before that when the
//            playback telemetry also read the clock: analytics on)
//   ticks    each timer tick: the performance.now() the clock read, the frames it advanced, the playhead after
//   draws    the playhead store and the shot camera read on the animation frame after a tick (after R3F drew)
// Only page hooks and module exports are read; nothing in the page is changed but the timer and clock wrappers, which
// call through unchanged.
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { launch, open, settle, sleep } from "../screen/studio.mjs";
import { SETUP, STATE } from "../screen/page.js";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [docsDir, corpus, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const port = Number(opt("--port", 5875)), cdpPort = Number(opt("--cdp", 5876)), playMs = Number(opt("--ms", 3000)), only = opt("--only", null);
if (!docsDir || !corpus || !outDir) { console.error("usage: node playback-record.mjs <docs dir> <furniture corpus> <out dir> [--port] [--cdp] [--ms] [--only]"); process.exit(2); }
const studioUrl = `http://127.0.0.1:${port}/app/`;
const ids = JSON.parse(readFileSync(join(corpus, "plan.json"), "utf8")).map((d) => d.id).filter((id) => !only || id === only);
mkdirSync(outDir, { recursive: true });

const children = [], cleanups = [];
const stop = () => { for (const c of children) try { c.kill("SIGKILL"); } catch {} for (const f of cleanups) try { f(); } catch {} };
process.on("exit", stop);
const cdp = await launch({ cdpPort, children, cleanups });
await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });

// Wrappers: performance.now logs its answers while armed; a timer made while armed (the play effect's) logs the
// clock's reads inside each of its ticks and the playhead after, then reads the shot camera on the next frame.
const HOOK = `(async () => {
	const store = await import("/src/motion/playback-frame-store.js");
	const analytics = await import("/src/analytics.js");
	const pb = window.__pb = { armed: false, log: [], ticks: [], draws: [], timers: [], analytics: Boolean(analytics.analyticsActive()) };
	const now0 = performance.now.bind(performance);
	performance.now = function () { const v = now0(); if (pb.armed || pb.inTick) (pb.inTick ?? pb.log).push(v); return v; };
	const si = window.setInterval.bind(window);
	window.setInterval = function (cb, ms, ...rest) {
		if (!pb.armed || typeof cb !== "function") return si(cb, ms, ...rest);
		pb.armed = false;
		pb.timers.push({ ms, before: pb.log.slice(-4) });
		return si(function (...args) {
			pb.inTick = [];
			const before = store.playbackFrame();
			try { return cb.apply(this, args); } finally {
				const nows = pb.inTick; pb.inTick = null;
				const frame = store.playbackFrame();
				pb.ticks.push({ now: nows[0] ?? null, reads: nows.length, before, frame });
				requestAnimationFrame(() => {
					const cam = window.__cozyclay.shotCam;
					pb.draws.push({ tick: pb.ticks.length - 1, frame: store.playbackFrame(), shot: cam ? { position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), fov: cam.fov } : null });
				});
			}
		}, ms, ...rest);
	};
	return true;
})()`;

const log = [];
for (const id of ids) {
	const file = join(docsDir, `${id}.json`), out = join(outDir, `${id}.json`);
	if (existsSync(out) || !existsSync(file)) continue;
	try {
		await open(cdp, studioUrl, file);
		await cdp.evaluate("window.__cozyclay.scrub(0)");
		await settle(cdp, 4);
		const setup = await cdp.evaluate(SETUP), start = await cdp.evaluate(STATE);
		await cdp.evaluate(HOOK);
		await cdp.evaluate("document.activeElement && document.activeElement !== document.body && document.activeElement.blur && document.activeElement.blur(), window.__pb.armed = true, window.__pb.log = [], true");
		await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code: "Space", key: " ", windowsVirtualKeyCode: 32 });
		await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code: "Space", key: " ", windowsVirtualKeyCode: 32 });
		await sleep(playMs);
		const pb = await cdp.evaluate("(() => { const p = window.__pb; p.armed = false; return { timers: p.timers, ticks: p.ticks.slice(), draws: p.draws.slice(), analytics: p.analytics }; })()");
		await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", code: "Space", key: " ", windowsVirtualKeyCode: 32 });
		await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", code: "Space", key: " ", windowsVirtualKeyCode: 32 });
		const timer = pb.timers[0];
		if (!timer) throw new Error("play did not start a timer");
		const startMs = pb.analytics ? timer.before[timer.before.length - 2] : timer.before[timer.before.length - 1];
		const fps = 1000 / timer.ms;
		writeFileSync(out, JSON.stringify({ id, setup, start, fps, startMs, analytics: pb.analytics, ticks: pb.ticks, draws: pb.draws }));
		log.push({ id, ok: true, ticks: pb.ticks.length, draws: pb.draws.length });
		console.log(id, "ticks", pb.ticks.length, "draws", pb.draws.length, "last frame", pb.ticks.at(-1)?.frame);
	} catch (e) {
		log.push({ id, ok: false, error: String(e?.message ?? e).slice(0, 200) });
		console.log(id, "failed", String(e?.message ?? e).slice(0, 200));
	}
}
writeFileSync(join(outDir, `log-${Date.now()}.json`), JSON.stringify(log, null, 1));
stop();
process.exit(0);
