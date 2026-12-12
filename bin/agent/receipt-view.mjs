// What a receipt says to the model that sent the edit: what landed otherwise than asked, not what it already wrote.
// The receipt itself (the panel, the journal, the CLI, MCP and `cclay live`) stays whole; only the model's text changes:
// - a landed field equal to what this call sent for that target under the same key (a name, a world position, a
//   rotation, a scale, a colour, hidden, a parent id, a patched path's value; numbers within 1e-6) leaves delta and is
//   counted in `asAsked`; a field the engine moved, clamped, renamed or added (a box, children, a default) stays;
//   (only where leaving them out is shorter than the line that says so);
// - bookkeeping no tool takes leaves: commandId, host (the context names it; it stays on a receipt that opens another
//   scene), the undo entry's history id and count (undo_edit takes the receiptId), the coverage tag.
const isRecord = value => value !== null && typeof value === "object" && !Array.isArray(value);
const near = (a, b) => typeof a === "number" && typeof b === "number" && Math.abs(a - b) <= 1e-6;
function same(a, b) {
	if (typeof a === "number" || typeof b === "number") return near(a, b);
	if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((value, i) => same(value, b[i]));
	if (isRecord(a) && isRecord(b)) { const keys = Object.keys(a); return keys.length === Object.keys(b).length && keys.every(key => same(a[key], b[key])); }
	return a === b;
}

/** What one op asked of its target, as the readback names it: { key: value }, and { "kind.path": value } for a patch and
 * for an arrange op, whose readback lists the landed values as patched paths of its target's kind. */
function askedOf(op) {
	if (isRecord(op?.set) && isRecord(op.target)) return Object.fromEntries(Object.entries(op.set).map(([key, value]) => [`${op.target.kind}.${key}`, value]));
	const local = op?.space === "parent", asked = {};
	const put = (key, path, value) => { asked[key] = value; for (const kind of ["object", "character"]) asked[`${kind}.${path}`] = value; };
	if (typeof op?.name === "string") put("name", "name", op.name);
	if (!local && isRecord(op?.position?.world)) put("position", "position", op.position.world);
	if (!local && isRecord(op?.rotationDeg)) put("rotationDeg", "rotation", op.rotationDeg);
	if (!local && typeof op?.facing?.yawDeg === "number") asked.yawDeg = op.facing.yawDeg;
	for (const key of ["scale", "color", "hidden"]) if (op?.[key] !== undefined) put(key, key, op[key]);
	if (typeof op?.parent === "string") put("parentId", "parent", op.parent);
	return asked;
}
const targetOf = op => op?.id ?? op?.characterId ?? op?.target?.id ?? null;
const opsOf = args => (Array.isArray(args?.ops) ? args.ops : Array.isArray(args?.args?.ops) ? args.args.ops : []);
const nameOf = after => after?.name ?? after?.patched?.find(row => /\.name$/.test(row.path))?.text;
const patchedValue = row => row.number ?? row.flag ?? row.vec ?? row.text;
const sameAsked = (asked, landed) => same(asked, landed) || (typeof landed === "string" && isRecord(asked) && landed === JSON.stringify(asked));

/** One delta row without what the op asked and got; `count` adds the fields left out. */
function lean(row, asked, count) {
	if (!asked || !isRecord(row?.after)) return row;
	const after = {};
	for (const [key, value] of Object.entries(row.after)) {
		if (key === "patched" && Array.isArray(value)) {
			const kept = value.filter(entry => !(Object.hasOwn(asked, entry.path) && sameAsked(asked[entry.path], patchedValue(entry))));
			count(value.length - kept.length);
			if (kept.length) after.patched = kept;
		} else if (Object.hasOwn(asked, key) && same(asked[key], value)) count(1);
		else after[key] = value;
	}
	return { ...row, after };
}

// A direct frame_shot attaches a contact sheet for a single cut. Present
// the measurements as columns once, without altering the receipt used by
// review, history, scripts or the editor. Leave mixed cuts and new fields alone.
const sampleKeys = new Set(["frame", "shot", "screenFraction", "clipped", "behindCamera", "occluded"]);
function shotLook(look) {
	const framing = look?.checks?.framing, rows = framing?.sampledChecks;
	if (look?.status !== "attached" || !Array.isArray(rows) || rows.length < 2) return look;
	const shot = rows[0]?.shot;
	if (!shot || !rows.every((row, i) => row?.shot === shot && Object.keys(row).every(k => sampleKeys.has(k))
		&& Number.isSafeInteger(row.frame) && (i === 0 || row.frame > rows[i - 1].frame) && Number.isFinite(row.screenFraction)
		&& [row.clipped, row.behindCamera, row.occluded].every(flag => typeof flag === "boolean"))) return look;
	const screenFractionByFrame = Object.fromEntries(rows.map(r => [r.frame, r.screenFraction]));
	const frames = key => rows.filter(row => row[key]).map(row => row.frame);
	const sampledChecks = { shot, screenFractionByFrame, clippedFrames: frames("clipped"), behindCameraFrames: frames("behindCamera"), occludedFrames: frames("occluded") };
	if (JSON.stringify(sampledChecks).length >= JSON.stringify(rows).length) return look;
	return { ...look, checks: { ...look.checks, framing: { ...framing, sampledChecks } } };
}

/** The model's view of one receipt (anything else passes as it is). args: what the call sent. */
function oneReceipt(receipt, args) {
	if (!isRecord(receipt) || receipt.ok !== true || typeof receipt.receiptId !== "string" || !Array.isArray(receipt.delta)) return receipt;
	const ops = opsOf(args), byId = new Map(), byName = new Map();
	for (const op of ops) { const asked = askedOf(op), id = targetOf(op); if (id) byId.set(id, { ...byId.get(id), ...asked }); else if (op?.op === "create" && typeof op.name === "string") byName.set(op.name, asked); }
	let asAsked = 0;
	const count = n => { asAsked += n; };
	const delta = receipt.delta.map(row => lean(row, byId.get(row.id) ?? byName.get(nameOf(row.after)), count)).filter(row => !isRecord(row.after) || Object.keys(row.after).length);
	const { commandId: _c, host, undo, checks, ...rest } = receipt;
	const { coverage: _coverage, ...measured } = isRecord(checks) ? checks : {};
	// the host stays where the receipt opens another scene (run_action's description: "its host names that scene")
	if (rest.look) rest.look = shotLook(rest.look);
	const kept = { ...rest, ...(receipt.nextHost ? { host } : {}), ...(undo ? { undo: { canUndoDirect: undo.canUndoDirect } } : { undo }), ...(Object.keys(measured).length ? { checks: measured } : {}) };
	const told = { ...kept, delta, asAsked: `${asAsked} landed fields equal to what this call sent are left out of delta` };
	// the fields leave only where that is shorter than saying so
	return asAsked && JSON.stringify(told).length < JSON.stringify(kept).length ? told : kept;
}

/** A tool's result as its model reads it: each receipt in it lean (a patch split by domain: each command's own ops). */
export function receiptForModel(result, args) {
	if (isRecord(result) && Array.isArray(result.commands) && result.splitByDomain) {
		return { ...result, commands: result.commands.map(command => (command?.receipt ? { ...command, receipt: oneReceipt(command.receipt, { ops: (command.opIndices ?? []).map(i => opsOf(args)[i]) }) } : command)) };
	}
	return oneReceipt(result, args);
}
