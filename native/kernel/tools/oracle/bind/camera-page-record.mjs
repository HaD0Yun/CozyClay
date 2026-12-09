#!/usr/bin/env node
// What the JS answers for the camera modules bind-camera left (PORT-BIND.md, lane page-camera): camera-travel.js
// (travelSpan, planTravel, travelTrack, travelChecks), camera-performance.js (framingFromCamera,
// cameraPerformanceKeys, createCameraPerformance driven step by step) and the rail take and navigation lock state
// machines of use-rail-recording.jsx and controls.jsx (driven step by step through the same arithmetic the hooks run).
// Called in Node on the scenes of recorded documents whose characters hold an installed take (compiled as frame_shot
// compiles them: commands/shot-held.js compiledSubjects).
//
// Writes <out>/subjects.jsonl (one line per compiled subject set: the joints per frame and the boxes objectsAt gives,
// what the kernel reads instead of the compile) and <out>/calls.jsonl (one line per call: { doc, fn, args, out }; an
// argument `{ "$out": key }` is that subject set). No request text is read: only scenes, objects and takes.
//
//   node camera-page-record.mjs <out dir> <docs dir>...
import { closeSync, mkdirSync, openSync, readdirSync, readFileSync, writeFileSync, writeSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
// the JS originals (src/camera-travel.js, src/camera-performance.js) were deleted once bound: CC_JS_ROOT names a
// checkout of the base (148f70a2) that still has them
const JS = process.env.CC_JS_ROOT ? resolve(process.env.CC_JS_ROOT) : ROOT;
const travel = await import(resolve(JS, "src/camera-travel.js"));
const perf = await import(resolve(JS, "src/camera-performance.js"));
const { compiledSubjects } = await import(resolve(ROOT, "src/commands/shot-held.js"));
const { castAimPoint } = await import(resolve(ROOT, "src/camera-direction.js"));
const { solidsOf } = await import(resolve(ROOT, "src/solid-shape.js"));
const { FRAMING_ANGLES, FRAMING_FRACTIONS, FRAMING_LEVELS } = await import(resolve(ROOT, "src/studio-agent-commands.js"));
const { focalMmToFov } = await import(resolve(ROOT, "src/shot.js"));
const { defaultRailRange } = await import(resolve(ROOT, "src/camera-rail-schedule.js"));
const { smoothAim, aimRadiansPerPixel } = await import(resolve(ROOT, "src/rail-aim-feel.js"));

const [outDir, ...dirs] = process.argv.slice(2);
if (!outDir || !dirs.length) { console.error("usage: node camera-page-record.mjs <out dir> <docs dir>..."); process.exit(2); }
const LIMIT = Number(process.env.CC_PAGE_CAMERA_DOCS ?? Infinity);
const FPS = 24, DEG = Math.PI / 180;

let seed = 24;
const rand = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const plainNumbers = value => JSON.parse(JSON.stringify(value === undefined ? null : value, (k, v) => (typeof v === "number" && !Number.isFinite(v) ? String(v) : v)));
mkdirSync(outDir, { recursive: true });
const subjectsFile = openSync(join(outDir, "subjects.jsonl"), "w");
let subjectCount = 0;
const subjects = { push: line => { writeSync(subjectsFile, line + "\n"); subjectCount++; } }, calls = [], times = {};
const call = (doc, fn, f, args, shown = args) => {
	let out;
	const t0 = performance.now();
	try { out = { value: plainNumbers(f(...args)) }; } catch (e) { out = { error: String(e?.message ?? e) }; }
	times[fn] = (times[fn] ?? 0) + performance.now() - t0;
	calls.push(JSON.stringify({ doc, fn, args: plainNumbers(shown), out }));
	return out;
};

/** The boxes objectsAt gives, kept as the sight line reads them. */
const boxesOf = boxes => Object.fromEntries(Object.entries(boxes ?? {}).map(([id, b]) => [id, b ? { pos: b.pos, R: b.R, half: b.half, ...(b.ignore ? { ignore: true } : {}), ...(b.carried ? { carried: true } : {}) } : b]));
function keep(key, out, frameCount) {
	const sets = [], index = new Map(), at = [];
	for (let f = 0; f < frameCount; f++) {
		const text = JSON.stringify(boxesOf(out.ctx.objectsAt(f)));
		if (!index.has(text)) { index.set(text, sets.length); sets.push(JSON.parse(text)); }
		at.push(index.get(text));
	}
	// the joints as little-endian float64, base64: [frame][joint][xyz], with the joint count of each frame
	const counts = out.frames.map(fr => fr.s.P.length), flat = new Float64Array(out.frames.flatMap(fr => fr.s.P.flatMap(p => [p[0], p[1], p[2]])));
	subjects.push(JSON.stringify({ key, f0: out.f0 ?? 0, counts, P: Buffer.from(flat.buffer).toString("base64"), boxSets: sets, boxAt: at }));
}

/** solids counted: how often a solid's own shape let a sight line through its box. */
let solidPass = 0, solidCalls = 0;
const counted = solids => Object.fromEntries(Object.entries(solids).map(([id, s]) => [id, { hits: (box, eye, p) => { solidCalls++; const h = s.hits(box, eye, p); if (!h) solidPass++; return h; } }]));

let docs = 0, scenesUsed = 0;
const solidTouched = new Set();
for (const dir of dirs) for (const name of readdirSync(dir).filter(n => /\.(json|cclayproject)$/.test(n) && !/requests|req-/.test(n)).sort()) {
	if (docs >= LIMIT) break;
	let doc; try { doc = JSON.parse(readFileSync(join(dir, name), "utf8")); } catch { continue; }
	docs++;
	const id = name.replace(/\.(json|cclayproject)$/, "");
	for (const [sceneIndex, scene] of ((doc.scenes ?? doc.scenesDocument)?.scenes ?? []).entries()) {
		const sd = scene.shotDocument, shots = Array.isArray(sd?.shots) ? sd.shots : [];
		const frameCount = Number.isFinite(sd?.frameCount) ? sd.frameCount : 240;
		const characters = scene.stage?.characters ?? [], objects = scene.objects ?? [];
		const aspect = scene.stage?.shotAspect > 0 ? scene.stage.shotAspect : 16 / 9, filmback = { sensorId: scene.stage?.sensorId, aspectRatio: aspect };
		// camera-performance.js over the shots' keyed framings
		for (const shot of shots) {
			const framings = (shot.cameraKeys ?? []).map(k => k.framing).filter(Boolean);
			for (const f of framings.slice(0, 2)) {
				const camera = { position: { x: f.pos?.x, y: f.pos?.y, z: f.pos?.z }, fov: f.fovDeg };
				call(id, "framingFromCamera", perf.framingFromCamera, [camera, { yaw: f.yaw, pitch: f.pitch }]);
			}
			call(id, "framingFromCamera", perf.framingFromCamera, [{ position: { x: 0, y: 1, z: 2 }, fov: NaN }, { yaw: 0, pitch: 0 }]);
			call(id, "framingFromCamera", perf.framingFromCamera, [null, { yaw: 0, pitch: 0 }]);
			if (!framings.length) continue;
			const range = { startFrame: shot.startFrame, endFrame: shot.endFrame, fps: FPS };
			const seconds = (shot.endFrame - shot.startFrame) / FPS;
			for (const density of [0.5, 1, 3]) {
				const n = Math.max(1, Math.round(seconds * FPS * density * rand()));
				const samples = Array.from({ length: n }, (_, k) => ({ seconds: (k / n) * seconds * (0.8 + 0.5 * rand()), framing: framings[k % framings.length] }));
				if (density === 3) samples.splice(1, 0, { seconds: NaN, framing: framings[0] }, { seconds: 1, framing: null }, null);
				call(id, "cameraPerformanceKeys", perf.cameraPerformanceKeys, [samples, range]);
			}
			call(id, "cameraPerformanceKeys", perf.cameraPerformanceKeys, [[], range]);
			call(id, "cameraPerformanceKeys", perf.cameraPerformanceKeys, [[{ seconds: 0, framing: framings[0] }], { ...range, fps: 0 }]);
			call(id, "cameraPerformanceKeys", perf.cameraPerformanceKeys, [[{ seconds: 0, framing: framings[0] }], { startFrame: shot.endFrame, endFrame: shot.startFrame - 1 }]);
			// a long take: over 600 frames, retimed
			const long = Array.from({ length: 900 }, (_, k) => ({ seconds: k / FPS, framing: framings[k % framings.length] }));
			call(id, "cameraPerformanceKeys", perf.cameraPerformanceKeys, [long, { startFrame: shot.startFrame, endFrame: shot.startFrame + 1000 }]);
			// createCameraPerformance step by step: the clock and the sample are the steps' own
			const steps = [];
			let t = 10 + rand();
			steps.push({ op: "tick", now: t, framing: framings[0] });
			steps.push({ op: "stop", now: t, framing: framings[0] });
			steps.push({ op: "start", range, now: t, framing: rand() < 0.15 ? null : framings[0] });
			steps.push({ op: "start", range, now: t, framing: framings[0] });
			for (let k = 0; k < 40; k++) { t += 0.01 + 0.06 * rand(); steps.push({ op: "tick", now: t, framing: rand() < 0.1 ? null : framings[k % framings.length] }); }
			if (rand() < 0.2) steps.push({ op: "cancel", now: t });
			t += 0.03;
			steps.push({ op: "stop", now: t, framing: framings.at(-1) });
			steps.push({ op: "active", now: t });
			call(id, "cameraPerformanceRun", runPerformance, [steps]);
		}
		// the rail take (use-rail-recording.jsx) over the rail shots: the mouse moves the target, the tick filters it
		for (const shot of shots.filter(s => s.camera?.mode === "rail")) {
			const k0 = (shot.cameraKeys ?? [])[0]?.framing;
			const initial = { yaw: k0?.yaw ?? 0.3, pitch: k0?.pitch ?? -0.1 };
			for (const sensitivity of [1, 7, 40]) for (const smoothing of [0, 0.2, 1]) {
				const steps = [];
				for (let frame = 0; frame < 48; frame++) {
					const moves = Math.floor(rand() * 3);
					for (let m = 0; m < moves; m++) steps.push({ op: "move", dx: Math.round((rand() - 0.5) * 80), dy: Math.round((rand() - 0.5) * 60) });
					steps.push({ op: "tick", local: frame + (rand() < 0.15 ? 1 : 0) + Math.floor(frame / 12) });
				}
				call(id, "railTakeRun", runRailTake, [{ initial, perPixel: aimRadiansPerPixel({ sensitivity }), smoothing, start: 0, end: 60, fps: FPS }, steps]);
			}
		}
		// camera-travel.js over the characters with an installed take, alone and together
		const takers = characters.filter(c => c.motionTake?.schema === "cozyclay.take.v3" && c.motionTake.spec && !c.hidden);
		if (!takers.length) continue;
		const raw = { characters, frameCount, filmback, objects };
		const ports = { state: () => ({ objects }), storeDomain: kind => (kind === "motion" ? { motionFor: cid => characters.find(c => c.id === cid)?.motionTake } : null) };
		const sets = takers.map(c => [c.id]);
		if (takers.length > 1) sets.push(takers.slice(0, 4).map(c => c.id));
		let used = false;
		for (const ids of sets) {
			let compiled;
			try { compiled = compiledSubjects(ids, raw, ports, true); } catch { compiled = null; }
			const out = compiled?.out;
			if (!out) continue;
			used = true;
			const key = `${id}#${sceneIndex}#${ids.join("+")}`;
			keep(key, out, frameCount);
			const ref = { $out: key };
			const cast = { characters, objects, shots, frameCount, fps: FPS, clipOf: () => null };
			const aimTable = {};
			const aimAtFrame = frame => {
				if (frame in aimTable) return aimTable[frame] ?? undefined;
				const at = ids.slice(0, 4).map(cid => castAimPoint(cid, frame, cast)), mean = axis => at.reduce((s, p) => s + p[axis], 0) / at.length;
				const value = at.every(Boolean) ? { x: mean("x"), y: mean("y"), z: mean("z") } : undefined;
				aimTable[frame] = value ?? null;
				return value;
			};
			const solidsReal = solidsOf(objects), solids = counted(solidsReal), solidNames = Object.keys(solidsReal);
			const ranges = shots.length ? shots.map(s => [s.startFrame, s.endFrame]) : [[0, frameCount - 1]];
			for (const [first, last] of ranges.slice(0, 3)) {
				if (!(last >= first)) continue;
				const frames = Array.from({ length: last - first + 1 }, (_, k) => first + k);
				const framesRef = { $frames: [first, last] };
				call(id, "travelSpan", travel.travelSpan, [out, frames], [ref, framesRef]);
				const intents = [["wide shot", "profile", "left", "eye", 35], ["medium shot", "front three-quarter", "right", "hip", 50], ["extreme wide shot", "back", "left", "high", 24], ["close-up", "rear three-quarter", "right", "low", 85]];
				for (const [size, view, side, level, focalMm] of intents) {
					const fov = focalMmToFov(focalMm, filmback.sensorId, aspect);
					const base = { tanV: Math.tan(fov / 2), aspect, fraction: FRAMING_FRACTIONS[size], levelShare: FRAMING_LEVELS[level], turnDeg: (side === "right" ? -1 : 1) * FRAMING_ANGLES[view], fps: FPS, limit: 240, maxHeight: 60 };
					for (const [solidKind, aimed] of [["box", false], ["shape", true]]) {
						const before = solidPass;
						const opts = { ...base, solids: solidKind === "box" ? {} : solids, ...(aimed ? { aimAt: aimAtFrame } : {}) };
						const shownOpts = { ...base, solids: { $solids: solidKind === "box" ? [] : solidNames }, ...(aimed ? { aims: Object.fromEntries(frames.map(f => [f, aimAtFrame(f) ?? null])) } : {}) };
						const answer = call(id, "planTravel", travel.planTravel, [out, frames, opts], [ref, framesRef, shownOpts]);
						const solidUsed = solidPass > before;
						if (solidUsed) solidTouched.add(calls.length - 1);
						const plan = answer.value;
						if (!plan?.travels) continue;
						const n = frames.length;
						const shot = { id: "shot-travel", startFrame: first, endFrame: last, subjectIds: ids, cameraKeys: [],
							camera: { mode: "rail", cameraRail: plan.points, focalMm, aim: { ids: ids.slice(0, 4) }, dollyTiming: plan.dollyTiming, railFollow: defaultRailRange(n),
								craneHeight: { points: typeof plan.height === "number" ? [{ t: 0, height: plan.height }, { t: 1, height: plan.height }] : plan.height } } };
						const aimTrack = {};
						const aimAt = (cid, f) => { const k = `${cid}|${f}`; if (!(k in aimTrack)) aimTrack[k] = castAimPoint(cid, f, cast) ?? null; return aimTrack[k] ?? undefined; };
						const trackArgs = { shot, frameCount, fps: FPS, aimAt, filmback, fovDeg: fov / DEG };
						const track = call(id, "travelTrack", travel.travelTrack, [trackArgs], [{ ...trackArgs, aimAt: null }]);
						// the aim points travelTrack asked for, as the page hands them
						const shownTrack = { ...trackArgs, aimAt: aimTrack };
						calls[calls.length - 1] = JSON.stringify({ ...JSON.parse(calls[calls.length - 1]), args: plainNumbers([shownTrack]) });
						if (!track.value) continue;
						const checkBefore = solidPass, trackLine = calls.length - 1;
						call(id, "travelChecks", travel.travelChecks, [out, track.value, { aspect, solids: solidKind === "box" ? {} : solids }], [ref, { $line: trackLine }, { aspect, solids: { $solids: solidKind === "box" ? [] : solidNames } }]);
						if (solidPass > checkBefore) solidTouched.add(calls.length - 1);
					}
				}
			}
		}
		if (used) scenesUsed++;
	}
}
/** createCameraPerformance driven by steps: the clock and the camera sample come from each step; each step's answer. */
function runPerformance(steps) {
	let clock = 0, framing = null;
	const raf = globalThis.requestAnimationFrame, caf = globalThis.cancelAnimationFrame;
	let tick = null;
	globalThis.requestAnimationFrame = f => { tick = f; return 1; };
	globalThis.cancelAnimationFrame = () => { tick = null; };
	try {
		const walk = perf.createCameraPerformance({ now: () => clock, sample: () => framing });
		return steps.map(step => {
			clock = step.now;
			framing = step.framing ?? null;
			if (step.op === "start") return walk.start(step.range);
			if (step.op === "tick") { const f = tick; tick = null; f?.(); return walk.active; }
			if (step.op === "stop") return walk.stop();
			if (step.op === "cancel") { walk.cancel(); return null; }
			return walk.active;
		});
	} finally {
		globalThis.requestAnimationFrame = raf;
		globalThis.cancelAnimationFrame = caf;
	}
}

/** use-rail-recording.jsx's take arithmetic over a running take: `move` is the locked mousemove handler, `tick` the
 * frame's filter and the samples it keeps (the camera is not read: only the angles the take keeps). Answers per step
 * the shown angles, and at the end the samples and whether the take finished (saved) at its last frame. */
function runRailTake(take0, steps) {
	const PITCH_LIMIT = 85 * Math.PI / 180;
	const take = { ...take0, yaw: take0.initial.yaw, pitch: take0.initial.pitch, target: { ...take0.initial }, filtered: null, samples: [], done: null };
	const shown = [];
	for (const step of steps) {
		if (take.done) break;
		if (step.op === "move") {
			take.target.yaw -= step.dx * take.perPixel;
			take.target.pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, take.target.pitch - step.dy * take.perPixel));
			continue;
		}
		const local = step.local;
		if (local < take.start || local > take.end) { take.done = "discarded"; break; }
		const offset = local - take.start;
		const seconds = take.filtered !== null ? (offset - take.filtered) / Math.max(1, take.fps ?? 24) : 0;
		({ yaw: take.yaw, pitch: take.pitch } = smoothAim(take, take.target, seconds, take.smoothing));
		take.filtered = offset;
		const now = { yaw: take.yaw, pitch: take.pitch }, from = take.samples.length - 1, last = take.samples[from] ?? now;
		for (let at = from + 1; at < offset; at += 1) {
			const k = (at - from) / (offset - from);
			take.samples[at] = { yaw: last.yaw + (now.yaw - last.yaw) * k, pitch: last.pitch + (now.pitch - last.pitch) * k };
		}
		take.samples[offset] = now;
		shown.push([take.yaw, take.pitch]);
		if (local === take.end) take.done = "saved";
	}
	return { shown, samples: take.samples, done: take.done };
}

closeSync(subjectsFile);
writeFileSync(join(outDir, "calls.jsonl"), calls.join("\n") + "\n");
const by = {};
for (const line of calls) { const { fn, out } = JSON.parse(line); by[fn] = by[fn] ?? { calls: 0, errors: 0 }; by[fn].calls++; if (out.error) by[fn].errors++; }
const count = { docs, scenesUsed, subjects: subjectCount, calls: calls.length, by, solidLines: [...solidTouched].sort((a, b) => a - b), timesMs: Object.fromEntries(Object.entries(times).map(([k, v]) => [k, +v.toFixed(1)])), solidPass, solidCalls };
writeFileSync(join(outDir, "count.json"), JSON.stringify(count, null, 1));
console.log(JSON.stringify(count));
