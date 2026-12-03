// Parts of a compile's answer (compile-tool.mjs): the state table at the frames of an image, the spikes a strip shows,
// and the travel block.
import { JOINT_COUNT, INDEX as J, qRotate } from "../rig17.js";
import { badness, isSpike, travel } from "./measure.mjs";

const num = (v, d = 2) => (Math.abs(v) < 0.5 * 10 ** -d ? 0 : v).toFixed(d);

/** Where the characters and the props that travel are at the given frames, as a small table. */
export function stateTable(clip, frames) {
	const at = (c, f, j) => { const i = (f * JOINT_COUNT + j) * 3; return `${num(c.pos[i])} ${num(c.pos[i + 1])} ${num(c.pos[i + 2])}`; };
	const yaw = (c, f) => { const i = f * JOINT_COUNT * 4, d = qRotate([c.quat[i], c.quat[i + 1], c.quat[i + 2], c.quat[i + 3]], [0, 0, 1]); return String(Math.round(Math.atan2(d[0], d[2]) * 180 / Math.PI)); };
	const travel = p => { let d = 0; for (let i = 3; i < p.pos.length; i += 3) d = Math.max(d, Math.hypot(p.pos[i] - p.pos[0], p.pos[i + 1] - p.pos[1], p.pos[i + 2] - p.pos[2])); return d; };
	const movers = clip.props.filter(p => p.pos.length > 3 && travel(p) > 0.01).sort((a, b) => travel(b) - travel(a)).slice(0, 4);
	const head = ["f", ...clip.characters.flatMap(c => [`${c.id} hips`, "yaw", `${c.id} L wrist`, `${c.id} R wrist`]), ...movers.map(p => p.id)];
	const lines = frames.map(f => [String(f), ...clip.characters.flatMap(c => [at(c, f, J.Hips), yaw(c, f), at(c, f, J.LeftHand), at(c, f, J.RightHand)]), ...movers.map(p => `${num(p.pos[f * 3])} ${num(p.pos[f * 3 + 1])} ${num(p.pos[f * 3 + 2])}`)]);
	const width = head.map((h, k) => Math.max(h.length, ...lines.map(l => l[k].length)));
	return [head, ...lines].map(l => l.map((v, k) => v.padEnd(width[k])).join("  ").trimEnd()).join("\n");
}

/** The spikes to show: up to three rows, the worst first, one per neighbourhood of frames. */
export function spikes(rows, F) {
	const picked = [];
	for (const r of rows.filter(isSpike).sort((a, b) => badness(b) / b.spike - badness(a) / a.spike)) {
		const near = picked.find(p => Math.abs(p.frame - r.frame) <= 2 && p.who === r.who);
		if (near) { if (!near.label.includes(r.short) && near.label.length < 22) near.label += `+${r.short}`; continue; }
		if (picked.length < 3) picked.push({ frame: r.frame, who: r.who, label: r.short, frames: [...new Set([r.frame - 1, r.frame, r.frame + 1].map(f => Math.max(0, Math.min(F - 1, f))))], focus: [r.who, r.prop].filter(Boolean) });
	}
	return picked;
}

/** The travel block (feature pace): one line per character and stretch of walk, run or push; none without one. */
export function travelLines(clip, aux, spec) {
	const list = travel(clip, aux, spec);
	return list.length ? ["travel (what each stretch of walk, run or push came out as):", ...list.map(t => `- ${t.who} f${t.a}-${t.b} ${t.verb}: ${num(t.distance)} m in ${num(t.seconds)} s = ${num(t.speed)} m/s, ${t.steps} step${t.steps === 1 ? "" : "s"}${t.cadence == null ? "" : ` = ${Math.round(t.cadence)} per minute`}${t.tops ? `, ${t.tops.n} on a top (up to ${num(t.tops.most)} m)` : ""}${t.told.map(x => `; ${x}`).join("")}`)] : [];
}
