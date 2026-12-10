#!/usr/bin/env node
// The raw track path the motion tool installs through (design 3.2): the raw track codec, the literal compile (rawOut,
// placedTake), motion.v4.install through the real action registry, and save and reload (take-source + the kernel's compileRawTakeSource).
import { skeletonFor } from "../../src/motion3/rigs/index.js";
import { restState, rotateSubtree, toLocal, fk } from "../../src/motion3/compiler/skeleton.js";
import { add, sub, apply, axisRot, ry, quatFromMat } from "../../src/motion3/compiler/math.js";
import { takeOut } from "../../src/motion3/physics-frames.js";
import { runMotionQa } from "../../src/motion3/qa/index.js";
import { createStudioAppActions } from "../../src/commands/index.js";
import { takeSource } from "../../src/domains/motion/take-source.js"; import { normalizeTakeSource, compileRawTakeSource } from "../../src/kernel/motion-kernel.js";
import { encodeRawTrack, decodeRawTrack } from "../../src/motion-v4/track/codec.js";
import { rawOut, placedTake } from "../../src/motion-v4/track/literal.js";
import * as motionV4 from "../../src/motion-v4/editor/install-action.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const errorOf = run => { try { run(); return null; } catch (error) { return error; } };
const rejection = async run => { try { await run(); return null; } catch (error) { return error; } };
const now = () => performance.now();
const bytes = values => new Uint8Array(values.buffer, values.byteOffset, values.byteLength);
const sameBytes = (a, b) => a.length === b.length && bytes(a).every((v, i) => v === bytes(b)[i]);
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const matErr = (A, B) => Math.max(...A.flatMap((row, i) => row.map((v, j) => Math.abs(v - B[i][j]))));

const sk = skeletonFor("y-bot-tpose"), B = sk.names.length, I = sk.index;

// ---- fixtures (the bench builder's rules, design 3.2, written out so nothing imports the bench) ----
const base = { rot: 0, rotX: 0, rotZ: 0, path: null, attach: null, hidden: false, color: "#9e9e9e", footprint: { width: 1, depth: 1 }, height: 1, supportY: 1 };
const BARBELL = [
	{ ...base, id: "barbell", name: "Barbell", renderer: "empty", x: 0, y: 0.225, z: 0.35, scaleX: 1, scaleY: 1, scaleZ: 1, parent: null, footprint: { width: 0, depth: 0 }, height: 0, supportY: 0 },
	{ ...base, id: "barbell-bar", name: "Barbell bar", renderer: "cylinder", x: -1, y: 0.225, z: 0.35, rotZ: -90, scaleX: 0.028, scaleY: 2, scaleZ: 0.028, parent: "barbell" },
	{ ...base, id: "barbell-plate-l", name: "Barbell plate left", renderer: "cylinder", x: 0.77, y: 0.225, z: 0.35, rotZ: -90, scaleX: 0.45, scaleY: 0.06, scaleZ: 0.45, parent: "barbell" },
	{ ...base, id: "barbell-plate-r", name: "Barbell plate right", renderer: "cylinder", x: -0.83, y: 0.225, z: 0.35, rotZ: -90, scaleX: 0.45, scaleY: 0.06, scaleZ: 0.45, parent: "barbell" },
];
const BARBELL_SET_OBJECTS = [
	{ id: "barbell", shape: "group", mass: 60 },
	{ id: "barbell-bar", shape: "cylinder", axis: "x", size: [2, 0.028, 0.028], parent: "barbell" },
	{ id: "barbell-plate-l", shape: "cylinder", axis: "x", size: [0.06, 0.45, 0.45], parent: "barbell" },
	{ id: "barbell-plate-r", shape: "cylinder", axis: "x", size: [0.06, 0.45, 0.45], parent: "barbell" },
];
const PARTS = ["barbell-bar", "barbell-plate-l", "barbell-plate-r"];
const crateAt = (cx, cy, cz, sx, sy, sz) => ({ ...base, id: "crate", name: "Crate", renderer: "cube", x: cx, y: cy - sy / 2, z: cz, scaleX: sx, scaleY: sy, scaleZ: sz, parent: null });
const CRATE = crateAt(1.5, 0.25, 1, 0.5, 0.5, 0.5);
const SCENE = [...BARBELL, CRATE];

