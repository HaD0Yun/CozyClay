import { ScriptError } from "./box-script-parse.mjs";
import { isNum, isWord, isThing, isPerson, isShot, round, thingBounds, groupOf, describe, colorOf, POSTURES, SIZES, VIEWS, LEVELS, pickWord, SIZE_ALIASES, VIEW_ALIASES, vec, num, intOf } from "./box-script-values.mjs";

// ---------- built-in functions ----------
function thingArg(v, ctx, what = "this") {
	if (isThing(v)) return v;
	if (Array.isArray(v) && v.length && v.every(isThing)) return groupOf(v, ctx.line);
	throw new ScriptError(`${what} needs a thing (a box or a group), not ${describe(v)}`, ctx.line);
}
// at=(x, z) or (x, y, z), or a thing's spot
function spotOf(v, ctx, what) {
	if (isThing(v)) return { x: v.at.x, y: thingBounds(v).maxy, z: v.at.z, onTop: true };
	if (isPerson(v)) { const last = v.pins.at(-1); return last ? { x: last.x, z: last.z } : { x: v.at.x, z: v.at.z }; }
	const p = vec(v, [2, 3], what, ctx.line);
	return p.length === 2 ? { x: p[0], z: p[1] } : { x: p[0], y: p[1], z: p[2] };
}
const allowed = (named, keys, fn, line) => { for (const k of Object.keys(named)) if (!keys.includes(k)) throw new ScriptError(`${fn}() takes ${keys.length ? keys.map(x => `${x}=`).join(", ") : "no named values"}, not ${k}=`, line); };

