// Box previs (src/scene-form.js): how a capsule figure (box person) meets the drawn set over its whole path, as facts
// for the model (rule 6): what carries its body and how much of it, what overlaps the body and how deep, how far it moves
// while seated or lying, and how a seated one is turned against its seat. Measurements only: no fact says what to do, and
// nothing here picks a spot or moves a figure (rule 4); the one height it gives is a sitting or lying figure's rest when
// the model names none (restHeight), and that height is measured again like any other.
// No three.js here: the Studio hands in a view of the drawn set (box-person-probe.js):
//   column(x, z)             -> [{ id, bottom, top }] the solid each drawn object fills along the vertical line at (x, z)
//   along(origin, dir, far)  -> [{ id, distance }] what a level ray from origin { x, y, z } along dir { x, z } meets
//   front(id)                -> degrees | null: the yaw of the object's front, its local +z (one convention, every object)
import { isProxyFigure } from "./scenes.js";
import { placementAt } from "./root-path.js";
import {
	PROXY_BODY_HEIGHT, PROXY_BODY_RADIUS, PROXY_HEAD_LIFT, PROXY_HEAD_RADIUS, PROXY_SIT_BACK, PROXY_SIT_HANG,
	PROXY_SIT_KNEE, PROXY_SIT_LEG_RADIUS, PROXY_SIT_TORSO_HEIGHT, PROXY_SIT_TORSO_RADIUS,
} from "./proxy-figure-shape.js";

/** A surface this close to the body's underside carries it; an overlap deeper than this is one. Metres. */
const TOUCH = 0.03;
/** The highest surface a sitting or lying figure rests on when the model gives no height, metres over the floor. */
const REST_REACH = Object.freeze({ sit: 0.9, lie: 1.2 });
/** How far behind a seated figure's back its seat is looked for, metres. */
const BEHIND = 1;
/** The path is measured every this many frames, and at each pin's frame and the frame before it. */
const FRAME_STEP = 4;
/** Facts told per figure, earliest first. */
const PER_FIGURE = 10;
const r2 = v => Math.round(v * 100) / 100;
const wrap = deg => { const d = ((deg + 180) % 360 + 360) % 360 - 180; return d === -180 ? 180 : d; };

// The body as proxy-figure-parts.js draws it, from the same numbers (proxy-figure-shape.js), in the figure's own frame
// (x to its right, z the way it faces, heights over its underside, the pin at the origin).
const SIT = { torsoR: PROXY_SIT_TORSO_RADIUS, back: PROXY_SIT_BACK, legR: PROXY_SIT_LEG_RADIUS, knee: PROXY_SIT_KNEE, hang: PROXY_SIT_HANG };
const HEAD_TOP = PROXY_HEAD_LIFT + PROXY_HEAD_RADIUS;

/**
 * Points over the body of a figure in `posture`, each with the body's height bands above it ([part, from, to] over the
 * underside) and `carries` when it bears on what is under it (a seat under the hips and thighs, a bed under the length).
 * `lift`: the figure's height over the floor (a seated figure's lower legs hang from the knees to the floor).
 */
