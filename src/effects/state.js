import { isEffectivelyHidden } from "../object-hidden.js";
import { EFFECT_KIND } from "./effect-record.js";

/** The simulation scene for a list of AUTHORED records: effect records, lookup and the authored-hidden set. */
export function effectSceneOf(objects) {
	const records = objects.filter((object) => object?.renderer === EFFECT_KIND);
	return { records, lookup: new Map(objects.map((object) => [object.id, object])),
		hidden: new Set(records.filter((record) => isEffectivelyHidden(record, objects, [])).map((record) => record.id)) };
}
