// Keep authored keys separate from display names. Older modules have only
// names, so retain their first editor IDs across live edits and saved files.
const keyed = "three-id:";

/** The cozyId an editor ID stands for, or undefined for an object the module does not own. */
export const moduleKey = id => typeof id === "string" && id.startsWith(keyed) ? decodeURIComponent(id.slice(keyed.length)) : undefined;

function shape(root) {
	// A hint for a pure rename in a legacy file. Never use it across scenes
	// or to choose between two similar roots. Ignore animated transforms.
	let hash = 2166136261;
	root.traverse(node => {
		const data = node.geometry;
		const part = [node.type, node.children.length, data?.type, data?.attributes?.position?.count,
			data?.index?.count, data?.parameters?.width, data?.parameters?.height, data?.parameters?.depth,
			data?.parameters?.radius].join("/");
		for (let i = 0; i < part.length; i++) hash = Math.imul(hash ^ part.charCodeAt(i), 16777619);
	});
	return hash >>> 0;
}

function byShape(rows) {
	const first = new Map();
	for (const row of rows) first.set(row.shape, first.has(row.shape) ? null : row);
	return first;
}

/** Roots of one name, as a loop or a clone makes them, are told apart by a number in the order the module made them. */
export function distinctNames(roots) {
	const taken = new Set(roots.map(root => root.name)), names = new Set(), keys = new Set();
	for (const root of roots) {
		const key = root.userData.cozyId;
		if (names.has(root.name)) {
			let n = 2;
			while (taken.has(root.name + " " + n)) n++;
			root.name += " " + n;
			taken.add(root.name);
			if (keys.has(key)) root.userData = { ...root.userData, cozyId: key + "-" + n };
		}
		names.add(root.name);
		if (key != null) keys.add(key);
	}
}

export function rootIdentities(id, nodes, previous) {
	const old = id === previous?.id && Array.isArray(previous.roots)
		? previous.roots.filter(row => typeof row?.id === "string" && row.id.startsWith("three-")) : [];
	const keys = new Map(old.filter(row => row.key).map(row => [row.key, row.id]));
	const unkeyed = old.filter(row => !row.key && !row.id.startsWith(keyed));
	const names = new Map(unkeyed.map(row => [row.name, row.id]));
	const used = new Set(), labels = new Set(), assigned = new Set();
	const roots = nodes.map(root => {
		const { name } = root, key = root.userData.cozyId;
		if (typeof name !== "string") throw new TypeError("Expected a string for the Three.js root name");
		if (labels.has(name)) throw new Error("Duplicate Three.js root name " + name + ". Name each editable root once.");
		labels.add(name);
		if (key != null && (typeof key !== "string" || !key.trim())) throw new TypeError("Expected a non-empty string for cozyId");
		// Adding a key to an existing root must itself preserve earlier edits.
		if (key && assigned.has(key)) throw new Error("Duplicate Three.js root ID " + key);
		if (key) assigned.add(key);
		const id = key == null ? names.get(name) : keys.get(key) ?? names.get(name) ?? keyed + encodeURIComponent(key);
		if (id && used.has(id)) throw new Error("Duplicate Three.js root ID " + (key ?? name));
		if (id) used.add(id);
		return key == null ? { id, name, shape: shape(root) } : { id, name, key };
	});
	const removed = byShape(unkeyed.filter(row => !used.has(row.id)));
	const added = byShape(roots.filter(row => !row.id));
	// Reserve old IDs as well. Reusing the old name of a renamed object must
	// not steal its edits, children or duplicate references.
	const reserved = new Set([...used, ...old.map(row => row.id)]);
	for (const row of roots) {
		if (row.id) continue;
		const previous = removed.get(row.shape);
		if (previous && added.get(row.shape) === row) row.id = previous.id;
		else {
			const base = "three-" + encodeURIComponent(row.name);
			row.id = base;
			for (let i = 2; reserved.has(row.id); i++) row.id = base + ":" + i;
		}
		reserved.add(row.id);
	}
	return { id, roots };
}
