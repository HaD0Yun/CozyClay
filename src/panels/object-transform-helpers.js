import { useEffect, useRef, useState } from "react";
import { CUTOUT_KIND, EMPTY_KIND, MESH_KIND, SCULPT_KIND } from "../scene-objects.js";
import { LIGHT_KIND } from "../object-look.js";
import { EFFECT_KIND } from "../effects/effect-record.js";
import { isImeComposing } from "../ime.js";

export function hasObjectColorSwatch(object) {
	if (!object) return false;
	const { renderer } = object;
	if (renderer === CUTOUT_KIND || renderer === EMPTY_KIND || renderer === SCULPT_KIND || renderer === LIGHT_KIND || renderer === EFFECT_KIND) return false;
	return renderer !== MESH_KIND || Boolean(object.clay);
}

export function commitObjectName(draft, currentName) {
	if (typeof draft !== "string") return null;
	const trimmed = draft.trim();
	if (!trimmed || trimmed === currentName) return null;
	return trimmed;
}

export function useObjectNameField(selectedSceneObject, onCommit) {
	const [draft, setDraft] = useState(null);
	const draftRef = useRef(null);
	const setName = (value) => {
		draftRef.current = value;
		setDraft(value);
	};
	useEffect(() => () => setName(null), [selectedSceneObject?.id]);
	const commit = () => {
		const next = commitObjectName(draftRef.current, selectedSceneObject?.name);
		setName(null);
		if (next) onCommit(next);
	};
	return {
		value: draft ?? selectedSceneObject?.name ?? "",
		onChange: (event) => setName(event.target.value),
		onBlur: commit,
		onKeyDown: (event) => {
			if (event.key === "Enter" && !isImeComposing(event)) {
				event.preventDefault();
				event.stopPropagation();
				commit();
			} else if (event.key === "Escape") {
				event.stopPropagation();
				setName(null);
				event.currentTarget.blur();
			}
		},
	};
}