function bodySamples(posture, lift = 0) {
	if (posture === "sit") {
		const torso = PROXY_SIT_TORSO_HEIGHT, b = SIT.back, leg = 2 * SIT.legR;
		const hips = [[-0.1, b - 0.07], [0.1, b - 0.07], [-0.1, b + 0.07], [0.1, b + 0.07], [0, b]].map(([x, z], i) => ({ x, z, part: "hips", carries: true,
			bands: i === 4 ? [["torso", 0, torso], ["head", torso, torso + HEAD_TOP]] : [["torso", 0, torso]] }));
		const thighs = [0.12, 0.27, 0.42].flatMap(z => [-0.06, 0.06].map(x => ({ x, z, part: "thighs", carries: true, bands: [["thighs", 0, leg]] })));
		const shins = lift > SIT.hang ? [{ x: 0, z: SIT.knee, part: "lower legs", carries: false, bands: [["lower legs", -lift, 0]] }] : [];
		return [...hips, ...thighs, ...shins];
	}
	if (posture === "lie") {
		// on its back with the feet on the pin and the head ahead (proxy-figure-shape.js): a point `fromFeet` metres up the
		// standing body lies at z = fromFeet
		const d = 2 * PROXY_BODY_RADIUS, along = (fromFeet, part) => [-0.1, 0.1].map(x => ({ x, z: fromFeet, part, carries: true, bands: [[part, 0, d]] }));
		return [...along(0.15, "legs"), ...along(0.45, "legs"), ...along(0.8, "torso"), ...along(1.1, "torso"),
			{ x: 0, z: PROXY_BODY_HEIGHT + PROXY_HEAD_LIFT, part: "head", carries: false, bands: [["head", PROXY_BODY_RADIUS - PROXY_HEAD_RADIUS, PROXY_BODY_RADIUS + PROXY_HEAD_RADIUS]] }];
	}
	const body = [["legs", 0, 0.8], ["torso", 0.8, PROXY_BODY_HEIGHT]];
	return [{ x: 0, z: 0, part: "feet", carries: true, bands: [...body, ["head", PROXY_BODY_HEIGHT, PROXY_BODY_HEIGHT + HEAD_TOP]] },
		...[[0.15, 0], [-0.15, 0], [0, 0.15], [0, -0.15]].map(([x, z]) => ({ x, z, part: "feet", carries: true, bands: body }))];
}

/** A point of the figure's own frame on the floor plan: yaw `heading` degrees (0 faces +z, positive toward +x), `scale`. */
function toWorld(place, sample, scale) {
	const a = (place.heading ?? 0) * Math.PI / 180, s = Math.sin(a), c = Math.cos(a), x = sample.x * scale, z = sample.z * scale;
	return { x: place.x + x * c + z * s, z: place.z - x * s + z * c };
}

/** What the underside at height y rests on in one column: on a surface, sunk into a solid, or over a gap. */
function restOf(column, y) {
	let rest = { id: null, top: 0 };
	for (const iv of column) if (iv.bottom <= y + TOUCH && iv.top > rest.top) rest = iv;
	if (Math.abs(rest.top - y) <= TOUCH) return { how: "on", id: rest.id };
	return rest.top > y ? { how: "in", id: rest.id } : { how: "over", id: rest.id, gap: y - rest.top };
}

/**
 * The height a figure in `posture` rests at over (x, z) facing `heading` when the model gives none: of every drawn top
 * within REST_REACH under the points that bear its weight (a seated figure's hips, a lying one's length), the one that
 * carries most of them (the higher on a tie), so a seam or a gap under one point does not drop the figure through.
 * { y, on }: on is the object that carries most of them, null for the floor. A standing figure rests on the floor.
 */
export function restHeight({ posture, x, z, heading = 0, scale = 1, set }) {
	const reach = REST_REACH[posture];
	if (!reach || !set) return { y: 0, on: null };
	const columns = bodySamples(posture).filter(s => s.carries && (posture !== "sit" || s.part === "hips")).map(s => { const at = toWorld({ x, z, heading }, s, scale); return set.column(at.x, at.z); });
	const tops = [0, ...columns.flatMap(column => column.map(iv => iv.top)).filter(top => top > TOUCH && top <= reach)];
	let best = { y: 0, carried: -1, on: null };
	for (const top of tops) {
		const by = new Map();
		for (const column of columns) { const rest = restOf(column, top); if (rest.how === "on") by.set(rest.id, (by.get(rest.id) ?? 0) + 1); }
		const carried = [...by.values()].reduce((sum, n) => sum + n, 0);
		if (carried > best.carried || (carried === best.carried && top > best.y)) best = { y: top, carried, on: [...by].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null };
	}
	return { y: r2(best.y), on: best.on };
}

