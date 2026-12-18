import { normalizeSceneForm } from "../scene-form.js";
import { NEW_CHARACTER_MODEL, PROXY_FIGURE_MODEL } from "../scenes.js";

// Box previs (src/scene-form.js): in a box project a person is a box person, a capsule figure (model proxy-figure) drawn
// as boxes, which is placed, turned, moved along its root path and given a posture (stand, sit, lie), with no body motion.
// A character new to the cast that is of the default rig model (or names none) becomes one on every add path (the UI,
// the starter figure, character.add, arrange_characters). An imported rig keeps its model. cast.js runs it on each
// write; loads, undo and redo do not pass there.
// value: the cast rows, or the cast state { characters }; prior: the rows before the write.
export function withFormLook(form, prior, value) {
	const rows = Array.isArray(value) ? value : value?.characters;
	if (normalizeSceneForm(form) !== "box" || !Array.isArray(rows)) return value;
	const known = new Set(prior.map(row => row.id));
	const fresh = row => row && typeof row === "object" && !known.has(row.id) && (row.model == null || row.model === NEW_CHARACTER_MODEL);
	const boxed = ({ look: _look, ...row }) => ({ ...row, model: PROXY_FIGURE_MODEL });
	// A new box person that sits or lies with no height of its own rests on what carries most of its body under it
	// (box-person-path.js restHeight, the Studio page's probe; absent elsewhere). Its facts come with the receipt.
	const probe = globalThis.__cozyclayBoxPerson;
	// So does one whose posture or spot an edit changes while its height stays as it was (a figure added standing and
	// then set to sit); one set to stand that way goes back to the floor.
	const priorOf = new Map(prior.map(row => [row.id, row]));
	const rested = row => {
		if (!probe || row?.model !== PROXY_FIGURE_MODEL) return row;
		const before = priorOf.get(row.id);
		const moved = !before || before.posture !== row.posture || before.x !== row.x || before.z !== row.z;
		const ownHeight = before ? before.y !== row.y : Number.isFinite(row.y) && row.y > 0;
		if (!moved || ownHeight) return row;
		if (!["sit", "lie"].includes(row.posture)) return before && before.posture !== row.posture && (row.y ?? 0) > 0 ? { ...row, y: 0 } : row;
		const rest = probe.restHeight(row.posture, Number(row.x) || 0, Number(row.z) || 0, Number(row.rot) || 0, Number(row.scale) || 1);
		return rest.y !== (row.y ?? 0) ? { ...row, y: rest.y } : row;
	};
	const next = rows.map(row => rested(fresh(row) ? boxed(row) : row));
	return Array.isArray(value) ? next : { ...value, characters: next };
}
