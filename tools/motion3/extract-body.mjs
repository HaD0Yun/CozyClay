// Fit the collision body of a rig character model (src/rig-model.js) from its skin to
// src/motion3/rigs/<model>-body.json for motion3's self-collision (src/motion3/body.js): one signed distance grid
// per skinned bone, in that bone's bind frame (the bone moves it rigidly), from the skin the bone carries; and
// for each limb bone the radius of its skin along the bone (the probe spheres a limb collides with).
// Run once per rig: node tools/motion3/extract-body.mjs y-bot-tpose
// The files in the repository were fitted to the rig's earlier skin and are kept as they are: motion3 takes are pinned
// to them (test/motion3). Running this refits the file to the figure as drawn and moves those pins.
import fs from "node:fs";
import path from "node:path";
import { buildRigModel } from "../../src/rig-model.js";
import { skeletonFor } from "../../src/kernel/rig-kernel.js";
import { skinSamples } from "./skin-samples.mjs";

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const len = a => Math.hypot(a[0], a[1], a[2]);
const apply = (R, v) => [R[0][0] * v[0] + R[0][1] * v[1] + R[0][2] * v[2], R[1][0] * v[0] + R[1][1] * v[1] + R[1][2] * v[2], R[2][0] * v[0] + R[2][1] * v[1] + R[2][2] * v[2]];
const T = R => [[R[0][0], R[1][0], R[2][0]], [R[0][1], R[1][1], R[2][1]], [R[0][2], R[1][2], R[2][2]]];
/** The joint a limb bone's axis runs to (body.js axisEnd): a hand's middle finger base, else its first child. */
const axisEnd = (sk, b) => (/Hand$/.test(sk.names[b]) ? sk.index[sk.names[b].replace(/Hand$/, "HandMiddle1")] : sk.children[b][0]);

const model = process.argv[2] ?? "y-bot-tpose";
const STEP = 0.015, MARGIN = 0.04, MEMBER = 0.25, MM = 1000;
const sk = skeletonFor(model), name = n => n.replace(/^mixamorig:?/, "");

// Skin points (metres, bind pose) with normals and the bone that carries them, both meshes, duplicates merged
// (a point on an edge takes the mean of its faces' normals).
const verts = new Map();
for (const { p, n, bone } of skinSamples(buildRigModel(model), 0.4)) {
	const point = p.map(x => x * 0.01), key = point.map(x => Math.round(x * 2000)).join(), b = sk.index[name(bone)];
	const entry = verts.get(key) ?? { p: point, n: [0, 0, 0], w: new Map() };
	entry.n = entry.n.map((x, k) => x + n[k]);
	if (b !== undefined) entry.w.set(b, 1);
	verts.set(key, entry);
}
const V = [...verts.values()].map(e => ({ ...e, n: e.n.map(x => x / (len(e.n) || 1)) }));
const dominant = e => [...e.w].sort((a, b) => b[1] - a[1])[0]?.[0];
// Fingers bend inside the hand: their skin is no grid of the hand; every other skinned bone gets one.
const FINGER = /Hand(Thumb|Index|Middle|Ring|Pinky)/;
const owners = [...new Set(V.map(dominant))].filter(b => b !== undefined && !FINGER.test(sk.names[b]));