/** One placement of a figure measured against the set: per part what carries it, what overlaps the body, and its seat. */
function measure(place, scale, set) {
	const posture = place.posture ?? "stand", y = Number.isFinite(place.y) ? place.y : 0, parts = new Map(), inside = new Map();
	for (const sample of bodySamples(posture, y / scale)) {
		const at = toWorld(place, sample, scale), column = set.column(at.x, at.z);
		if (sample.carries) {
			const rest = restOf(column, y), part = parts.get(sample.part) ?? { total: 0, rests: [] };
			part.total += 1; part.rests.push(rest); parts.set(sample.part, part);
		}
		for (const iv of column) for (const [band, from, to] of sample.bands) {
			const depth = Math.min(iv.top, y + to * scale) - Math.max(iv.bottom, y + from * scale);
			if (depth <= TOUCH) continue;
			const seen = inside.get(iv.id) ?? { depth: 0, parts: new Set() };
			seen.depth = Math.max(seen.depth, depth); seen.parts.add(band); inside.set(iv.id, seen);
		}
	}
	const result = { posture, y: r2(y), heading: place.heading ?? 0, x: place.x, z: place.z, parts, inside };
	if (posture !== "sit") return result;
	// the seat: the object under most of the hips; its front against the figure's, and how far behind the back it is
	const count = new Map();
	for (const rest of parts.get("hips")?.rests ?? []) if (rest.id && rest.how !== "over") count.set(rest.id, (count.get(rest.id) ?? 0) + 1);
	const seat = [...count].sort((a, b) => b[1] - a[1])[0]?.[0];
	if (!seat) return result;
	const front = set.front?.(seat), a = (place.heading ?? 0) * Math.PI / 180, back = { x: -Math.sin(a), z: -Math.cos(a) }, behind = -(SIT.back - SIT.torsoR) * scale;
	const distances = [0.2, 0.45, 0.7].flatMap(h => (set.along?.({ x: place.x, y: y + h * scale, z: place.z }, back, behind + BEHIND) ?? []).filter(hit => hit.id === seat).map(hit => hit.distance));
	result.seat = { id: seat, angle: Number.isFinite(front) ? Math.round(wrap((place.heading ?? 0) - front)) : null, backGap: distances.length ? r2(Math.min(...distances) - behind) : null };
	return result;
}

const POSTURE_WORDS = { stand: "standing", sit: "sitting", lie: "lying" };

/** The observations of one measured placement, each with the key that joins it to the same one at the next sample. */
function observations(m, moving, label) {
	const out = [], word = m.posture === "stand" && moving ? "walking" : POSTURE_WORDS[m.posture] ?? m.posture;
	// a walking figure's shares shift as its feet cross an edge, so its support is told by what carries it, not how much
	const partText = [], partKey = [], share = g => (word === "walking" ? "" : ` ${g.pct}%`);
	// standing: told when an object carries it or it is over a gap (feet sunk into an object are told as an overlap)
	let told = m.posture !== "stand" || m.y > TOUCH;
	for (const [part, { total, rests }] of m.parts) {
		const groups = new Map();
		for (const rest of rests) {
			const key = `${rest.how}|${rest.id}`, group = groups.get(key) ?? { ...rest, n: 0, gap: 0 };
			group.n += 1; group.gap = Math.max(group.gap, rest.gap ?? 0); groups.set(key, group);
			if ((rest.how === "on" && rest.id !== null) || rest.how === "over") told = true;
		}
		const rows = [...groups.values()].sort((a, b) => b.n - a.n).map(g => ({ ...g, pct: Math.round(100 * g.n / total) }));
		partKey.push(`${part}:${rows.map(g => `${g.how}${g.id}${share(g)}${g.how === "over" ? Math.round(g.gap * 20) : ""}`).sort().join(",")}`);
		partText.push(`${part} ${rows.map(g => g.how === "on" ? `on ${label(g.id)}${share(g)}` : g.how === "in" ? `sunk into ${label(g.id)}${share(g)}` : `${r2(g.gap)} m over ${label(g.id)}${share(g)}`).join(", ")}`);
	}
	if (told) out.push({ key: `support|${m.posture}|${m.y}|${partKey.join(";")}`, kind: "support", posture: m.posture, y: m.y,
		text: f => `${f} ${word} at y ${m.y}: ${partText.join("; ")}` });
	for (const [id, seen] of m.inside) out.push({ key: `inside|${id}|${word}`, kind: "inside", objectId: id, depthM: seen.depth, parts: seen.parts,
		text: (f, span) => `${f} ${word}: overlaps ${label(id)} at the ${[...span.parts].join(", ")}, up to ${r2(span.depthM)} m of their height` });
	if (m.seat) {
		const { id, angle, backGap } = m.seat;
		out.push({ key: `facing|${id}|${angle}|${backGap === null ? "-" : Math.round(backGap * 20)}`, kind: "facing", objectId: id, angleDeg: angle, backGapM: backGap,
			text: f => `${f} sitting on ${label(id)}: its front is ${angle === null ? "at an unknown angle" : `${angle} deg`} from ${id}'s front (local +z); ${backGap === null ? `nothing of ${id} within ${BEHIND} m behind its back` : `its back is ${backGap} m from ${id} behind it`}` });
	}
	return out;
}