/** A world-frame RawTrack from world states, the way the rig library writes one (toLocal; fk reads it back). */
function rawFrom(states, objects = {}) {
	const F = states.length, rot = new Float32Array(F * B * 4), hips = new Float32Array(F * 3);
	states.forEach((s, f) => { const { quats, hips: h } = toLocal(sk, s); quats.forEach((q, b) => rot.set(q, (f * B + b) * 4)); hips.set(h, f * 3); });
	return { schema: "cozyclay.take.v3", fps: 24, frameCount: F, rig: sk.model, bones: sk.names.slice(), rot, hips, objects,
		placement: { position: [0, 0, 0], yaw: 0 }, spec: { schema: "cozyclay.motion-spec.v1", fps: 24, frames: F } };
}

/** 12 rest frames, then a squat: thighs forward, shins back, feet flat, the body lowered so the ankles stay put. */
function squatStates(F = 48) {
	const out = [];
	for (let f = 0; f < F; f++) {
		const s = restState(sk), a = f < 12 ? 0 : 70 * Math.sin(Math.PI * (f - 12) / (F - 13));
		for (const side of ["Left", "Right"]) {
			rotateSubtree(sk, s, I[`${side}UpLeg`], s.P[I[`${side}UpLeg`]], axisRot([1, 0, 0], -a));
			rotateSubtree(sk, s, I[`${side}Leg`], s.P[I[`${side}Leg`]], axisRot([1, 0, 0], 2 * a));
			rotateSubtree(sk, s, I[`${side}Foot`], s.P[I[`${side}Foot`]], axisRot([1, 0, 0], -a));
		}
		const dy = sk.restWorldPos[I.LeftFoot][1] - s.P[I.LeftFoot][1];
		s.P = s.P.map(p => add(p, [0, dy, 0]));
		out.push(s);
	}
	return out;
}

/** World pose track: pos(f) and quat(f) for F frames. */
function poseTrack(F, pos, quat = () => [0, 0, 0, 1]) {
	const p = new Float32Array(F * 3), q = new Float32Array(F * 4);
	for (let f = 0; f < F; f++) { p.set(pos(f), f * 3); q.set(quat(f), f * 4); }
	return { pos: p, quat: q };
}
const ROOT = [0, 0.225, 0.35];
const liftTrack = F => poseTrack(F, () => add(ROOT, [0, 1, 0]));

/** fk of raw frame f: the raw world frames. */
const worldOf = (raw, f) => fk(sk, sk.names.map((_, b) => Array.from(raw.rot.subarray((f * B + b) * 4, (f * B + b) * 4 + 4))), Array.from(raw.hips.subarray(f * 3, f * 3 + 3)));
/** Largest joint position and rotation error of take out `out` against the raw world frames. */
function worldError(out, raw) {
	let p = 0, r = 0;
	for (let f = 0; f < raw.frameCount; f++) {
		const s = worldOf(raw, f), o = out.frames[f].s;
		for (let b = 0; b < B; b++) { p = Math.max(p, dist(o.P[b], s.P[b])); r = Math.max(r, matErr(o.R[b], s.R[b])); }
	}
	return { p, r };
}

const squat = rawFrom(squatStates());
const F = squat.frameCount;
const lifted = { ...squat, objects: { barbell: liftTrack(F) } };

