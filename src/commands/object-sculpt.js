// object.sculpt (docs/sculpt-from-image.md): with `id` it re-sculpts that object in place (one undo), and a
// non-sculpt object (a cube, a sphere) becomes a sculpt keeping its id, place, turn, scale, path, parent and
// name; without `id` it creates one. A refused part or edit is left out and reported, the rest lands
// (the kernel's cc-shape recipe_partial.rs); a call where nothing can land is refused whole.
import { createSculptObject, normalizeSceneObject, setSceneObjectParent, updateSceneObject, SCULPT_KIND } from '../kernel/doc-store.js';
import { expandSculptParts, normalizeSculptRecipe, normalizeSculptRecipeKeeping, patchSculptRecipeKeeping, sculptBounds, sculptBuildReport, sculptRefusalExample, sculptRefusalPath, sculptSurfaceReport } from '../kernel/sculpt-kernel.js';
import { StudioProtocolError } from '../studio-agent-protocol.js';
import { madeArgs, madeFields } from '../object-made.js';
import { boxPart } from '../sculpt-box.js';

const argumentFail = (message, path, rule = 'check') => { throw new StudioProtocolError('INVALID_ARGUMENT', message, { path, rule }); };
const WARNING_ID = /^[A-Za-z0-9][A-Za-z0-9._:-]*$/;
// Fields a sculpt record does not take from the object it replaces: what the recipe decides.
const RECIPE_OWNED = new Set(['renderer', 'recipe', 'footprint', 'height']);

/** One warning per left-out part or edit: its path, the reason and the accepted range (receipt warnings hold 120 characters). */
function leftOutWarnings(skipped) {
	return skipped.map(item => {
		const text = `Left out ${item.error}`;
		return { code: 'PART_REFUSED', ...(item.id && WARNING_ID.test(item.id) ? { id: item.id } : {}), message: text.length > 120 ? `${text.slice(0, 119)}…` : text };
	});
}
/** One warning per value taken in another form than sent (the recipe's `read`): what was used. */
const readWarnings = read => (read ?? []).map(text => ({ code: 'PART_READ', message: text.length > 120 ? `${text.slice(0, 119)}…` : text }));

// Arithmetic the result states, done by the engine when the call asks for it (both off by default: a call that
// leaves them out lands as before).
export const SCULPT_FITS = {
	boxes: { type: 'object', properties: {}, additionalProperties: true, description: 'Instead of recipe or edits, a whole box layout { partId: [width,height,depth,x,bottomY,z,fields?] }. Metres on a 1 mm grid. X,Z are centres. Optional fields like {color, mirror, material} are ordinary box part fields.' },
	inMetres: { type: 'boolean', description: 'with recipe and the id of an object whose scale is not 1: the recipe is in metres as drawn; the object is set to scale 1, said in the summary' },
	stand: { type: 'boolean', description: 'every part moves up or down by one amount so the lowest point is the base (y 0), as the box check measures it; said in the summary' },
};

// Expand once, before partial validation. The same recipe checks, size and
// contact measurements, receipts, edits and undo apply to either notation.
function boxRecipe(args) {
	if (args.recipe !== undefined || args.edits !== undefined) argumentFail('$.args.boxes replaces recipe or edits. Send only one.', '$.args.boxes', 'variant');
	const entries = Object.entries(args.boxes);
	if (!entries.length || entries.length > 48) argumentFail('$.args.boxes needs 1 to 48 named boxes.', '$.args.boxes', 'items');
	const parts = entries.map(([id, row]) => {
		const fields = row?.[6] ?? {};
		if (!Array.isArray(row) || row.length < 6 || row.length > 7 || !row.slice(0, 6).every(Number.isFinite)
			|| (row.length === 7 && (!row[6] || typeof fields !== 'object' || Array.isArray(fields)))
			|| ['id', 'shape', 'size', 'position'].some(key => Object.hasOwn(fields, key))) {
			argumentFail('$.args.boxes: use { partId: [width,height,depth,x,bottomY,z,fields?] }. Do not repeat id, shape, size or position in fields.', '$.args.boxes');
		}
		return boxPart(id, ...row);
	});
	return { version: 1, parts };
}

/** The recipe moved up or down so its lowest drawn point is y 0: its top-level parts move, the rest go with them. */
function standing(recipe) {
	const lowest = sculptBounds(recipe).min[1];
	if (!lowest) return { recipe, said: '' };
	const moved = normalizeSculptRecipe({ ...recipe, parts: recipe.parts.map(part => (part.parent ? part : { ...part, position: [part.position[0], part.position[1] - lowest, part.position[2]] })) });
	return moved.ok ? { recipe: moved.recipe, said: ` Stand: parts moved ${lowest > 0 ? 'down' : 'up'} ${Math.abs(lowest)} m.` } : { recipe, said: ` Stand not done: ${moved.error}.`.slice(0, 120) };
}

/** A non-sculpt object turned into a sculpt: every field a sculpt record carries comes from the object, except what the recipe
 * decides; it stays the object it was, so who made it and its note stay too (object-made.js). */
function sculptInPlace(target, recipe, rows) {
	const made = createSculptObject({ recipe }, rows.filter(row => row.id !== target.id)).object;
	const kept = Object.fromEntries(Object.keys(made).filter(key => !RECIPE_OWNED.has(key) && Object.hasOwn(target, key)).map(key => [key, target[key]]));
	return normalizeSceneObject({ ...made, ...kept, ...madeFields(target) });
}

