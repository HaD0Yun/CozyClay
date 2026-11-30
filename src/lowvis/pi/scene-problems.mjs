// The reasons a scene or spec cannot go to the motion tool's engine (compile-tool.mjs), in plain words.
import { isLine, lineProblems } from "../engine-simple/engine.js";
import { checkParts } from "../engine-simple/parts.js";
import { BODY_SCALE } from "./prompt.mjs";

const MAX_FRAMES = 1440;
const isObject = v => v !== null && typeof v === "object" && !Array.isArray(v);

/** Reasons a scene or spec cannot go to the engine, in plain words; empty when it can. turn: props may stand turned.
 *  body: a character may have a scale (within the sizes a Studio character can have) and a tint. hollow: a prop may say hollow. parts: a prop's own parts are read (shapes.mjs). */
export function problems(scene, spec, { turn = false, body = false, hollow = false, parts = false } = {}) {
	const out = [];
	if (!isObject(scene)) return ["scene: missing. Send scene: { frames, characters: [{ id, at: [x, z], heading }], props: [...] }"];
	if (!isObject(spec)) return ["spec: missing. Send spec: { <characterId>: [[frame, verb, options], ...] }"];
	if (!Number.isInteger(scene.frames) || scene.frames < 2 || scene.frames > MAX_FRAMES) out.push(`scene.frames: want a whole number from 2 to ${MAX_FRAMES}, got ${JSON.stringify(scene.frames)}`);
	const pair = (v, n) => Array.isArray(v) && v.length === n && v.every(Number.isFinite), ids = new Set();
	if (!Array.isArray(scene.characters) || !scene.characters.length) out.push("scene.characters: want at least one { id, at: [x, z], heading }");
	for (const [kind, list] of [["characters", scene.characters], ["props", scene.props ?? []]]) {
		if (!Array.isArray(list)) { out.push(`scene.${kind}: want a list`); continue; }
		list.forEach((e, i) => {
			const where = `scene.${kind}[${i}]`;
			if (!isObject(e) || typeof e.id !== "string" || !e.id) { out.push(`${where}: want an object with a text id`); return; }
			if (ids.has(e.id) || e.id === "demo") out.push(`${where}: id "${e.id}" is taken`);
			ids.add(e.id);
			if (kind === "characters") {
				if (!pair(e.at, 2)) out.push(`${where}.at: want [x, z], got ${JSON.stringify(e.at)}`);
				if (!Number.isFinite(e.heading)) out.push(`${where}.heading: want degrees, got ${JSON.stringify(e.heading)}`);
				if (body && e.scale !== undefined && !(Number.isFinite(e.scale) && e.scale >= BODY_SCALE.min && e.scale <= BODY_SCALE.max)) out.push(`${where}.scale: want a number from ${BODY_SCALE.min} to ${BODY_SCALE.max}, got ${JSON.stringify(e.scale)}`);
				if (body && e.tint !== undefined && !/^#[0-9a-fA-F]{6}$/.test(e.tint)) out.push(`${where}.tint: want "#rrggbb", got ${JSON.stringify(e.tint)}`);
			} else if (isLine(e)) out.push(...lineProblems(e, where)); else { // a line (engine-simple/line.js)
				if (!pair(e.size, 3) || e.size.some(v => v <= 0)) out.push(`${where}.size: want [w, h, d] over 0, got ${JSON.stringify(e.size)}`);
				if (!pair(e.at, 3)) out.push(`${where}.at: want the centre [x, y, z], got ${JSON.stringify(e.at)}`);
				if (e.turn !== undefined && !turn && e.turn !== 0) out.push(`${where}.turn: a prop stands square to the axes here; give the box around it with turn left out`);
				else if (e.turn !== undefined && !Number.isFinite(e.turn)) out.push(`${where}.turn: want degrees about Y, got ${JSON.stringify(e.turn)}`);
				if (hollow && e.hollow !== undefined && typeof e.hollow !== "boolean") out.push(`${where}.hollow: want true or false, got ${JSON.stringify(e.hollow)}`);
					if (e.mass !== undefined && !(Number.isFinite(e.mass) && e.mass >= 0)) out.push(`${where}.mass: want kilograms, 0 or more, got ${JSON.stringify(e.mass)}`);
				if (parts && e.parts !== undefined) try { checkParts(e.parts, where); } catch (error) { out.push(error.message); }
			}
		});
	}
	for (const [key, acts] of Object.entries(spec)) {
		if (key === "demo") continue;
		if (!ids.has(key)) { out.push(`spec.${key}: no character or prop has this id (scene ids: ${[...ids].join(", ")})`); continue; }
		if (!Array.isArray(acts)) { out.push(`spec.${key}: want a list of [frame, verb, options]`); continue; }
		acts.forEach((a, i) => {
			const where = `spec.${key}[${i}] = ${JSON.stringify(a)}`;
			if (!Array.isArray(a) || !Number.isInteger(a[0]) || typeof a[1] !== "string" || (a[2] !== undefined && !isObject(a[2]))) out.push(`${where}: want [frame, verb, options]`);
			else if (a[0] < 0 || a[0] >= scene.frames) out.push(`${where}: frame ${a[0]} is outside 0..${scene.frames - 1}`);
		});
	}
	return out;
}
