/**
 * Sculpt booleans: the parts a recipe gives an `op` (sculpt-cutters.js) join
 * (union), cut (subtract) or clip (intersect) their parent part's geometry,
 * with a solid kernel (WebAssembly).
 *
 * The boolean happens in the parent's own frame. The tool's geometry is moved
 * by inverse(parent) × tool, both object-frame matrices from expandSculptParts,
 * so the result drops straight back into the parent's mesh, and the mesh keeps
 * its transform, name, shadows and material. Faces from the tool wear the
 * parent's look; a joined part's box widens the standing box (sculpt-recipe.js),
 * a cut only removes or keeps less.
 *
 * A solid kernel answers closed, consistently wound shells. Each geometry is
 * welded by position (the seams three.js leaves along a sphere's or a
 * cylinder's edge are not holes), and its normal, uv and colour ride along as
 * vertex properties. A geometry that is still not closed after the weld
 * cannot be a solid. That boolean, like one that leaves nothing or yields
 * non-finite points, is skipped with a warning: the part is
 * drawn as it was before that step instead of vanishing or breaking the build,
 * and the same recipe always skips the same step.
 *
 * Every kernel object lives in WebAssembly memory the JS garbage collector
 * never frees, so each one is made inside `scoped` and deleted when it returns
 * or throws.
 */
import * as THREE from "three";
import Module from "manifold-3d";

/** The kernel's classes, or `failed` (the reason) when its .wasm could not load: every boolean is then skipped with that reason and
 * the parts are drawn uncut, instead of the whole page failing to start. */
const { Manifold, Mesh, failed } = await Module().then((kernel) => {
	kernel.setup();
	return kernel;
}, (error) => ({ failed: `the solid kernel did not load: ${error?.message ?? error}` }));

const OPERATIONS = { union: "add", subtract: "subtract", intersect: "intersect" };
/** Carried through a boolean when both sides have them at the same item size,
 * so every vertex has the same properties; the rest are dropped. */
const CARRIED = ["position", "normal", "uv", "color"];

/** Runs `fn(keep)`; every kernel object passed through `keep` is deleted when
 * `fn` returns or throws, newest first. */
function scoped(fn) {
	const made = [];
	const keep = (object) => {
		made.push(object);
		return object;
	};
	try {
		return fn(keep);
	} finally {
		for (let i = made.length - 1; i >= 0; i -= 1) made[i].delete();
	}
}

/** A parent with vertex colours (a gradient look) would lose them against a
 * tool without any, so the tool borrows their mean. The parent keeps its
 * colours, and the tool's faces take its average tone. */
function lendColours(geometry, tool) {
	const colour = geometry.getAttribute("color");
	if (!colour || tool.hasAttribute("color")) return;
	const { count, itemSize } = colour;
	const mean = Array.from({ length: itemSize }, (_, k) => {
		let sum = 0;
		for (let i = 0; i < count; i += 1) sum += colour.getComponent(i, k);
		return sum / count;
	});
	const lent = new THREE.BufferAttribute(new colour.array.constructor(tool.getAttribute("position").count * itemSize), itemSize, colour.normalized);
	for (let i = 0; i < lent.count; i += 1) for (let k = 0; k < itemSize; k += 1) lent.setComponent(i, k, mean[k]);
	tool.setAttribute("color", lent);
}

/** The geometry as a kernel mesh: `layout` attributes interleaved per vertex,
 * coincident positions marked to merge. Throws when it is not a closed solid. */
function solid(geometry, layout, keep) {
	const attributes = layout.map((name) => geometry.getAttribute(name));
	const numProp = attributes.reduce((sum, attribute) => sum + attribute.itemSize, 0);
	const count = attributes[0].count;
	const vertProperties = new Float32Array(count * numProp);
	for (let i = 0, at = 0; i < count; i += 1) {
		for (const attribute of attributes) for (let k = 0; k < attribute.itemSize; k += 1) vertProperties[at++] = attribute.getComponent(i, k);
	}
	const { index } = geometry;
	const start = geometry.drawRange.start, end = Math.min(index ? index.count : count, start + geometry.drawRange.count);
	const triVerts = new Uint32Array(Math.floor((end - start) / 3) * 3);
	for (let i = 0; i < triVerts.length; i += 1) triVerts[i] = index ? index.getX(start + i) : start + i;
	if (!vertProperties.every(Number.isFinite)) throw new Error("it has non-finite points");
	const attempt = (arrays) => {
		const mesh = new Mesh({ numProp, ...arrays });
		mesh.merge();
		return keep(new Manifold(mesh));
	};
	try {
		try {
			return attempt({ vertProperties, triVerts });
		} catch (error) {
			const split = error?.code === "NotManifold" && splitAtSeams(vertProperties, numProp, triVerts);
			if (!split) throw error;
			return attempt(split);
		}
	} catch (error) {
		throw new Error(error?.code === "NotManifold" ? "its shape is not closed" : `the kernel refused it: ${error?.message ?? error}`);
	}
}

