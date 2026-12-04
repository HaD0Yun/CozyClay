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
	const next = rows.map(row => (fresh(row) ? boxed(row) : row));
	return Array.isArray(value) ? next : { ...value, characters: next };
}
