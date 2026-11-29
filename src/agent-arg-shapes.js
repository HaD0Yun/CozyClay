// The other spellings of arrange and frame arguments agents and MCP clients send, rewritten into the declared
// input before validation (registry normalizeArgs, studio-actions.js). Each one has one meaning, so it is taken
// rather than refused (#1426, studio:refused origin agent: characters.arrange / objects.arrange $.args.ops[]
// unknown_field, shot.frame $.args.subjectIds[] type):
//   - a character op's target as `id` (the object ops' name for it) is its `characterId`;
//   - a bare floor point position { x, z } (or { x, y, z }) is position { world: { x, y, z } }, y 0 when left out;
//   - frame_shot subjectIds as one id, or as rows { id } (what inspect_studio answers), is the list of their ids.
// Anything else passes through untouched for the schema to refuse with its own words.
const isRecord = value => value !== null && typeof value === "object" && !Array.isArray(value);
const PLACEMENTS = ["world", "relativeTo", "between", "onObject"];

function worldPosition(position) {
	if (!isRecord(position) || PLACEMENTS.some(key => Object.hasOwn(position, key))) return position;
	const keys = Object.keys(position);
	if (!Number.isFinite(position.x) || !Number.isFinite(position.z) || keys.some(key => !["x", "y", "z"].includes(key))) return position;
	if (position.y !== undefined && !Number.isFinite(position.y)) return position;
	return { world: { x: position.x, y: position.y ?? 0, z: position.z } };
}

function arrangeOps(args, character) {
	if (!isRecord(args) || !Array.isArray(args.ops)) return args;
	const ops = args.ops.map(op => {
		if (!isRecord(op)) return op;
		let next = op;
		if (character && ["update", "remove"].includes(op.op) && op.characterId === undefined && typeof op.id === "string") {
			const { id, ...rest } = op;
			next = { ...rest, characterId: id };
		}
		if (Object.hasOwn(next, "position")) {
			const position = worldPosition(next.position);
			if (position !== next.position) next = { ...next, position };
		}
		return next;
	});
	return ops.every((op, i) => op === args.ops[i]) ? args : { ...args, ops };
}

/** characters.arrange / arrange_characters arguments in their declared shape. */
export const normalizeCharacterOps = args => arrangeOps(args, true);
/** objects.arrange / arrange_objects arguments in their declared shape. */
export const normalizeObjectOps = args => arrangeOps(args, false);

/** shot.frame / frame_shot subjectIds as a list of id strings; the rest of `args` as sent. */
export function normalizeFrameSubjects(args) {
	if (!isRecord(args) || args.subjectIds === undefined) return args;
	const given = args.subjectIds;
	if (typeof given === "string" && given.trim()) return { ...args, subjectIds: [given] };
	if (!Array.isArray(given) || !given.some(isRecord)) return args;
	const subjectIds = given.map(item => (isRecord(item) && typeof item.id === "string" ? item.id : item));
	return { ...args, subjectIds };
}