/** The frames a figure's path is measured at: every FRAME_STEP up to its last pin, and each pin's frame and the one before. */
function sampleFrames(character, frameCount) {
	const pins = character.layer?.waypoints ?? [], last = Math.min(frameCount - 1, Math.max(0, ...pins.map(pin => pin.frame)));
	const frames = new Set([0]);
	for (let f = FRAME_STEP; f < last; f += FRAME_STEP) frames.add(f);
	for (const pin of pins) if (pin.frame < frameCount) { frames.add(pin.frame); if (pin.frame > 0) frames.add(pin.frame - 1); }
	return [...frames].sort((a, b) => a - b);
}

/**
 * The facts of one capsule figure's whole path (its start spot and pins, as the stage samples them: root-path.js)
 * against the drawn set, earliest first: rows { characterId, frames [first, last], kind, text, ... } with kind
 * support (what carries each part, how much of it, the gap under the rest), inside (an object that overlaps the body:
 * which parts, how deep), facing (a seated figure's front against its seat's front, and its back's distance from the
 * seat behind it), travel (how far it moves while sitting or lying), or clear (none of these all along).
 */
export function figureFacts({ character, frameCount = 1, set, label = id => id ?? "the floor" }) {
	const scale = Number.isFinite(character.scale) && character.scale > 0 ? character.scale : 1, frames = sampleFrames(character, Math.max(1, frameCount));
	const end = Math.max(0, frameCount - 1), cache = new Map(), spans = [], open = new Map(), travel = [];
	let previous = null, moving = null;
	frames.forEach((frame, i) => {
		const at = placementAt(character, frame), place = { x: at.x ?? 0, z: at.z ?? 0, y: at.y, heading: at.rot ?? 0, posture: at.posture ?? "stand" };
		const key = JSON.stringify([place.x, place.z, place.y, place.heading, place.posture].map(v => typeof v === "number" ? Math.round(v * 1000) : v));
		if (!cache.has(key)) cache.set(key, measure(place, scale, set));
		const m = cache.get(key), next = frames[i + 1], last = next === undefined ? end : next - 1, moved = previous ? Math.hypot(m.x - previous.x, m.z - previous.z) : 0;
		// travel while seated or lying: the same posture at both ends of a step that moves
		if (previous && moved > 0.005 && m.posture !== "stand" && previous.posture === m.posture) {
			if (moving && moving.posture === m.posture && moving.last >= frames[i - 1]) { moving.distance += moved; moving.last = frame; }
			else { moving = { posture: m.posture, first: frames[i - 1], last: frame, distance: moved }; travel.push(moving); }
		}
		const seen = new Set();
		for (const row of observations(m, moved > 0.005, label)) {
			seen.add(row.key);
			const span = open.get(row.key);
			if (span) { span.last = last; if (row.depthM > span.depthM) span.depthM = row.depthM; for (const part of row.parts ?? []) span.parts.add(part); }
			else { const fresh = { ...row, first: frame, last, parts: new Set(row.parts ?? []) }; open.set(row.key, fresh); spans.push(fresh); }
		}
		for (const key of [...open.keys()]) if (!seen.has(key)) open.delete(key);
		previous = m;
	});
	const frameText = (first, last) => first === last ? `frame ${first}` : `frames ${first}-${last}`;
	const facts = spans.map(span => {
		const { kind, objectId, posture, y, angleDeg, backGapM } = span;
		return { characterId: character.id, frames: [span.first, span.last], kind, text: span.text(frameText(span.first, span.last), span).slice(0, 240),
			...(objectId !== undefined && objectId !== null ? { objectId } : {}), ...(kind === "support" ? { posture, y } : {}), ...(kind === "inside" ? { depthM: r2(span.depthM) } : {}),
			...(kind === "facing" ? { angleDeg, backGapM } : {}) };
	});
	for (const move of travel.filter(move => move.distance > 0.05)) facts.push({ characterId: character.id, frames: [move.first, move.last], kind: "travel", distanceM: r2(move.distance),
		text: `${frameText(move.first, move.last)}: moves ${r2(move.distance)} m while ${POSTURE_WORDS[move.posture]}` });
	if (!facts.length) facts.push({ characterId: character.id, frames: [0, end], kind: "clear", text: `${frameText(0, end)}: on the floor, and no object overlaps the body` });
	return facts.sort((a, b) => a.frames[0] - b.frames[0]).slice(0, PER_FIGURE);
}

