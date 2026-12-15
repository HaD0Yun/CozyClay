// Saved takes are project data. Opening or saving a scene must not load a compiler.
import { ownSize } from "../../motion3/rigs/posted.js";
import { normalizeTakeEdit } from "../../motion3/take-edit.js";
import { normalizeBaked } from "../../motion3/take-baked.js";

export const TAKE_SCHEMA = "cozyclay.take.v3";
const SPEC_SCHEMA = "cozyclay.motion-spec.v1";
export const plain = value => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const finite3 = value => Array.isArray(value) && value.length === 3 && value.every(Number.isFinite);
/** { scale } of a source whose compiled take was made for another size than its rig's own, else {}. */
export const sizeOf = ({ scale, spec }) => (!spec?.raw && Number.isFinite(scale) && !ownSize(scale) ? { scale } : {});

/** A saved source (with the Studio take id it carried), checked and owned by the caller; null when it is not one. */
export function normalizeTakeSource(value) {
	if (!plain(value) || value.schema !== TAKE_SCHEMA || typeof value.rig !== "string") return null;
	if (!plain(value.spec) || value.spec.schema !== SPEC_SCHEMA || !Number.isFinite(value.spec.frames)) return null;
	if (!plain(value.placement) || !finite3(value.placement.position) || !Number.isFinite(value.placement.yaw)) return null;
	const objects = plain(value.scene?.objects) ? value.scene.objects : {}, others = plain(value.scene?.others) ? { others: value.scene.others } : {};
	// the joints a person anchor named when it was compiled (people.js keptPeople)
	const people = plain(value.scene?.people) && Object.values(value.scene.people).every(p => plain(p) && Array.isArray(p.names) && Array.isArray(p.P) && p.P.length === p.frames * p.names.length * 3) ? { people: value.scene.people } : {};
	return structuredClone({ schema: TAKE_SCHEMA, rig: value.rig, spec: value.spec, ...sizeOf(value),
		placement: { position: value.placement.position, yaw: value.placement.yaw }, scene: { objects, ...others, ...people },
		...(typeof value.takeId === "string" && value.takeId ? { takeId: value.takeId } : {}),
		...(normalizeTakeEdit(value.edit, value.spec.frames) ? { edit: normalizeTakeEdit(value.edit, value.spec.frames) } : {}),
		...(normalizeBaked(value.baked) ? { baked: normalizeBaked(value.baked) } : {}) }); // hand fixes merged into the take (take-baked.js)
}

/** What a scene saves for a motion layer's take descriptor: its source, take id and timing edit (take-edit.js), or null. */
export const savedTakeSource = descriptor => descriptor?.source ? { ...descriptor.source, takeId: descriptor.studioTakeId, ...(descriptor.edit ? { edit: descriptor.edit } : {}), ...(descriptor.baked ? { baked: descriptor.baked } : {}) } : null;
