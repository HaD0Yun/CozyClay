import { BufferAttribute, BufferGeometry, Matrix4, Skeleton, SkinnedMesh, Vector3 } from "three";

// skin(root, { joint: radius, ... }, material): one smooth surface over any tree of joints, as a body grows from balls on
// a skeleton. It bends with them. A joint is joined to the one that holds it, and the joints that hang on
// one also among each other the shortest way: shoulders run to the root of the neck as well as down to the chest.
const CELLS = 300000, drawn = new Map();

/**
 * The surface of a round cone from a to b, as a distance. It answers how thick the cone is beside the point, and leaves
 * the distance in `away`: this runs for millions of points, so it makes no object. Farther than `far` it says only "far".
 */
let away = 0;
function cone({ a, b, ra, rb }, x, y, z, far = Infinity) {
	const ux = b.x - a.x, uy = b.y - a.y, uz = b.z - a.z, px = x - a.x, py = y - a.y, pz = z - a.z, along = ux * ux + uy * uy + uz * uz;
	const t = along ? Math.min(1, Math.max(0, (px * ux + py * uy + pz * uz) / along)) : 0, at = ra + (rb - ra) * t;
	const dx = px - ux * t, dy = py - uy * t, dz = pz - uz * t, reach = far + at;
	away = reach > 0 && dx * dx + dy * dy + dz * dz > reach * reach * 1.000001 ? Infinity : Math.hypot(dx, dy, dz) - at;
	return at;
}

function limbs(root, radii) {
	const names = Object.keys(radii), joints = names.map(name => root[name]?.isObject3D ? root[name] : root.name === name ? root : root.getObjectByName(name));
	const missing = names.filter((_, i) => !joints[i]);
	if (missing.length) throw new Error("skin found no joint " + missing.join(", ") + " under " + (root.name || "the root"));
	root.updateWorldMatrix(true, true);
	const toRoot = root.matrixWorld.clone().invert(), place = joint => joint.getWorldPosition(new Vector3()).applyMatrix4(toRoot);
	const parts = [], held = joints.map(() => []), places = joints.map(place), size = i => {
		const value = [radii[names[i]]].flat();
		if (![1, 4, 5].includes(value.length) || !value.every(Number.isFinite) || !(value[0] > 0)) throw new TypeError("skin wants name:radius, or name:[radius,x,y,z,endRadius] for a part that ends at x,y,z from its joint");
		return value;
	};
	const sizes = joints.map((_, i) => size(i));
	joints.forEach((joint, i) => {
		const [r, x, y, z, end = r] = sizes[i];
		if (x !== undefined) parts.push({ a: places[i], b: joint.localToWorld(new Vector3(x, y, z)).applyMatrix4(toRoot), ra: r, rb: end, joint: i });
		let up = joint === root ? null : joint.parent;
		while (up && !joints.includes(up)) up = up === root ? null : up.parent;
		if (up) held[joints.indexOf(up)].push(i);
		else if (x === undefined) parts.push({ a: places[i], b: places[i], ra: r, rb: r, joint: i });
	});
	const join = (from, to, holder) => parts.push({ a: places[from], b: places[to], ra: sizes[from][0], rb: sizes[to][0], joint: holder });
	held.forEach((waiting, holder) => {
		for (const to of waiting) join(holder, to, holder);
		for (const reached = [holder]; waiting.length;) {
			let best = null;
			for (const from of reached) for (const to of waiting) {
				const far = places[from].distanceTo(places[to]);
				if (!best || far < best.far) best = { far, from, to };
			}
			if (best.from !== holder) join(best.from, best.to, holder);
			waiting.splice(waiting.indexOf(best.to), 1);
			reached.push(best.to);
		}
	});
	return { joints, parts };
}

/** Parts that meet at a joint. An arm hanging beside the waist is near it and still no part of it. */
const meet = (p, q) => [p.a, p.b].some(end => end.distanceToSquared(q.a) < 1e-12 || end.distanceToSquared(q.b) < 1e-12);

