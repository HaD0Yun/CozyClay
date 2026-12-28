import { useMemo } from "react";
import { EFFECT_KIND } from "./effects/effect-record.js";
import { isEffectivelyHidden } from "./object-hidden.js";

/** Which records stand hidden (their own flag, a parent's or their carrier's), and the records whose effects still play. */
export function useHiddenObjects(objects, cast) {
	return useMemo(() => {
		const hiddenIds = new Set(objects.filter((object) => isEffectivelyHidden(object, objects, cast ?? [])).map((object) => object.id));
		return { hiddenIds, effectObjects: objects.filter((object) => object.renderer !== EFFECT_KIND || !hiddenIds.has(object.id)) };
	}, [objects, cast]);
}