export function sculptMethod({ owned, objectOf, changed }) {
	return args => {
		if (args.boxes !== undefined) args = { ...args, recipe: boxRecipe(args) };
		const before = owned().read();
		if ((args.recipe === undefined) === (args.edits === undefined)) argumentFail(`$.args: give exactly one of recipe (a whole recipe { version: 1, parts: [...] }) or edits (part by part, with id)${args.recipe === undefined ? '; neither was sent' : '; both were sent'}.`, '$.args.recipe', 'variant');
		if (args.edits !== undefined && args.id === undefined) argumentFail('$.args.edits patch an existing sculpt: give its id (an object id whose kind is sculpt), or send a whole recipe without id to make a new one.', '$.args.id', 'missing');
		const target = args.id === undefined ? null : objectOf(args.id);
		let refused, changedParts = null;
		if (args.edits !== undefined) {
			if (target.renderer !== SCULPT_KIND) argumentFail(`$.args.id: ${args.id} is a ${target.renderer}, not a sculpt; edits patch a sculpt only. A whole recipe with this id turns it into a sculpt in place.`, '$.args.id');
			refused = patchSculptRecipeKeeping(target.recipe, args.edits);
			changedParts = refused.changed;
		} else refused = normalizeSculptRecipeKeeping(args.recipe);
		// The failing recipe field rides on the refusal for studio:refused (#1042); a shape's refusal adds a valid example of it.
		if (!refused.ok) {
			// Every item refused: the head names one, the rest follow. A recipe-wide limit: every item left out before it is listed too.
			const others = refused.skipped.filter(item => item.error !== refused.error).slice(0, 6).map(item => item.error).join(' | ');
			const more = !others ? '' : (refused.allRefused ? ` Every ${args.edits ? 'edit' : 'part'} was refused; the others: ${others}` : ` Also refused: ${others}`).slice(0, 900);
			throw new StudioProtocolError('INVALID_ARGUMENT', `Recipe refused at ${refused.error}${sculptRefusalExample(refused.example)}${more}`, { path: sculptRefusalPath(refused.path), rule: 'recipe' });
		}
		const stood = args.stand === true ? standing(refused.recipe) : { recipe: refused.recipe, said: '' };
		refused = { ...refused, recipe: stood.recipe };
		const was = target ? [target.scaleX ?? 1, target.scaleY ?? 1, target.scaleZ ?? 1] : [1, 1, 1];
		const metres = args.inMetres === true && args.recipe !== undefined && was.some(value => value !== 1);
		const patch = { ...(args.placement ?? {}), ...(args.name === undefined ? {} : { name: args.name }), ...(metres ? { scaleX: 1, scaleY: 1, scaleZ: 1 } : {}) };
		let objectId = args.id, converted = null;
		if (target && target.renderer !== SCULPT_KIND) {
			converted = target.renderer;
			const sculpted = sculptInPlace(target, refused.recipe, before);
			owned().write(updateSceneObject(before.map(row => (row.id === target.id ? sculpted : row)), target.id, patch));
		} else if (target) owned().write(updateSceneObject(before, objectId, { ...patch, recipe: refused.recipe }));
		else {
			if (args.parent !== undefined) objectOf(args.parent);
			const made = createSculptObject({ recipe: refused.recipe, name: args.name }, before, args.placement);
			objectId = made.object.id;
			const next = [...before, { ...updateSceneObject([made.object], objectId, patch)[0], ...madeArgs(args) }];
			owned().write(args.parent === undefined ? next : setSceneObjectParent(next, objectId, args.parent));
		}
		const sculpted = owned().read().find(row => row.id === objectId);
		const parts = expandSculptParts(sculpted.recipe).length;
		const size = `${sculpted.footprint.width} × ${sculpted.footprint.depth} m, ${sculpted.height} m tall`;
		const scale = [sculpted.scaleX, sculpted.scaleY, sculpted.scaleZ];
		const kept = converted ? ` (was a ${converted}; id, place, turn${scale.every(v => v === 1) ? '' : `, scale ${scale.join('×')}`}, parent and path kept)` : '';
		// what the drawn size is against the recipe: scale set to 1 on request, or a re-sculpt's scale that multiplies it
		const fits = `${metres ? ` Scale ${was.join('×')} set to 1: the recipe is in metres.` : !converted && target && scale.some(v => v !== 1) ? ` Scale ${scale.join('×')} kept: drawn at the recipe times it.` : ''}${stood.said}`;
		const left = refused.skipped.length ? ` Left out ${refused.skipped.length} ${args.edits ? 'edits' : 'parts'}: ${refused.skipped.map(item => item.id ?? `#${item.index ?? '?'}`).slice(0, 6).join(', ')}.` : '';
		// A receipt summary holds 240 characters: the head stays short and the box check takes what is left. The scale and
		// stand clauses come whole, before what the head's limit may cut (without them the head reads as before).
		const patched = changedParts && `${changedParts.slice(0, 4).join(', ')}${changedParts.length > 4 ? ` +${changedParts.length - 4}` : ''}`;
		const core = `${args.id === undefined ? 'Sculpted' : converted ? 'Sculpted in place' : patched ? `Patched ${patched} on` : 'Re-sculpted'} ${String(sculpted.name).slice(0, 40)} (${objectId}): ${parts} parts, ${size}.`;
		const head = `${core.slice(0, 200 - fits.length)}${fits}${kept}${left}`.slice(0, 200);
		// The surface check (see-through parts, plates) follows the 240 characters above whole, only where it applies.
		const surface = sculptSurfaceReport(sculpted.recipe);
		return { affectedIds: [objectId, ...changed(before).filter(row => row !== objectId)], summary: `${`${head} ${sculptBuildReport(sculpted.recipe, 239 - head.length)}`.slice(0, 240)}${surface && ` ${surface}`}`,
			...(refused.skipped.length || refused.read ? { warnings: [...leftOutWarnings(refused.skipped), ...readWarnings(refused.read)] } : {}) };
	};
}
