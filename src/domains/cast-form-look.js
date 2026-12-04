import { lookForForm } from "../scene-form.js";

// A character new to the cast that names no look of its own takes the project form's (src/scene-form.js): in a box
// project every add path (the UI, the starter figure, character.add, arrange_characters, the motion tool's install)
// makes a box person. cast.js runs it on each write; loads, undo and redo do not pass there.
// value: the cast rows, or the cast state { characters }; prior: the rows before the write.
export function withFormLook(form, prior, value) {
	const look = lookForForm(form);
	const rows = Array.isArray(value) ? value : value?.characters;
	if (!look || !Array.isArray(rows)) return value;
	const known = new Set(prior.map(row => row.id));
	const next = rows.map(row => row && typeof row === 'object' && !Object.hasOwn(row, 'look') && !known.has(row.id) ? { ...row, look } : row);
	return Array.isArray(value) ? next : { ...value, characters: next };
}