/**
 * A surface that is closed in space but not in its triangles: a corner lying
 * on another triangle's edge (a T-junction, as a cap triangulated across
 * collinear hole corners leaves). Each open edge with such corners on it is
 * split there, so the faces on both sides share edges. Returns the new
 * { vertProperties, triVerts }, or null when there is nothing to split.
 */
function splitAtSeams(vertProperties, numProp, triVerts) {
	const count = vertProperties.length / numProp, at = (v, k) => vertProperties[v * numProp + k];
	let extent = 0;
	for (let k = 0; k < 3; k += 1) {
		let lo = Infinity, hi = -Infinity;
		for (let v = 0; v < count; v += 1) { lo = Math.min(lo, at(v, k)); hi = Math.max(hi, at(v, k)); }
		extent = Math.max(extent, hi - lo);
	}
	const eps = Math.max(extent, 1e-9) * 1e-6;
	// one id per position
	const ids = new Map(), weld = new Int32Array(count);
	for (let v = 0; v < count; v += 1) {
		const key = `${at(v, 0)},${at(v, 1)},${at(v, 2)}`;
		if (!ids.has(key)) ids.set(key, v);
		weld[v] = ids.get(key);
	}
	const edgeKey = (a, b) => `${weld[a]},${weld[b]}`;
	const halfEdges = new Map();
	for (let i = 0; i < triVerts.length; i += 1) {
		const key = edgeKey(triVerts[i], triVerts[i - (i % 3) + ((i + 1) % 3)]);
		halfEdges.set(key, (halfEdges.get(key) ?? 0) + 1);
	}
	const open = [], corners = new Set();
	for (let i = 0; i < triVerts.length; i += 1) {
		const a = triVerts[i], b = triVerts[i - (i % 3) + ((i + 1) % 3)];
		if ((halfEdges.get(edgeKey(b, a)) ?? 0) === halfEdges.get(edgeKey(a, b))) continue;
		open.push(i);
		corners.add(weld[a]).add(weld[b]);
	}
	if (!open.length) return null;
	// the corners strictly inside each open edge, in order from its start, each a new vertex whose
	// properties run along the edge (so a cap keeps its own normal there)
	const added = [], inside = new Map();
	const vertex = (a, b, t, c) => {
		added.push(Array.from({ length: numProp }, (_, k) => (k < 3 ? at(c, k) : at(a, k) + t * (at(b, k) - at(a, k)))));
		return count + added.length - 1;
	};
	for (const i of open) {
		const a = triVerts[i], b = triVerts[i - (i % 3) + ((i + 1) % 3)];
		const d = [0, 1, 2].map((k) => at(b, k) - at(a, k)), length2 = d[0] ** 2 + d[1] ** 2 + d[2] ** 2;
		if (length2 <= eps * eps) continue;
		const on = [];
		for (const c of corners) {
			if (c === weld[a] || c === weld[b]) continue;
			const w = [0, 1, 2].map((k) => at(c, k) - at(a, k)), t = (w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / length2;
			if (t <= 0 || t >= 1) continue;
			const gap2 = [0, 1, 2].reduce((sum, k) => sum + (w[k] - t * d[k]) ** 2, 0);
			if (gap2 <= eps * eps) on.push([t, c]);
		}
		if (on.length) inside.set(i, on.sort((p, q) => p[0] - q[0]).map(([t, c]) => vertex(a, b, t, c)));
	}
	if (!inside.size) return null;
	// a triangle with one split edge fans from the corner opposite it; with more, from a new centre vertex
	const out = [];
	for (let t = 0; t < triVerts.length; t += 3) {
		const split = [0, 1, 2].filter((k) => inside.has(t + k));
		if (!split.length) {
			out.push(triVerts[t], triVerts[t + 1], triVerts[t + 2]);
			continue;
		}
		const ring = [];
		for (let k = 0; k < 3; k += 1) ring.push(triVerts[t + k], ...(inside.get(t + k) ?? []));
		if (split.length === 1) {
			const from = ring.indexOf(triVerts[t + ((split[0] + 2) % 3)]);
			for (let j = 1; j + 1 < ring.length; j += 1) out.push(ring[from], ring[(from + j) % ring.length], ring[(from + j + 1) % ring.length]);
			continue;
		}
		added.push(Array.from({ length: numProp }, (_, k) => (at(triVerts[t], k) + at(triVerts[t + 1], k) + at(triVerts[t + 2], k)) / 3));
		const centre = count + added.length - 1;
		for (let j = 0; j < ring.length; j += 1) out.push(centre, ring[j], ring[(j + 1) % ring.length]);
	}
	const properties = new Float32Array(vertProperties.length + added.length * numProp);
	properties.set(vertProperties);
	added.forEach((row, j) => properties.set(row, vertProperties.length + j * numProp));
	return { vertProperties: properties, triVerts: new Uint32Array(out) };
}

/** The kernel's answer as an indexed geometry with `layout` attributes. Faces
 * from the back of a source (a subtracted tool's) get their normal turned. */
function drawable(mesh, layout, sizes) {
	const { numProp, vertProperties, triVerts, runIndex, runFlags } = mesh;
	const normalAt = layout.indexOf("normal") < 0 ? -1 : sizes.slice(0, layout.indexOf("normal")).reduce((a, b) => a + b, 0);
	const verts = vertProperties.length / numProp, tris = triVerts.length / 3;
	const flipped = new Uint8Array(tris);
	if (normalAt >= 0 && runFlags) {
		for (let run = 0; run < runFlags.length; run += 1) if (runFlags[run] & 1) flipped.fill(1, runIndex[run] / 3, runIndex[run + 1] / 3);
	}
	// A vertex used by turned and unturned faces is split, so each side keeps its own normal.
	const remap = new Int32Array(2 * verts).fill(-1), rows = new Int32Array(2 * verts), index = new Uint32Array(triVerts.length);
	let used = 0;
	for (let t = 0; t < tris; t += 1) {
		for (let k = 0; k < 3; k += 1) {
			const key = triVerts[3 * t + k] + (flipped[t] ? verts : 0);
			if (remap[key] < 0) {
				remap[key] = used;
				rows[used++] = key;
			}
			index[3 * t + k] = remap[key];
		}
	}
	const geometry = new THREE.BufferGeometry();
	let offset = 0;
	layout.forEach((name, slot) => {
		const size = sizes[slot], array = new Float32Array(used * size);
		for (let row = 0; row < used; row += 1) {
			const key = rows[row], vert = key % verts, turn = key >= verts && offset === normalAt ? -1 : 1;
			for (let k = 0; k < size; k += 1) array[row * size + k] = turn * vertProperties[vert * numProp + offset + k];
		}
		geometry.setAttribute(name, new THREE.BufferAttribute(array, size));
		offset += size;
	});
	geometry.setIndex(new THREE.BufferAttribute(index, 1));
	return geometry;
}

/**
 * `geometry` (built for `part`, in its own frame) joined, cut or clipped by
 * every part with an `op` whose parent is `part`, in recipe order. `parts` is
 * expandSculptParts' list and `build(tool)` makes a tool's geometry. The part
 * stays a solid in the kernel from the first step to the last and comes back
 * as a geometry once; a step that fails is skipped and the next one starts
 * from the solid before it. Whatever the booleans replace is disposed here;
 * the geometry returned belongs to the caller.
 */
export function cutSculptGeometry(geometry, part, parts, build) {
	const steps = parts.filter((step) => step.op && step.parent === part.id);
	if (!steps.length) return geometry;
	const skip = (step, reason) => console.warn(`sculpt: skipped ${step.op} "${step.id}" on "${part.id}" (${reason}); the part is drawn without that ${step.op === "union" ? "join" : "cut"}`);
	if (failed) {
		for (const step of steps) skip(step, failed);
		return geometry;
	}
	const parentInverse = new THREE.Matrix4().fromArray(part.matrix).invert();
	const tools = steps.map((step) => build(step).applyMatrix4(new THREE.Matrix4().fromArray(step.matrix).premultiply(parentInverse)));
	try {
		const drawn = tools.filter((tool) => tool.hasAttribute("position"));
		for (const tool of drawn) lendColours(geometry, tool);
		// the properties every solid of this part has at the same size, so every vertex carries the same ones
		const layout = CARRIED.filter((name) => geometry.getAttribute(name) && drawn.every((tool) => tool.getAttribute(name)?.itemSize === geometry.getAttribute(name).itemSize));
		const sizes = layout.map((name) => geometry.getAttribute(name).itemSize);
		const result = scoped((keep) => {
			let current;
			try {
				current = solid(geometry, layout, keep);
			} catch (error) {
				for (const step of steps) skip(step, error.message);
				return null;
			}
			const applied = [];
			steps.forEach((step, i) => {
				try {
					if (!tools[i].hasAttribute("position")) throw new Error("it has no points");
					const next = keep(current[OPERATIONS[step.op]](solid(tools[i], layout, keep)));
					if (next.status() !== "NoError") throw new Error(`the kernel answered ${next.status()}`);
					if (next.isEmpty()) throw new Error("it leaves nothing");
					current = next;
					applied.push(step);
				} catch (error) {
					skip(step, error.message);
				}
			});
			if (!applied.length) return null;
			const out = drawable(current.getMesh(), layout, sizes);
			if (out.getAttribute("position").array.every(Number.isFinite)) return out;
			out.dispose();
			for (const step of applied) skip(step, "it yields non-finite points");
			return null;
		});
		if (!result) return geometry;
		if (!result.hasAttribute("normal")) result.computeVertexNormals();
		geometry.dispose();
		return result;
	} finally {
		for (const tool of tools) tool.dispose();
	}
}
