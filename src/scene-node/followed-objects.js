import { useMemo } from "react";

/** The records with their middle at every frame, for those a camera follows. The scene's code may draw them away from their record. */
export function withMiddles(objects, ids, source) {
	if (!source || !objects.some(object => ids.has(object.id))) return objects;
	return objects.map(object => {
		const root = ids.has(object.id) && source.instances.bindingFor(object);
		const middleAt = root && source.middleOf(root.record.id, object.path);
		return middleAt ? { ...object, middleAt } : object;
	});
}

export function useFollowedObjects(objects, shots, source) {
	const key = [...new Set(shots.flatMap(shot => [...shot.subjectIds ?? [], ...shot.camera?.aim?.ids ?? []]))].sort().join("\n");
	return useMemo(() => withMiddles(objects, new Set(key.split("\n")), source), [objects, key, source]);
}
