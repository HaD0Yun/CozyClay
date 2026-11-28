// The stand-ins of earlier motions that an install leaves without a use (motion-run.mjs). Each stand-in remembers the
// run that made it and the prop it stands for (src/object-made.js made.motion, made.prop). Once no take of the open
// scene plays that run and the new motion does not use the object, it is a leftover: removed with the install (one
// more undo step of it) when it is still the plain box, ball or cube a motion made, named by its prop, with no note,
// no group and no bone, and its record is the one the last install that placed it left (remembered here while this
// process runs); any other is kept as it is and said (rule 7: what someone changed is never removed, and what cannot
// be shown unchanged counts as changed).
import { GREY_BOX } from "../../src/object-colors.js";
import { keptTakes } from "./motion-kept.mjs";

// `${scene} ${id}` -> the record an install left a stand-in it placed with (motion-draft.mjs compares records the same way)
const left = new Map();
const recordOf = row => JSON.stringify(Object.keys(row).filter(key => key !== "tops" && key !== "parts").sort().map(key => [key, row[key]]));

/** True when `row` is a stand-in as a motion makes one: a plain sculpt of one sharp box at scale 1, or a cube or a
 *  sphere, in the catalogue grey all three are made in (a stand-in's colour is never set), named by its prop. */
export function plainStandIn(row) {
	const made = row?.made;
	if (!made?.motion || row.note || row.parent || row.attach || row.hidden || String(row.name) !== String(made.prop ?? "")) return false;
	if (row.color !== GREY_BOX) return false;
	if (row.renderer === "sculpt") {
		const parts = row.recipe?.parts;
		// the one part as the Studio keeps install.js standInRecipe: unturned, in the same grey, nothing else said of it
		return [row.scaleX, row.scaleY, row.scaleZ].every(v => v === 1) && Array.isArray(parts) && parts.length === 1 && parts[0].id === "box" && parts[0].shape === "box" && !parts[0].roundness
			&& (parts[0].rotation ?? []).every(v => v === 0) && (parts[0].color ?? GREY_BOX) === GREY_BOX
			&& Object.keys(parts[0]).every(key => ["id", "shape", "size", "position", "rotation", "color", "roundness"].includes(key));
	}
	return (row.renderer === "cube" || row.renderer === "sphere") && !row.recipe;
}

/** The record of each stand-in among `ids` as an install left it (rows: describe's, read after the install). */
export function rememberLeft(scene, rows, ids) {
	for (const row of Array.isArray(rows) ? rows : []) if (row?.made?.motion && ids.has(row.id)) left.set(`${scene} ${row.id}`, recordOf(row));
}

/**
 * { remove: [id], kept: [id] } of the objects (describe answer rows) made as a stand-in by another run than `name`,
 * that no take plays (`playing`: the run names of the takes the open scene plays after the install) and the new
 * motion does not use (`used`: the Studio ids its install placed or moved). remove: the plain ones whose record is
 * the one an install left (rememberLeft, of `scene`); kept: every other.
 */
export function leftoversOf(objects, { name, playing, used, scene }) {
	const remove = [], kept = [];
	for (const row of Array.isArray(objects) ? objects : []) {
		const motion = row?.made?.motion;
		if (!motion || motion === name || playing.has(motion) || used.has(row.id)) continue;
		(plainStandIn(row) && left.get(`${scene} ${row.id}`) === recordOf(row) ? remove : kept).push(row.id);
	}
	return { remove, kept };
}

/**
 * Inside an install that went through (done: installClip's answer; now: describe's answer read after it; scene: a
 * key of the open scene): the leftovers of earlier motions, the unchanged plain ones removed with run, and the
 * stand-ins this install placed remembered as it left them. -> { removed?, kept? } (each only when there is one) or
 * null. name: this motion's run. kept also holds one whose removal the Studio refused.
 */
export async function oldStandIns({ now, run, name, done, scene }) {
	const playing = new Set(Object.values(keptTakes(now).kept).map(entry => entry.name));
	const used = new Set([...Object.values(done.placed ?? {}), ...Object.values(done.lines ?? {}).flat(), ...(done.moving ?? []), ...(done.objectIds ?? [])]);
	const { remove, kept } = leftoversOf(now?.objects, { name, playing, used, scene });
	const removed = remove.length && await run("object.remove", { ids: remove }) ? remove : [];
	rememberLeft(scene, now?.objects, used);
	const stays = [...kept, ...remove.filter(id => !removed.includes(id))];
	return removed.length || stays.length ? { ...(removed.length ? { removed } : {}), ...(stays.length ? { kept: stays } : {}) } : null;
}
