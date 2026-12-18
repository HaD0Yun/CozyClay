// What a scene object remembers about itself, written by the engine at the write that makes it, and the
// rule that keeps an id to one object while the Studio runs.
//
// made: { by, turn?, motion?, prop?, card? } on an object record. by: who asked for the write that made it (the bus
// origin: "user" for the editor's own hand, "agent", "mcp", ...); turn: the agent turn of the scene it was made
// in (1, 2, ... in the order the scene's objects saw them); motion and prop: a motion's stand-in, the run that made
// it and the motion writer's prop it stands for (install.js addStandIn); card: the made card this record is a placed
// copy of (studio-made-assets.js). note: what the maker said it is for, when it said so (an optional field of
// object.add and object.sculpt; up to NOTE_MAX characters).
//
// Ids: a fresh object takes `kind`, `kind-2`, ... skipping every id an objects document of this Studio has held
// since the page was opened, not only the ids it holds now, so a removed object's id does not come back on another
// object (also after another scene was open in between); undo and redo put records back with their own ids. A loaded
// scene's ids are held from its load: what it lost before it was saved is not known after the page is opened again.
//
// The command that runs now is set by studio-actions.js (actingAs) around a command's synchronous part; a write
// the objects domain publishes then is stamped (stampWrite). A write with no command around it is not stamped.

const NOTE_MAX = 120;
const TEXT_MAX = 80;
// one state for every copy of this module a process loads (a test server may load a second one beside the app's)
// working: { by, turnId } of the caller other than the user whose commands ran last, until its agent turn closes
const S = (globalThis[Symbol.for("cozyclay.object-made")] ??= { acting: null, ledger: null, working: null });
const byOf = origin => (origin === "ui" ? "user" : String(origin ?? "unknown"));

/** Runs fn as the command `actor` ({ origin, turnId }) asked for; restores the one before it. */
export function actingAs(actor, fn) {
	const was = S.acting;
	S.acting = actor;
	if (actor?.origin && actor.origin !== "ui") S.working = { by: byOf(actor.origin), turnId: actor.turnId ?? null };
	try { return fn(); } finally { S.acting = was; }
}
/** True while the command that runs is the user's own hand in the editor. */
export const userActs = () => S.acting?.origin === "ui";
/** The agent turn `turnId` closed (the bus says so, command-bus.js): what it made is told as any other turn's. */
export function turnClosed(turnId) { if (S.working?.turnId === turnId) S.working = null; }
/** The number made.turn holds for agent turn `turnId` in the mounted objects document, or null when it made nothing there. */
export const turnNumber = turnId => S.ledger?.turns.get(turnId) ?? null;
// App hands every bus event to the window (as agent-progress.js reads them)
if (typeof window !== "undefined" && window.addEventListener) window.addEventListener("cozyclay:command", event => { if (event?.detail?.type === "agent.turn.closed") turnClosed(event.detail.turnId); });

/** A ledger of the ids an objects document has held: { held: Set, turns: Map(turnId -> n) }. */
export function createIdLedger(objects = [], before = null) {
	return { held: new Set([...(before?.held ?? []), ...objects.map(row => row?.id).filter(Boolean)]), turns: new Map() };
}
/** The ledger fresh ids are checked against (the mounted objects document's); release(it) when that one goes. */
export function holdIdLedger(next) { S.ledger = next; }
export function releaseIdLedger(gone) { if (S.ledger === gone) S.ledger = null; }
/** True when the scene's objects document has held `id` (an object now gone keeps its id). */
export const idHeld = id => Boolean(S.ledger?.held.has(id));
/** Every id the mounted objects document has held (the kernel's fresh ids skip them, src/kernel/doc-store.js). */
export const heldIds = () => (S.ledger ? [...S.ledger.held] : []);

/** `base`, `base-2`, ... the first one no row of `existing` has and the document never held. */
export function freshObjectId(base, existing = []) {
	const ids = new Set(existing.map(row => row?.id));
	let id = base;
	for (let n = 2; ids.has(id) || idHeld(id); n += 1) id = `${base}-${n}`;
	return id;
}

const text = (value, max) => (typeof value === "string" && value.trim() ? value.trim().slice(0, max) : undefined);

/** The made and note fields of a stored record, repaired (normalizeSceneObject): absent when it has none. */
export function madeFields(record) {
	const made = record?.made, out = {};
	if (made && typeof made === "object" && !Array.isArray(made)) {
		const fields = { by: text(made.by, 16), turn: Number.isSafeInteger(made.turn) && made.turn > 0 ? made.turn : undefined, motion: text(made.motion, TEXT_MAX), prop: text(made.prop, TEXT_MAX), card: text(made.card, TEXT_MAX) };
		const kept = Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined));
		if (Object.keys(kept).length) out.made = kept;
	}
	const note = text(record?.note, NOTE_MAX);
	if (note) out.note = note;
	return out;
}

