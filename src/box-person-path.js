// Box previs (src/scene-form.js): how a box person meets the drawn set over its whole path, as facts
// for the model (rule 6): what carries its body and how much of it, what overlaps the body and how deep, how far it moves
// while seated or lying, and how a seated one is turned against its seat. Measurements only: no fact says what to do, and
// nothing here picks a spot or moves a figure (rule 4); the one height it gives is a sitting or lying box's rest when
// the model names none (restHeight), and that height is measured again like any other.
// The measures are the kernel's (crate cc-measure person.rs over the drawn set, page.rs `measure.restHeight` and
// `measure.personFacts`; page_facts.rs `measure.pinRest`): the Studio hands in a view of the drawn set
// (box-person-probe.js kernelSetView), whose `set` handle names it to the kernel.
import { measureKernel } from "./kernel/measure-kernel.js";
import { factCall } from "./kernel/facts-call.js";

/** What placementAt reads of a cast row (camera-kernel.js `placed`), with the fields the facts name. */
const castRow = c => ({ id: c.id, model: c.model, posture: c.posture, x: c.x, y: c.y, z: c.z, rot: c.rot, scale: c.scale, hidden: c.hidden,
	...(c.layer?.waypoints ? { layer: { waypoints: c.layer.waypoints } } : {}), ...(c.placementKeys !== undefined ? { placementKeys: c.placementKeys } : {}) });

/**
 * The height a figure in `posture` rests at over (x, z) facing `heading` when the model gives none: of every drawn top
 * within reach under the points that bear its weight (the whole footprint of the box), the one that carries most of
 * them (the higher on a tie). { y, on }: on is the object that carries most of them, null for the floor. A standing
 * figure rests on the floor.
 */
export function restHeight({ posture, x, z, heading = 0, scale = 1, set }) {
	if (!set?.set) return { y: 0, on: null };
	return measureKernel("measure.restHeight", { set: set.set, posture, x, z, heading, scale }) ?? { y: 0, on: null };
}

/**
 * boxPersonFacts(scene) -> Map(characterId -> facts): every box person's whole path measured against the drawn set,
 * earliest first: rows { characterId, frames [first, last], kind, text, ... } with kind support, inside, facing, travel or
 * clear. scene: { characters, objects (the records, for names), frameCount, set }. Hidden figures are left out.
 */
export function boxPersonFacts({ characters = [], objects = [], frameCount = 1, set }) {
	if (!set?.set) return new Map();
	const rows = measureKernel("measure.personFacts", { set: set.set, characters: characters.map(castRow), objects: objects.map(o => ({ id: o.id, name: o.name })), frameCount });
	return new Map(rows ?? []);
}

/**
 * The facts a receipt carries after an edit: those of each box person the edit named (affectedIds) or whose facts it
 * changed (an object moved from under a seated figure), from the measurements `before` and `after` the edit. [] when none.
 */
export function changedFacts({ before = new Map(), after = new Map(), affectedIds = [] }) {
	const named = new Set(affectedIds), same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
	return [...after].filter(([id, facts]) => named.has(id) || !same(before.get(id), facts)).flatMap(([, facts]) => facts);
}

/**
 * The height a new pin of a box person rests at (cast.js addCharacterWaypoint through the probe): its own y when
 * given, else what carries its body there (`rest(posture, x, z, heading, scale)` -> { y }), facing the heading it has at
 * the pin as root-path.js draws it (a pin without one faces the way it arrived). `before`: the pins ahead of it in frame
 * order; `start`: its own spot at frame 0.
 */
export function pinRest(rest, { character, before, start, x, z, posture, height, facing }) {
	const pin = ({ x: px, z: pz, heading, posture: pp }) => ({ x: px, z: pz, heading, posture: pp });
	const asked = factCall("measure.pinRest", { character: { rot: character.rot, posture: character.posture }, before: (before ?? []).map(pin), start: start && { x: start.x, z: start.z }, x, z, posture, height, facing });
	return "height" in asked ? asked.height : rest(asked.posture, x, z, asked.heading, character.scale ?? 1).y;
}