/** The surface where the blended distance is zero, one vertex in every cell it passes (naive surface nets). */
function grow(parts) {
	const low = new Vector3(Infinity, Infinity, Infinity), high = low.clone().negate(), thin = Math.min(...parts.flatMap(part => [part.ra, part.rb]));
	for (const { a, b, ra, rb } of parts) for (const [p, r] of [[a, ra], [b, rb]]) { low.min(p.clone().subScalar(r)); high.max(p.clone().addScalar(r)); }
	const span = high.clone().sub(low), cell = Math.max(thin / 2.5, Math.cbrt(span.x * span.y * span.z / CELLS));
	// Room for what the blending adds outside the parts themselves.
	const room = 2 * cell + 0.5 * Math.max(...parts.flatMap(part => [part.ra, part.rb]));
	low.subScalar(room);
	const [nx, ny, nz] = ["x", "y", "z"].map(axis => Math.ceil((span[axis] + 2 * room) / cell) + 1), field = new Float32Array(nx * ny * nz).fill(1e3), thick = new Float32Array(field.length), owner = new Int16Array(field.length).fill(-1);
	const thickest = Math.max(...parts.flatMap(part => [part.ra, part.rb]));
	const joined = parts.map(part => parts.map(other => meet(part, other)));
	parts.forEach((part, own) => {
		const margin = 1.5 * Math.max(part.ra, part.rb) + 2 * cell, from = {}, to = {};
		[["x", nx], ["y", ny], ["z", nz]].forEach(([axis, n]) => {
			from[axis] = Math.max(0, Math.floor((Math.min(part.a[axis], part.b[axis]) - margin - low[axis]) / cell));
			to[axis] = Math.min(n - 1, Math.ceil((Math.max(part.a[axis], part.b[axis]) + margin - low[axis]) / cell));
		});
		for (let k = from.z; k <= to.z; k++) for (let j = from.y; j <= to.y; j++) for (let i = from.x, at = (k * ny + j) * nx + from.x; i <= to.x; i++, at++) {
			// Beyond what the blending reaches, the point keeps what it has.
			const before = field[at], r = cone(part, low.x + i * cell, low.y + j * cell, low.z + k * cell, before + thickest), d = away;
			if (d === Infinity) continue;
			// Two parts run into each other over about half of the thinner one.
			const reach = 0.5 * Math.min(r, thick[at] || r), mix = owner[at] < 0 || !joined[own][owner[at]] ? 0 : Math.max(0, reach - Math.abs(d - before)) / reach;
			if (d < before) { thick[at] = r; owner[at] = own; }
			field[at] = Math.min(d, before) - mix * mix * reach / 4;
		}
	});
	const vertex = new Int32Array(field.length).fill(-1), points = [], faces = [], step = [1, nx, nx * ny];
	const corners = [...Array(8).keys()].map(c => (c & 1) * step[0] + (c >> 1 & 1) * step[1] + (c >> 2 & 1) * step[2]);
	for (let k = 0; k < nz - 1; k++) for (let j = 0; j < ny - 1; j++) for (let i = 0, at = (k * ny + j) * nx; i < nx - 1; i++, at++) {
		// Most cells lie wholly outside or wholly inside.
		let within = 0;
		for (let c = 0; c < 8; c++) if (field[at + corners[c]] < 0) within++;
		if (within === 0 || within === 8) continue;
		let x = 0, y = 0, z = 0, count = 0;
		for (let c = 0; c < 8; c++) for (const bit of [1, 2, 4]) {
			if (c & bit) continue;
			const f = field[at + corners[c]], g = field[at + corners[c | bit]];
			if (f < 0 === g < 0) continue;
			const t = f / (f - g);
			x += (c & 1) + (bit === 1 ? t : 0); y += (c >> 1 & 1) + (bit === 2 ? t : 0); z += (c >> 2 & 1) + (bit === 4 ? t : 0); count++;
		}
		if (!count) continue;
		vertex[at] = points.length / 3;
		points.push(low.x + (i + x / count) * cell, low.y + (j + y / count) * cell, low.z + (k + z / count) * cell);
	}
	for (let k = 1; k < nz - 1; k++) for (let j = 1; j < ny - 1; j++) for (let i = 1, at = (k * ny + j) * nx + 1; i < nx - 1; i++, at++) for (let axis = 0; axis < 3; axis++) {
		const inside = field[at] < 0;
		if (inside === field[at + step[axis]] < 0) continue;
		const u = step[(axis + 1) % 3], v = step[(axis + 2) % 3], [a, b, c, d] = [at - u - v, at - v, at, at - u].map(cellAt => vertex[cellAt]);
		faces.push(...inside ? [a, b, c, a, c, d] : [a, c, b, a, d, c]);
	}
	return { points: new Float32Array(points), faces: new Uint32Array(faces) };
}