// ---- 1. codec ----
{
	const encoded = encodeRawTrack(lifted), back = decodeRawTrack(encoded, sk);
	expect("codec: rot, hips and object tracks round trip byte-exact", sameBytes(back.rot, lifted.rot) && sameBytes(back.hips, lifted.hips)
		&& sameBytes(back.objects.barbell.pos, lifted.objects.barbell.pos) && sameBytes(back.objects.barbell.quat, lifted.objects.barbell.quat));
	expect("codec: encode(decode(x)) gives the same JSON", JSON.stringify(encodeRawTrack(back)) === JSON.stringify(encoded));
	expect("codec: the decoded track is a world-frame take v3", back.schema === "cozyclay.take.v3" && back.frameCount === F && back.fps === 24
		&& JSON.stringify(back.placement) === JSON.stringify({ position: [0, 0, 0], yaw: 0 }) && back.spec.frames === F && back.bones.join() === sk.names.join());
	expect("codec: base64 of little-endian Float32 bytes", encoded.rot === Buffer.from(bytes(new Float32Array(lifted.rot))).toString("base64") && encoded.hips === Buffer.from(bytes(lifted.hips)).toString("base64"));
	const odd = { ...squat, hips: new Float32Array(squat.hips) };
	odd.hips[0] = -0; odd.hips[1] = Math.fround(1e-40); odd.hips[2] = 3.4e38;
	expect("codec: -0, a subnormal and a large float keep their bits", sameBytes(decodeRawTrack(encodeRawTrack(odd), sk).hips, odd.hips) && Object.is(decodeRawTrack(encodeRawTrack(odd), sk).hips[0], -0));
	for (const n of [1, 2, 3, 4, 5]) {
		const tiny = { ...squat, frameCount: 1, rot: squat.rot.slice(0, B * 4), hips: new Float32Array([n / 7, 0.1, -0.2]), objects: { o: { pos: new Float32Array(3).fill(n), quat: new Float32Array([0, 0, 0, 1]) } } };
		expect(`codec: 1-frame track ${n} round trips (every padding case)`, sameBytes(decodeRawTrack(encodeRawTrack(tiny), sk).hips, tiny.hips));
	}
	const nan = { ...squat, hips: new Float32Array(squat.hips) }; nan.hips[5] = NaN;
	const inf = { ...squat, rot: new Float32Array(squat.rot) }; inf.rot[9] = Infinity;
	const swapped = { ...encoded, bones: [encoded.bones[1], encoded.bones[0], ...encoded.bones.slice(2)] };
	const cases = [
		["wrong schema", { ...encoded, schema: "cozyclay.raw-track.v0" }, /RAW_TRACK_INVALID: schema/],
		["wrong rig", { ...encoded, rig: "x-bot-tpose" }, /RAW_TRACK_INVALID: rig/],
		["bones out of rig order", swapped, /RAW_TRACK_INVALID: bones/],
		["bytes that do not match frames", { ...encoded, frames: F + 1 }, /RAW_TRACK_INVALID: rot has \d+ bytes/],
		["an object track of the wrong length", { ...encoded, objects: { barbell: { ...encoded.objects.barbell, quat: encoded.hips } } }, /RAW_TRACK_INVALID: objects\.barbell\.quat has/],
		["a NaN", encodeRawTrack(nan), /RAW_TRACK_INVALID: hips\[5\] is not a finite number/],
		["an infinite value", encodeRawTrack(inf), /RAW_TRACK_INVALID: rot\[9\] is not a finite number/],
		["text that is not base64", { ...encoded, hips: "@@@@" }, /RAW_TRACK_INVALID: hips is not base64/],
		["frames that are not a count", { ...encoded, frames: 0 }, /RAW_TRACK_INVALID: frames/],
	];
	for (const [what, value, pattern] of cases) { const error = errorOf(() => decodeRawTrack(value, sk)); expect(`codec: ${what} throws RAW_TRACK_INVALID with its reason`, pattern.test(error?.message ?? ""), error?.message); }
	const big = rawFrom(Array.from({ length: 368 }, (_, f) => squatStates(48)[f % 48]));
	let t = now(); const bigEncoded = encodeRawTrack(big); const encodeMs = now() - t;
	t = now(); decodeRawTrack(bigEncoded, sk); const decodeMs = now() - t;
	const size = JSON.stringify(bigEncoded).length;
	console.log(`  codec 368 frames: ${(size / 1024).toFixed(0)} KB JSON (${(size / 368).toFixed(0)} B/frame), encode ${encodeMs.toFixed(1)} ms, decode ${decodeMs.toFixed(1)} ms`);
	expect("codec: a 368-frame take is about 0.5 MB and codes fast", size < 600_000 && encodeMs < 500 && decodeMs < 500, `${size} B, ${encodeMs} / ${decodeMs} ms`);
}