export const BUILTINS = {
	box(pos, named, ctx) {
		allowed(named, ["at", "turn", "color", "colour", "w", "h", "d", "size"], "box", ctx.line);
		let [w, h, d] = named.size ? vec(named.size, 3, "size", ctx.line) : [pos[0] ?? named.w, pos[1] ?? named.h, pos[2] ?? named.d];
		w = num(w, "a box's width", ctx.line); h = num(h, "a box's height", ctx.line); d = num(d, "a box's depth", ctx.line);
		if (!(w > 0 && h > 0 && d > 0)) throw new ScriptError("a box's width, height and depth are above 0", ctx.line);
		if (w > 60 || h > 30 || d > 60) throw new ScriptError("a box is at most 60 m wide or deep and 30 m tall", ctx.line);
		const spot = named.at ?? pos[named.size ? 0 : 3];
		const at = spot === undefined ? { x: 0, y: 0, z: 0 } : (() => { const s = spotOf(spot, ctx, "a box's at"); return { x: s.x, y: s.y ?? 0, z: s.z }; })();
		return { kind: "thing", at, turn: named.turn === undefined ? 0 : num(named.turn, "turn", ctx.line), blocks: [{ w, h, d, x: 0, y: 0, z: 0, turn: 0, color: colorOf(named.color ?? named.colour, ctx.line) }] };
	},
	group(pos, named, ctx) {
		allowed(named, ["at", "turn"], "group", ctx.line);
		const items = pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos;
		let g = groupOf(items.flat(), ctx.line);
		if (named.at !== undefined) g = BUILTINS.at([g, named.at], {}, ctx);
		if (named.turn !== undefined) g = { ...g, turn: g.turn + num(named.turn, "turn", ctx.line) };
		return g;
	},
	at(pos, named, ctx) {
		allowed(named, [], "at", ctx.line);
		const [target, ...rest] = pos, spot = spotOf(rest.length === 1 ? rest[0] : rest, ctx, "at's place");
		if (isPerson(target)) return { ...target, at: { x: spot.x, z: spot.z } };
		const t = thingArg(target, ctx, "at()");
		return { ...t, at: { x: spot.x, y: spot.y ?? t.at.y, z: spot.z } };
	},
	move(pos, named, ctx) {
		allowed(named, [], "move", ctx.line);
		const [target, ...rest] = pos, d = vec(rest.length === 1 ? rest[0] : rest, [2, 3], "move's offset (dx, dz) or (dx, dy, dz)", ctx.line);
		const [dx, dy, dz] = d.length === 2 ? [d[0], 0, d[1]] : d;
		if (isPerson(target)) return { ...target, at: { x: target.at.x + dx, z: target.at.z + dz } };
		const t = thingArg(target, ctx, "move()");
		return { ...t, at: { x: t.at.x + dx, y: t.at.y + dy, z: t.at.z + dz } };
	},
	turn(pos, named, ctx) {
		allowed(named, [], "turn", ctx.line);
		const [target, deg] = pos;
		num(deg, "turn's degrees", ctx.line);
		if (isPerson(target)) return { ...target, face: target.face + deg };
		const t = thingArg(target, ctx, "turn()");
		return { ...t, turn: t.turn + deg };
	},
	on(pos, named, ctx) {
		allowed(named, ["gap", "at"], "on", ctx.line);
		const [target, base] = pos, t = thingArg(target, ctx, "on()");
		const b = isThing(base) ? base : thingArg(base, ctx, "on()'s base");
		const placed = named.at !== undefined ? BUILTINS.at([t, named.at], {}, ctx) : t;
		const lowest = thingBounds({ ...placed, at: { ...placed.at, y: 0 } }).miny;
		return { ...placed, at: { ...placed.at, y: thingBounds(b).maxy - lowest + (named.gap === undefined ? 0 : num(named.gap, "gap", ctx.line)) } };
	},
	color(pos, named, ctx) {
		allowed(named, [], "color", ctx.line);
		const t = pos[0];
		if (isPerson(t)) return { ...t, color: colorOf(pos[1], ctx.line) };
		const thing = thingArg(t, ctx, "color()"), c = colorOf(pos[1], ctx.line);
		return { ...thing, blocks: thing.blocks.map(k => ({ ...k, color: c })) };
	},
	person(pos, named, ctx) {
		allowed(named, ["at", "face", "posture", "color", "colour", "scale"], "person", ctx.line);
		let posture = named.posture, spot = named.at;
		for (const v of pos) { if (isWord(v) || typeof v === "string") posture = v; else if (spot === undefined) spot = v; }
		const p = posture === undefined ? "stand" : pickWord(posture, POSTURES, "a posture", ctx.line);
		if (spot === undefined) throw new ScriptError("person() needs at=(x, z)", ctx.line);
		const s = spotOf(spot, ctx, "a person's at");
		const scale = named.scale === undefined ? null : num(named.scale, "scale", ctx.line);
		if (scale !== null && (scale < 0.2 || scale > 3)) throw new ScriptError("a person's scale is 0.2 to 3", ctx.line);
		return { kind: "person", posture: p, at: { x: s.x, z: s.z }, face: named.face === undefined ? 0 : num(named.face, "face", ctx.line), color: colorOf(named.color ?? named.colour, ctx.line), scale, pins: [] };
	},
	pin(pos, named, ctx) {
		allowed(named, ["face", "y", "posture", "at", "frame"], "pin", ctx.line);
		const [who, ...rest] = pos;
		if (!isPerson(who)) throw new ScriptError(`pin() goes on a person (person(...) | pin(frame, ...)), not ${describe(who)}`, ctx.line);
		let frame = named.frame, spot = named.at, posture = named.posture;
		for (const v of rest) {
			if (frame === undefined && isNum(v)) frame = v;
			else if (isWord(v) || typeof v === "string") posture = v;
			else spot = v;
		}
		frame = intOf(frame, "a pin's frame", ctx.line);
		const last = who.pins.at(-1);
		if (frame < 0) throw new ScriptError("a pin's frame is 0 or later", ctx.line);
		// a pin at frame 0 is the person's start: its spot, posture and facing
		if (frame === 0) {
			if (last) throw new ScriptError("pin(0, ...) comes before the other pins", ctx.line);
			const s = spot === undefined ? who.at : spotOf(spot, ctx, "a pin's place");
			return { ...who, at: { x: s.x, z: s.z }, ...(posture !== undefined ? { posture: pickWord(posture, POSTURES, "a posture", ctx.line) } : {}), ...(named.face !== undefined ? { face: num(named.face, "face", ctx.line) } : {}) };
		}
		if (last && frame <= last.frame) throw new ScriptError(`pins go in frame order: ${frame} comes after ${last.frame}`, ctx.line);
		const from = last ?? { x: who.at.x, z: who.at.z };
		const s = spot === undefined ? { x: from.x, z: from.z } : spotOf(spot, ctx, "a pin's place");
		const pin = { frame, x: s.x, z: s.z };
		if (posture !== undefined) pin.posture = pickWord(posture, POSTURES, "a posture", ctx.line);
		if (named.face !== undefined) pin.face = num(named.face, "face", ctx.line);
		if (named.y !== undefined) pin.y = num(named.y, "y", ctx.line);
		return { ...who, pins: [...who.pins, pin] };
	},
	shot(pos, named, ctx) {
		allowed(named, ["start", "end", "subjects", "eye", "look", "lens", "size", "view", "level", "side", "over"], "shot", ctx.line);
		const start = intOf(named.start ?? pos[0], "a shot's start frame", ctx.line), end = intOf(named.end ?? pos[1], "a shot's end frame", ctx.line);
		if (start < 0 || end <= start) throw new ScriptError(`a shot runs from start to a later end (end not included): got ${start} to ${end}`, ctx.line);
		const subjects = named.subjects === undefined ? null : (Array.isArray(named.subjects) ? named.subjects : [named.subjects]).map(s => subjectName(s, ctx));
		const lens = named.lens === undefined ? null : num(named.lens, "lens", ctx.line);
		const shot = { kind: "shot", start, end, subjects, keys: [] };
		if (named.eye !== undefined || named.look !== undefined) {
			if (named.eye === undefined || named.look === undefined) throw new ScriptError("a fixed camera needs both eye=(x, y, z) and look=(x, y, z)", ctx.line);
			shot.exact = { position: xyz(vec(named.eye, 3, "eye", ctx.line)), lookAt: xyz(vec(named.look, 3, "look", ctx.line)), focalMm: lens ?? 35 };
		} else {
			if (named.size === undefined) throw new ScriptError("a shot needs eye= and look= (a fixed camera) or size= (framed from its subjects)", ctx.line);
			shot.intent = { size: pickWord(named.size, SIZES, "size", ctx.line, SIZE_ALIASES) };
			if (named.view !== undefined) shot.intent.view = pickWord(named.view, VIEWS, "view", ctx.line, VIEW_ALIASES);
			if (named.level !== undefined) shot.intent.level = pickWord(named.level, LEVELS, "level", ctx.line);
			if (named.side !== undefined) shot.intent.side = pickWord(named.side, ["left", "right"], "side", ctx.line);
			if (lens !== null) shot.intent.focalMm = lens;
			if (named.over !== undefined) shot.over = pickWord(named.over, ["shot", "travel"], "over", ctx.line);
		}
		return shot;
	},
	key(pos, named, ctx) {
		allowed(named, ["frame", "eye", "look", "lens"], "key", ctx.line);
		const [s, f] = pos;
		if (!isShot(s) || !s.exact) throw new ScriptError("key() goes on a shot with a fixed camera (eye=, look=)", ctx.line);
		const frame = intOf(named.frame ?? f, "a key's frame", ctx.line);
		if (frame <= s.start || frame >= s.end) throw new ScriptError(`a key's frame lies inside its shot, after its start: ${s.start + 1} to ${s.end - 1}`, ctx.line);
		const prev = s.keys.at(-1) ?? s.exact;
		const k = { frame, position: named.eye === undefined ? prev.position : xyz(vec(named.eye, 3, "eye", ctx.line)), lookAt: named.look === undefined ? prev.lookAt : xyz(vec(named.look, 3, "look", ctx.line)), focalMm: named.lens === undefined ? prev.focalMm : num(named.lens, "lens", ctx.line) };
		return { ...s, keys: [...s.keys, k].sort((a, b) => a.frame - b.frame) };
	},
	del(pos, named, ctx) {
		for (const v of pos) {
			const name = declName(v, ctx);
			if (!ctx.decls.has(name)) throw new ScriptError(`del(${name}): no thing, person or shot of that name`, ctx.line);
			ctx.decls.delete(name);
			if (!ctx.deletes.includes(name)) ctx.deletes.push(name);
		}
		return null;
	},
	facts(pos, named, ctx) { ctx.queries.push({ kind: "facts", names: pos.map(v => declName(v, ctx)), line: ctx.line }); return null; },
	gap(pos, named, ctx) {
		const [a, b] = pos.map(v => thingArg(v, ctx, "gap()"));
		const A = thingBounds(a), B = thingBounds(b);
		const dx = Math.max(0, A.minx - B.maxx, B.minx - A.maxx), dy = Math.max(0, A.miny - B.maxy, B.miny - A.maxy), dz = Math.max(0, A.minz - B.maxz, B.minz - A.maxz);
		const value = Math.hypot(dx, dy, dz);
		ctx.queries.push({ kind: "gap", text: `gap(${pos.map(v => nameOfValue(v, ctx) ?? "?").join(", ")}) = ${round(value)} m${value === 0 ? " (their boxes touch or overlap)" : ""}`, line: ctx.line });
		return value;
	},
	range(pos, named, ctx) {
		const [a, b, c] = pos.map(v => num(v, "range's bounds", ctx.line));
		const [start, stop, step] = pos.length === 1 ? [0, a, 1] : [a, b, c ?? 1];
		if (step === 0) throw new ScriptError("range's step is not 0", ctx.line);
		const out = []; for (let v = start; step > 0 ? v < stop : v > stop; v += step) { out.push(v); if (out.length > 2000) throw new ScriptError("a range past 2000 items", ctx.line); }
		return out;
	},
	len(pos, named, ctx) { if (!Array.isArray(pos[0])) throw new ScriptError("len() reads a list", ctx.line); return pos[0].length; },
	min(pos, named, ctx) { const v = (pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos).map(x => num(x, "min's values", ctx.line)); return Math.min(...v); },
	max(pos, named, ctx) { const v = (pos.length === 1 && Array.isArray(pos[0]) ? pos[0] : pos).map(x => num(x, "max's values", ctx.line)); return Math.max(...v); },
};
BUILTINS.colour = BUILTINS.color;

const xyz = ([x, y, z]) => ({ x, y, z });
function declName(v, ctx) {
	if (isWord(v)) return v.word;
	if (typeof v === "string") return v;
	const name = nameOfValue(v, ctx);
	if (name) return name;
	throw new ScriptError(`this needs a name of the scene, not ${describe(v)}`, ctx.line);
}
function nameOfValue(v, ctx) {
	if (isWord(v)) return v.word;
	for (const [name, d] of ctx.decls) if (d.value === v) return name;
	return null;
}
function subjectName(v, ctx) {
	const name = declName(v, ctx);
	const d = ctx.decls.get(name);
	if (!d || !(isPerson(d.value) || isThing(d.value))) throw new ScriptError(`a shot's subjects are people (or things) declared before it; ${name} is ${d ? `a ${d.value.kind}` : "not declared"}`, ctx.line);
	return name;
}
