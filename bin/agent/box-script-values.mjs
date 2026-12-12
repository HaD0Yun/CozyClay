import { ScriptError } from "./box-script-parse.mjs";

// ---------- values ----------
export const isNum = v => typeof v === "number" && Number.isFinite(v);
export const word = w => ({ kind: "word", word: w });
export const isWord = v => v?.kind === "word";
export const isThing = v => v?.kind === "thing";
export const isPerson = v => v?.kind === "person";
export const isShot = v => v?.kind === "shot";
export const rad = d => (d * Math.PI) / 180;
export const round = v => Math.round(v * 1000) / 1000;
// local (x, z) turned by yaw deg: local +z goes to (sin, cos), local +x to (cos, -sin)
const yaw = (x, z, deg) => { const c = Math.cos(rad(deg)), s = Math.sin(rad(deg)); return [x * c + z * s, -x * s + z * c]; };

/** The world corners' box of a thing: { minx, maxx, miny, maxy, minz, maxz }. */
export function thingBounds(t) {
	const b = { minx: Infinity, maxx: -Infinity, miny: Infinity, maxy: -Infinity, minz: Infinity, maxz: -Infinity };
	for (const k of t.blocks) {
		for (const [cx, cz] of [[-1, -1], [-1, 1], [1, -1], [1, 1]]) {
			const [lx, lz] = yaw((cx * k.w) / 2, (cz * k.d) / 2, k.turn);
			const [wx, wz] = yaw(k.x + lx, k.z + lz, t.turn);
			b.minx = Math.min(b.minx, t.at.x + wx); b.maxx = Math.max(b.maxx, t.at.x + wx);
			b.minz = Math.min(b.minz, t.at.z + wz); b.maxz = Math.max(b.maxz, t.at.z + wz);
		}
		b.miny = Math.min(b.miny, t.at.y + k.y); b.maxy = Math.max(b.maxy, t.at.y + k.y + k.h);
	}
	return b;
}

// a thing's boxes in world terms: each with its underside middle and its turn
const worldBlocks = t => t.blocks.map(k => { const [wx, wz] = yaw(k.x, k.z, t.turn); return { ...k, x: t.at.x + wx, y: t.at.y + k.y, z: t.at.z + wz, turn: t.turn + k.turn }; });

/** One thing of several: the boxes kept where they are, the new spot the middle of their underside, turn 0. */
export function groupOf(parts, line) {
	const blocks = parts.flatMap(p => { if (!isThing(p)) throw new ScriptError(`a group holds boxes, not ${describe(p)}`, line); return worldBlocks(p); });
	if (!blocks.length) throw new ScriptError("a group needs at least one box", line);
	const probe = { kind: "thing", blocks, at: { x: 0, y: 0, z: 0 }, turn: 0 }, b = thingBounds(probe);
	const at = { x: (b.minx + b.maxx) / 2, y: b.miny, z: (b.minz + b.maxz) / 2 };
	return { kind: "thing", at, turn: 0, blocks: blocks.map(k => ({ ...k, x: k.x - at.x, y: k.y - at.y, z: k.z - at.z })) };
}

export function describe(v) {
	if (v === null || v === undefined) return "nothing";
	if (isNum(v)) return `the number ${round(v)}`;
	if (typeof v === "string") return `the text ${JSON.stringify(v)}`;
	if (Array.isArray(v)) return "a list";
	if (isWord(v)) return `the unknown name ${v.word}`;
	return `a ${v.kind}`;
}