/**
 * boxPersonFacts(scene) -> Map(characterId -> facts): every capsule figure's whole path measured against the drawn set.
 * scene: { characters, objects (the records, for names), frameCount, set }. Hidden figures are left out.
 */
export function boxPersonFacts({ characters = [], objects = [], frameCount = 1, set }) {
	const facts = new Map();
	if (!set) return facts;
	const names = new Map(objects.map(o => [o.id, o.name]));
	const label = id => { if (id === null || id === undefined) return "the floor"; const name = names.get(id); return name && name !== id ? `${id} "${String(name).slice(0, 40)}"` : id; };
	for (const character of characters) if (isProxyFigure(character) && !character.hidden) facts.set(character.id, figureFacts({ character, frameCount, set, label }));
	return facts;
}

/**
 * The facts a receipt carries after an edit: those of each capsule figure the edit named (affectedIds) or whose facts it
 * changed (an object moved from under a seated figure), from the measurements `before` and `after` the edit. [] when none.
 */
export function changedFacts({ before = new Map(), after = new Map(), affectedIds = [] }) {
	const named = new Set(affectedIds), same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
	return [...after].filter(([id, facts]) => named.has(id) || !same(before.get(id), facts)).flatMap(([, facts]) => facts);
}

/**
 * The height a new pin of a capsule figure rests at (cast.js addCharacterWaypoint through the probe): its own y when
 * given, else what carries its body there (`rest(posture, x, z, heading, scale)` -> { y }), facing the heading it has at
 * the pin as root-path.js draws it (a pin without one faces the way it arrived). `before`: the pins ahead of it in frame
 * order; `start`: its own spot at frame 0.
 */
export function pinRest(rest, { character, before, start, x, z, posture, height, facing }) {
	if (Number.isFinite(height)) return Math.round(height * 100) / 100;
	const now = posture ?? [...before].reverse().find(pin => pin.posture)?.posture ?? character.posture ?? "stand";
	const turn = (from, to) => (to.x !== from.x || to.z !== from.z ? Math.atan2(to.x - from.x, to.z - from.z) * 180 / Math.PI : from.heading);
	let prev = { ...start, heading: Number.isFinite(character.rot) ? character.rot : 0 };
	for (const pin of before) prev = { ...pin, heading: Number.isFinite(pin.heading) ? pin.heading : turn(prev, pin) };
	const faces = Number.isFinite(facing) ? facing : turn(prev, { x, z }) ?? character.rot ?? 0;
	return rest(now, x, z, faces, character.scale ?? 1).y;
}