/** Each vertex goes with the parts it lies on, and gives way to the next over the thickness of the limb there. */
function hold({ points }, parts) {
	const count = points.length / 3, index = new Uint16Array(count * 4), weight = new Float32Array(count * 4);
	const joined = parts.map(part => parts.map(other => meet(part, other))), far = new Float64Array(parts.length);
	for (let i = 0; i < count; i++) {
		const by = new Map();
		let nearest = 0, limb = 0;
		for (let p = 0; p < parts.length; p++) {
			const at = cone(parts[p], points[i * 3], points[i * 3 + 1], points[i * 3 + 2]);
			far[p] = away;
			if (p === 0 || far[p] < far[nearest]) { nearest = p; limb = at; }
		}
		for (let p = 0; p < parts.length; p++) {
			if (!joined[p][nearest]) continue;
			const { joint } = parts[p], share = Math.max(0, 1 - (far[p] - far[nearest]) / limb) ** 2;
			if (share > (by.get(joint) ?? 0)) by.set(joint, share);
		}
		const kept = [...by].sort((a, b) => b[1] - a[1]).slice(0, 4), total = kept.reduce((sum, [, share]) => sum + share, 0);
		kept.forEach(([joint, share], k) => { index[i * 4 + k] = joint; weight[i * 4 + k] = share / total; });
	}
	return { index, weight };
}

export function skinner(surfaceOf) {
	return function skin(root, radii, material) {
		if (!root?.isObject3D || !radii || typeof radii !== "object") throw new TypeError("skin(root, { joint: radius, ... }, material)");
		const { joints, parts } = limbs(root, radii), round = n => Math.round(n * 1e5) / 1e5;
		const key = JSON.stringify(parts.map(({ a, b, ra, rb, joint }) => [...a.toArray().map(round), ...b.toArray().map(round), ra, rb, joint]));
		let shape = drawn.get(key);
		if (!shape) {
			const surface = grow(parts);
			shape = { ...surface, ...hold(surface, parts) };
			if (drawn.size > 63) drawn.delete(drawn.keys().next().value);
			drawn.set(key, shape);
		}
		const geometry = new BufferGeometry();
		geometry.setAttribute("position", new BufferAttribute(shape.points.slice(), 3));
		geometry.setAttribute("skinIndex", new BufferAttribute(shape.index.slice(), 4));
		geometry.setAttribute("skinWeight", new BufferAttribute(shape.weight.slice(), 4));
		geometry.setIndex(new BufferAttribute(shape.faces.slice(), 1));
		geometry.computeVertexNormals();
		const mesh = new SkinnedMesh(geometry, surfaceOf(material));
		mesh.name = "Skin";
		mesh.frustumCulled = false;
		root.add(mesh);
		mesh.bind(new Skeleton(joints, joints.map(joint => joint.matrixWorld.clone().invert().multiply(root.matrixWorld))), new Matrix4());
		return mesh;
	};
}