// ---- 3. literal compile: rawOut and QA ----
{
	let t = now();
	const out = rawOut(squat, SCENE);
	const outMs = now() - t;
	const ref = takeOut(squat, SCENE);
	let same = out.frames.length === F;
	for (let f = 0; f < F && same; f++) for (let b = 0; b < B; b++) if (dist(out.frames[f].s.P[b], ref.frames[f].s.P[b]) !== 0 || matErr(out.frames[f].s.R[b], ref.frames[f].s.R[b]) !== 0) same = false;
	expect("rawOut: frames equal takeOut of the same take", same);
	expect("rawOut: equals the raw world frames (fk)", worldError(out, squat).p < 1e-9);
	expect("rawOut: diag and c on every frame; takeOut's cached out is left alone", out.frames.every(fr => fr.diag && fr.c) && ref.frames[0].diag === undefined);
	expect("rawOut: static objects equal takeOut's boxes", JSON.stringify(out.objectsAt(5)) === JSON.stringify(ref.objectsAt(5)) && Object.keys(out.objectsAt(0)).length === 4);
	expect("rawOut: ctx.objectsAt is objectsAt, ctx.spec is the raw spec", out.ctx.objectsAt === out.objectsAt && out.ctx.spec === squat.spec && out.ctx.sk === sk);
	expect("rawOut: cached per (raw, records)", rawOut(squat, SCENE) === out && rawOut(squat, BARBELL) !== out);
	t = now();
	let qa = null, error = null;
	try { qa = runMotionQa(sk, out, out.ctx.spec, { explain: false }); } catch (caught) { error = caught; }
	const qaMs = now() - t;
	expect("rawOut: runMotionQa runs on it", qa && typeof qa.total === "number" && Array.isArray(qa.groups), error?.stack);
	console.log(`  rawOut ${F} frames ${outMs.toFixed(1)} ms; runMotionQa ${qaMs.toFixed(1)} ms, ${qa?.total} issues in ${qa?.groups?.length} groups (${(qa?.groups ?? []).map(g => g.kind).slice(0, 6).join(" ")})`);
}

// ---- 4. object tracks: a group moves its parts, a body its box ----
{
	const turn = f => (f < 24 ? [0, 0, 0, 1] : [0, Math.sin(Math.PI / 4), 0, Math.cos(Math.PI / 4)]);
	const raw = { ...squat, objects: { barbell: poseTrack(F, () => add(ROOT, [0, 1, 0]), turn), crate: poseTrack(F, f => [1.5 + f / 100, 0, 1]) } };
	const out = rawOut(raw, SCENE), rest = out.ctx.scene.objects;
	let up = 0, turned = 0, crate = 0, R = 0;
	for (let f = 0; f < F; f++) {
		const boxes = out.objectsAt(f);
		for (const id of PARTS) {
			const want = f < 24 ? add(rest[id].pos, [0, 1, 0]) : add(add(ROOT, [0, 1, 0]), apply(ry(90), sub(rest[id].pos, ROOT)));
			if (f < 24) { up = Math.max(up, dist(boxes[id].pos, want)); R = Math.max(R, matErr(boxes[id].R, rest[id].R)); } else turned = Math.max(turned, dist(boxes[id].pos, want));
		}
		crate = Math.max(crate, dist(boxes.crate.pos, [1.5 + f / 100, 0, 1]));
	}
	expect("group track: every part box moves 1 m up with the barbell root", up < 1e-6 && R < 1e-6, `${up} ${R}`);
	expect("group track: a 90 degree turn of the root turns every part about it", turned < 1e-6, String(turned));
	expect("body track: the crate box stands where its own track puts it", crate < 1e-6, String(crate));
	expect("object tracks: objectsAt clamps the frame and keeps half sizes", out.objectsAt(500)["barbell-bar"].pos[1] === out.objectsAt(F - 1)["barbell-bar"].pos[1] && out.objectsAt(3)["barbell-bar"].half[1] === 1);
}