// What the caller that works on the scene now made itself (in this turn, when it works in turns) is not told back
// to it: its own calls answered with those ids. Every other object's making is told.
const ownNow = made => Boolean(S.working) && made.by === S.working.by && (made.turn ?? null) === (S.working.turnId ? S.ledger?.turns.get(S.working.turnId) ?? null : null);
/** made as one short line for a row a caller reads: "agent t3", "user", "agent t2 stand-in bench of <run>"; null
 *  without one, and for what the caller working now made itself. */
export function madeText(made) {
	if (!made || typeof made !== "object" || ownNow(made)) return null;
	return [made.by ?? "unknown", made.turn ? `t${made.turn}` : "", made.motion ? `stand-in ${made.prop ?? "?"} of ${made.motion}` : ""].filter(Boolean).join(" ").slice(0, TEXT_MAX * 2);
}
/** The records as a document read answers them: made left out where madeText says nothing. */
export const madeRead = rows => (rows.some(row => row?.made && ownNow(row.made)) ? rows.map(row => { if (!row?.made || !ownNow(row.made)) return row; const { made: _made, ...rest } = row; return rest; }) : rows);

/** The made a create call asks for (object.add / object.sculpt `made`: a motion's stand-in), as record fields. */
export function madeArgs(args) {
	const motion = text(args?.made?.motion, TEXT_MAX), prop = text(args?.made?.prop, TEXT_MAX), note = text(args?.note, NOTE_MAX);
	return { ...(motion || prop ? { made: { ...(motion ? { motion } : {}), ...(prop ? { prop } : {}) } } : {}), ...(note ? { note } : {}) };
}

function turnOf(turnId, rows) {
	if (!turnId || !S.ledger) return undefined;
	if (!S.ledger.turns.has(turnId)) S.ledger.turns.set(turnId, 1 + Math.max(0, ...S.ledger.turns.values(), ...rows.map(row => row.made?.turn ?? 0)));
	return S.ledger.turns.get(turnId);
}

// A name is a handle as well as a label: tools take a part by its name, and the motion writer's id of an object is
// its name with every run of other characters than letters, digits and _ made one _ (src/lowvis/studio/scene.js).
// Two names are one handle when they differ in nothing but such runs ("Table 1", "Table_1"), in any script.
const handleOf = name => String(name ?? "").normalize("NFC").trim().replace(/[^\p{L}\p{N}_]+/gu, "_").replace(/^_+|_+$/g, "");
/** The row other than `selfId` whose name `name` would be taken for (the same name, or the same handle), or null. */
export function nameHolder(rows, name, selfId = null) {
	const exact = String(name ?? "").normalize("NFC").trim(), handle = handleOf(name);
	return rows.find(row => row.id !== selfId && (String(row.name ?? "").normalize("NFC").trim() === exact || (handle && handleOf(row.name) === handle))) ?? null;
}
/** The refusal text of a name `holder` has: what exists, so the caller can pick another. */
export const nameTakenText = (name, holder) => `The name "${String(name).slice(0, 60)}" is taken: ${holder.id} is named "${String(holder.name).slice(0, 60)}"${String(holder.name).normalize("NFC").trim() === String(name).normalize("NFC").trim() ? "" : " (the same but for spaces and marks)"}; give another name or rename that one.`;

/** A copy of a record (a duplicate) as a new object: what the original remembers about itself is not the copy's. */
export function withoutMade(row) {
	if (!row || (row.made === undefined && row.note === undefined)) return row;
	const { made: _made, note: _note, ...rest } = row;
	return rest;
}

/**
 * The rows a write publishes, each new one (an id `before` lacks) that does not say who made it stamped with who
 * did and in which turn, when a command runs (a record that arrives whole, from a load or another tab, keeps its
 * own). Every id of the result joins the ledger. Rows that are not new are returned as they are.
 */
export function stampWrite(before, next) {
	const had = new Set(before.map(row => row.id));
	let out = next;
	if (S.acting && next.some(row => !had.has(row.id) && !row.made?.by)) {
		const by = byOf(S.acting.origin), turn = turnOf(S.acting.turnId, before);
		// key order as normalizeSceneObject writes it (made, then note), so a stored record reads back byte for byte
		out = next.map(row => {
			if (had.has(row.id) || row.made?.by) return row;
			const { made, note, ...rest } = row;
			return { ...rest, made: { by, ...(turn ? { turn } : {}), ...made }, ...(note === undefined ? {} : { note }) };
		});
	}
	if (S.ledger) for (const row of out) S.ledger.held.add(row.id);
	return out;
}
