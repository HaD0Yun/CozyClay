// A source can supply translated defaults. Ordinary strings (including user
// content) are opaque. Only the original scene and its own bindings qualify.
export function sourceLabels(locale) {
	const variants = new Map();
	function label(en, ko, zh) {
		const name = { en, ko, zh }[locale] ?? en;
		variants.set(name, new Set([en, ko, zh].filter(Boolean)));
		return name;
	}

	function restore(document, session, { sceneId, title, instances, cuts }) {
		if (!variants.size) return;
		const scene = document.scenes.find(entry => entry.id === sceneId);
		if (!scene) return;
		const matches = (value, expected) => variants.get(expected)?.has(value);
		if (matches(session?.name, title)) session.name = title;
		if (matches(scene.name, title)) scene.name = title;
		for (const object of scene.objects) {
			const expected = instances.bindingFor(object)?.record?.name;
			if (!expected) continue;
			const suffix = object.sourceRoot ? object.name.match(/(?: \d+)+$/)?.[0] ?? "" : "";
			const base = object.name.slice(0, object.name.length - suffix.length);
			if (matches(base, expected)) object.name = expected + suffix;
		}
		for (const shot of scene.shotDocument?.shots ?? []) {
			const expected = cuts.get(shot.startFrame);
			if (matches(shot.name, expected)) shot.name = expected;
		}
	}
	return { label, restore };
}