// ---- 5. install through the real registry ----
const takes = new Map();
const owner = { replace: (id, take) => takes.set(id, take), motionFor: id => takes.get(id) ?? null };
const character = { id: "char-a", model: "y-bot-tpose", subject: "a person", x: 1, y: 0, z: 2, rot: 90, scale: 1 };
const ports = { state: () => ({ characters: [character], objects: SCENE, frameCount: 300 }), storeDomain: name => (name === "motion" ? owner : null) };
const registry = createStudioAppActions(ports, { motionV4 });
const liftedEncoded = encodeRawTrack(lifted);
let installed;
{
	const row = registry.list().find(entry => entry.id === "motion.v4.install");
	expect("install: registered as a hidden mutation with a 60 s timeout", row?.agentHidden === true && row.kind === "mutation" && row.timeoutMs === 60000 && row.available === true, JSON.stringify(row));
	const receipt = registry.run("motion.v4.install", { characterId: "char-a", raw: liftedEncoded, label: "squat" });
	expect("install: answers affectedIds, summary and frames", receipt.affectedIds.join() === "char-a" && receipt.summary === `Installed raw take: ${F} frames.` && receipt.output.frames === F && JSON.stringify(receipt).length < 8192, JSON.stringify(receipt));
	installed = takes.get("char-a");
	expect("install: the take carries frames, the placement and the encoded track at spec.raw", installed?.schema === "cozyclay.take.v3" && installed.frames === F && installed.frameCount === F
		&& JSON.stringify(installed.placement) === JSON.stringify({ position: [1, 0, 2], yaw: 90 }) && JSON.stringify(installed.spec.raw) === JSON.stringify(liftedEncoded) && installed.spec.label === "squat" && installed.prompt === "squat"
		&& installed.spec.schema === "cozyclay.motion-spec.v1" && installed.spec.frames === F);
	const err = worldError(takeOut(installed, SCENE), lifted);
	console.log(`  install: world error of the placed take ${err.p.toExponential(2)} m, rotation ${err.r.toExponential(2)}`);
	expect("install: takeOut of the placed take equals the raw world frames within 1e-5 m", err.p < 1e-5 && err.r < 1e-5, JSON.stringify(err));
	expect("install: every non-Hips bone keeps its raw bytes", (() => { for (let f = 0; f < F; f++) for (let b = 1; b < B; b++) for (let k = 0; k < 4; k++) if (installed.rot[(f * B + b) * 4 + k] !== lifted.rot[(f * B + b) * 4 + k]) return false; return true; })());
	expect("install: object tracks stay world tracks", sameBytes(installed.objects.barbell.pos, lifted.objects.barbell.pos) && installed.objects.barbell.world.length === F && installed.objects.barbell.world.every(v => v === 1));
	const atZero = placedTake(lifted, { position: [0, 0, 0], yaw: 0 });
	expect("placedTake: at the origin the take is the raw track byte for byte", sameBytes(atZero.rot, lifted.rot) && sameBytes(atZero.hips, lifted.hips));
	const refusal = (args, mutate) => { const old = { ...character }; mutate?.(); const error = errorOf(() => registry.run("motion.v4.install", args)); Object.assign(character, old); return error; };
	const scaled = refusal({ characterId: "char-a", raw: liftedEncoded }, () => { character.scale = 2; });
	expect("install: a scaled character is refused", scaled?.code === "TARGET_NOT_READY" && /scale/.test(scaled.message), scaled?.message);
	const stale = refusal({ characterId: "char-z", raw: liftedEncoded });
	expect("install: an unknown character is refused", stale?.code === "STALE_TARGET", stale?.message);
	const bad = refusal({ characterId: "char-a", raw: { ...liftedEncoded, rig: "x-bot-tpose" } });
	expect("install: a raw track for another rig is refused with its reason", bad?.code === "INVALID_ARGUMENT" && /RAW_TRACK_INVALID: rig/.test(bad.message), bad?.message);
	const missing = refusal({ characterId: "char-a" });
	expect("install: raw is required", missing?.code === "INVALID_ARGUMENT", missing?.message);
	expect("install: a refusal leaves the installed take", takes.get("char-a") === installed);
}

// ---- 6. save and reload ----
{
	const saved = { ...takeSource(installed, SCENE), takeId: "t1" };
	const source = normalizeTakeSource(JSON.parse(JSON.stringify(saved)));
	expect("reload: normalizeTakeSource(takeSource(...)) keeps spec.raw", source?.spec?.raw?.rot === liftedEncoded.rot && source.spec.raw.objects.barbell.pos === liftedEncoded.objects.barbell.pos && source.takeId === "t1");
	let t = now();
	const compiled = compileRawTakeSource(source);
	const ms = now() - t;
	expect("reload: the kernel's compileRawTakeSource gives the installed rot and hips bytes", sameBytes(compiled.rot, installed.rot) && sameBytes(compiled.hips, installed.hips), `${ms} ms`);
	expect("reload: frames, placement, spec and object tracks come back", compiled.frames === F && compiled.frameCount === F && JSON.stringify(compiled.placement) === JSON.stringify(installed.placement)
		&& compiled.spec.raw.rot === liftedEncoded.rot && compiled.prompt === "squat" && sameBytes(compiled.objects.barbell.quat, installed.objects.barbell.quat) && compiled.objects.barbell.world.every(v => v === 1));
	expect("reload: a source without raw is not this hook's", compileRawTakeSource({ ...source, spec: { schema: "cozyclay.motion-spec.v1", frames: 10 } }) === undefined && compileRawTakeSource({ ...source, rig: "nope" }) === null);
	console.log(`  reload: compileRawTakeSource ${ms.toFixed(1)} ms`);
}

console.log("PASS v4 track");