const COLORS = { red: "#d23c32", blue: "#2f6fd0", yellow: "#e8c437", green: "#3f9d4a", purple: "#7d4bc0", orange: "#e8862d", white: "#f2f2f2", black: "#202020", gray: "#8a8a8a", grey: "#8a8a8a", brown: "#7a5232", beige: "#d9c7a5", pink: "#e58fb0", cyan: "#3fb7c9", navy: "#24346b", teal: "#2b8a85", tan: "#c8a878", cream: "#efe6cf", wood: "#8a5a3c" };
export function colorOf(v, line) {
	if (v === undefined || v === null) return null;
	const text = isWord(v) ? v.word : v;
	if (typeof text !== "string") throw new ScriptError(`a colour is "#rrggbb" or a colour name, not ${describe(v)}`, line);
	if (/^#[0-9a-fA-F]{6}$/.test(text)) return text.toLowerCase();
	if (/^#[0-9a-fA-F]{3}$/.test(text)) return `#${[...text.slice(1)].map(ch => ch + ch).join("")}`.toLowerCase();
	const named = COLORS[text.toLowerCase().replace(/[\s_-]/g, "")];
	if (named) return named;
	throw new ScriptError(`unknown colour ${JSON.stringify(text)}: write "#rrggbb"`, line);
}

export const POSTURES = ["stand", "sit", "lie"];
export const SIZES = ["extreme close-up", "close-up", "medium close-up", "medium shot", "medium-wide shot", "wide shot", "extreme wide shot"];
export const VIEWS = ["front", "front three-quarter", "profile", "rear three-quarter", "back"];
export const LEVELS = ["ground", "low", "hip", "eye", "high", "overhead"];
// a framing word as written (wide, medium_wide, "medium-wide shot", close_up, ecu ...) -> the Studio's term
export const squash = s => String(s).toLowerCase().replace(/[^a-z]/g, "");
export function pickWord(v, list, what, line, aliases = {}) {
	const text = isWord(v) ? v.word : v;
	if (typeof text !== "string") throw new ScriptError(`${what} is one of ${list.join(", ")}, not ${describe(v)}`, line);
	const s = squash(text), hit = list.find(item => squash(item) === s || squash(item.replace(/ shot$/, "")) === s || squash(item.replace(/-up$/, "")) === s) ?? aliases[s];
	if (!hit) throw new ScriptError(`${what} is one of ${list.join(", ")}; got ${text}`, line);
	return hit;
}
export const SIZE_ALIASES = { ws: "wide shot", ms: "medium shot", mws: "medium-wide shot", mcu: "medium close-up", cu: "close-up", ecu: "extreme close-up", ews: "extreme wide shot", ls: "wide shot", long: "wide shot", full: "medium-wide shot", establishing: "extreme wide shot" };
export const VIEW_ALIASES = { side: "profile", threequarter: "front three-quarter", frontquarter: "front three-quarter", rear: "back", over: "rear three-quarter" };

const vocabOf = (list, aliases = {}) => new Set([...list.flatMap(item => [squash(item), squash(item.replace(/ shot$/, "")), squash(item.replace(/-up$/, ""))]), ...Object.keys(aliases)]);
const POSTURE_WORDS = vocabOf(POSTURES);
export const WORDS = { person: POSTURE_WORDS, pin: POSTURE_WORDS, shot: new Set([...vocabOf(SIZES, SIZE_ALIASES), ...vocabOf(VIEWS, VIEW_ALIASES), ...vocabOf(LEVELS), "left", "right", "shot", "travel"]) };

export function vec(v, n, what, line) {
	if (!Array.isArray(v) || !v.every(isNum) || !(Array.isArray(n) ? n.includes(v.length) : v.length === n)) throw new ScriptError(`${what} is a list of ${Array.isArray(n) ? n.join(" or ") : n} numbers, not ${describe(v)}`, line);
	return v;
}
export const num = (v, what, line) => { if (!isNum(v)) throw new ScriptError(`${what} is a number, not ${describe(v)}`, line); return v; };
export const intOf = (v, what, line) => { if (!isNum(v)) throw new ScriptError(`${what} is a frame number, not ${describe(v)}`, line); return Math.round(v); };

/** The scene's boxes as sculpt parts around the thing's spot (the recipe the Studio draws): [{ id, shape, size, position, rotation, color }]. */
export function thingRecipe(t) {
	return {
		version: 1,
		parts: t.blocks.map((k, i) => ({ id: `b${i + 1}`, shape: "box", size: [round(k.w), round(k.h), round(k.d)], position: [round(k.x), round(k.y + k.h / 2), round(k.z)], ...(k.turn ? { rotation: [0, round(k.turn), 0] } : {}), ...(k.color ? { color: k.color } : {}) })),
	};
}
