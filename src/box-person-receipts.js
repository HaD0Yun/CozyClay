// Box previs: the measured facts of capsule figures (box-person-path.js) on what the Studio agent reads
// (studio-app-binding.js): an edit's receipt and an entity row. The measurement runs through the Studio page's probe
// (box-person-probe.js), absent elsewhere; then nothing is added.
import { changedFacts } from "./box-person-path.js";
import { isProxyFigure } from "./scenes.js";

/** Every capsule figure's whole path measured against the drawn set of state `s`, as Map(characterId -> facts); null when
 *  there is no probe or no capsule figure to measure. */
export function boxFactsOf(s) {
	const probe = globalThis.__cozyclayBoxPerson;
	if (typeof probe?.boxPersonFacts !== "function" || !s?.characters?.some(isProxyFigure)) return null;
	try { return probe.boxPersonFacts({ characters: s.characters, objects: s.objects, frameCount: s.frameCount }); } catch { return null; }
}

/**
 * The receipt of an edit with, apart from its summary, the facts of each capsule figure it named or whose facts it
 * changed (a seat moved from under one), measured again after it (`after`, a state read). The last facts leave first to
 * keep the receipt valid (`validate` throws INVALID_RECEIPT past its 8 KiB).
 */
export function withBoxFacts(receipt, before, after, validate) {
	if (!before || !receipt?.ok || !receipt.revision || receipt.revision.after === receipt.revision.before) return receipt;
	const now = boxFactsOf(after()), facts = now ? changedFacts({ before, after: now, affectedIds: receipt.affectedIds }) : [];
	for (let kept = Math.min(facts.length, 24); kept > 0; kept--) {
		const left = facts.length - kept;
		try { return validate({ ...receipt, boxFacts: facts.slice(0, kept), ...(left ? { boxFactsLeftOut: left } : {}) }); }
		catch (error) { if (error?.code !== "INVALID_RECEIPT") throw error; }
	}
	return receipt;
}

const measured = new WeakMap();
/** An entity row of state `s` with its capsule figure's facts (up to 12), measured once per state read. */
export function withFactsRow(row, s) {
	if (row?.characterKind !== "proxy" || !s) return row;
	if (!measured.has(s)) measured.set(s, boxFactsOf(s) ?? new Map());
	const facts = measured.get(s).get(row.id);
	return facts ? { ...row, boxFacts: facts.slice(0, 12) } : row;
}
