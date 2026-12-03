// The bounds port measured once per body and frame while one check runs without a pause (studio-app-binding.js
// verify_result): framing, sight lines, placement and the picture each ask for the same body at the same frame, and a
// character's is a posed copy of its rig each time. A check reads the scene and changes nothing, so within one
// synchronous run nothing it measures can move; the first pause (a microtask) ends the memory and every later call
// measures again. Each caller gets its own copy, as each measurement was its own object. A failed measurement, or one
// that is not plain data, is not kept.
//   boundsOnce(bounds) -> bounds({ entity, frame, state }), the same answers
// only plain data (objects, arrays, numbers, strings) is kept: a copy of anything else would lose its class
const plain = value => value === null || typeof value !== "object" ? typeof value !== "function"
	: (Array.isArray(value) ? value.every(plain) : Object.getPrototypeOf(value) === Object.prototype && Object.values(value).every(plain));
export function boundsOnce(bounds) {
	let kept = null;
	return request => {
		const { entity, frame, state } = request ?? {};
		if (!entity || typeof entity !== "object") return bounds(request);
		if (!kept) { kept = new WeakMap(); queueMicrotask(() => { kept = null; }); }
		const byEntity = kept.get(entity) ?? new Map(), key = `${frame}`, seen = byEntity.get(key);
		if (seen && seen.state === state) return structuredClone(seen.value);
		const value = bounds(request);
		if (plain(value)) { byEntity.set(key, { state, value: structuredClone(value) }); kept.set(entity, byEntity); }
		return value;
	};
}