/** Signed distance grid of the skin bone b carries, in b's bind frame (millimetres, Int8, outside +). */
function grid(b) {
	const toLocal = p => apply(T(sk.restWorldRot[b]), sub(p, sk.restWorldPos[b]));
	const pts = V.filter(e => (e.w.get(b) ?? 0) >= MEMBER || dominant(e) === b).map(e => ({ p: toLocal(e.p), n: apply(T(sk.restWorldRot[b]), e.n) }));
	const own = V.filter(e => dominant(e) === b).map(e => toLocal(e.p));
	const lo = [0, 1, 2].map(k => Math.min(...own.map(p => p[k])) - MARGIN), hi = [0, 1, 2].map(k => Math.max(...own.map(p => p[k])) + MARGIN);
	const dims = lo.map((l, k) => Math.max(2, Math.ceil((hi[k] - l) / STEP) + 1));
	// a hash of the member points: the nearest few decide distance and side
	const cell = 0.03, hash = new Map(), at = p => p.map(x => Math.floor(x / cell)).join();
	for (const q of pts) { const k = at(q.p); if (!hash.has(k)) hash.set(k, []); hash.get(k).push(q); }
	const near = p => {
		const c = p.map(x => Math.floor(x / cell)), found = [];
		for (let r = 1; r <= 6 && found.length < 6; r++) {
			found.length = 0;
			for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) for (let k = -r; k <= r; k++) found.push(...(hash.get(`${c[0] + i},${c[1] + j},${c[2] + k}`) ?? []));
		}
		return found.map(q => ({ q, d: len(sub(p, q.p)) })).sort((x, y) => x.d - y.d).slice(0, 6);
	};
	const data = new Int8Array(dims[0] * dims[1] * dims[2]);
	for (let x = 0; x < dims[0]; x++) for (let y = 0; y < dims[1]; y++) for (let z = 0; z < dims[2]; z++) {
		const p = [lo[0] + x * STEP, lo[1] + y * STEP, lo[2] + z * STEP], nn = near(p);
		let d = 0.127;
		if (nn.length) {
			// side: the nearest points' normals vote, nearer ones louder; distance: to the nearest point's
			// tangent plane where the point lies over it, else to the point
			const side = nn.reduce((acc, { q, d: dq }) => acc + Math.sign(dot(sub(p, q.p), q.n)) / (dq + 0.005), 0) >= 0 ? 1 : -1;
			const { q, d: dq } = nn[0], along = Math.abs(dot(sub(p, q.p), q.n)), lateral = Math.sqrt(Math.max(0, dq * dq - along * along));
			d = side * (lateral < STEP ? along : dq);
		}
		data[(x * dims[1] + y) * dims[2] + z] = Math.max(-127, Math.min(127, Math.round(d * MM)));
	}
	return { min: lo.map(v => +v.toFixed(4)), dims, data: Buffer.from(data.buffer).toString("base64") };
}

/** Skin radius along a limb bone (bone to its first child), [t, r] at 6 stations: the 80th percentile of
 * the skin's distance from the bone, but for a hand the median capped at HAND (the palm is flat, and the
 * thumb's root rides the hand bone: a round 80th percentile would make it a 10 cm ball); HAND is the palm's half thickness (qa/geometry.js hand_*). */
const HAND = 0.022;
function profile(b) {
	const hand = /Hand$/.test(sk.names[b]);
	const child = axisEnd(sk, b), A = sk.restWorldPos[b], B = sk.restWorldPos[child], axis = sub(B, A), L2 = dot(axis, axis);
	const bins = Array.from({ length: 6 }, () => []);
	for (const e of V) {
		if (dominant(e) !== b) continue;
		const t = dot(sub(e.p, A), axis) / L2;
		if (t < 0 || t > 1) continue;
		bins[Math.min(5, Math.floor(t * 6))].push(len(sub(sub(e.p, A), axis.map(v => v * t))));
	}
	const pick = r => { const v = r.sort((x, y) => x - y)[Math.floor(r.length * (hand ? 0.5 : 0.8))]; return +(hand ? Math.min(HAND, v) : v).toFixed(4); };
	return bins.map((r, i) => [+((i + 0.5) / 6).toFixed(3), r.length ? pick(r) : null]).filter(([, r]) => r !== null);
}

const LIMBS = ["Arm", "ForeArm", "Hand", "UpLeg", "Leg"].flatMap(n => [`Left${n}`, `Right${n}`]);
const out = { model, step: STEP, unit: "mm", grids: Object.fromEntries(owners.map(b => [sk.names[b], grid(b)])), radii: Object.fromEntries(LIMBS.map(n => [n, profile(sk.index[n])])) };
const file = path.resolve("src/motion3/rigs", `${model}-body.json`);
fs.writeFileSync(file, `${JSON.stringify(out)}\n`);
console.log(`${file}: ${owners.length} grids, ${(fs.statSync(file).size / 1024).toFixed(0)} KB`);
