// Mesh data for the shape oracle and its comparer: a geometry as full arrays or as a digest, and the solid measures.
// Everything here reads float32 values and sums in float64, the same on both sides of a comparison.

/** The digest of one array of `size`-wide items: count and, per component, min, max, sum and sum of squares. */
export function arrayDigest(array, size) {
	const count = size ? array.length / size : array.length, n = size || 1;
	const min = new Array(n).fill(Infinity), max = new Array(n).fill(-Infinity), sum = new Array(n).fill(0), sumsq = new Array(n).fill(0);
	for (let i = 0; i < array.length; i += 1) {
		const k = i % n, v = array[i];
		if (v < min[k]) min[k] = v;
		if (v > max[k]) max[k] = v;
		sum[k] += v;
		sumsq[k] += v * v;
	}
	return { count, min, max, sum, sumsq };
}

/** Triangles of a geometry as vertex index triples (its index, or its positions in order), inside its draw range. */
export function triangles(index, positionCount, drawRange) {
	const total = index ? index.length : positionCount;
	const start = drawRange?.start ?? 0, end = Math.min(total, start + (drawRange?.count ?? Infinity));
	const out = new Uint32Array(Math.floor((end - start) / 3) * 3);
	for (let i = 0; i < out.length; i += 1) out[i] = index ? index[start + i] : start + i;
	return out;
}

/** Volume (signed, by the divergence theorem), area and bounds of a triangle list over float32 positions. */
export function measures(position, tris) {
	let volume = 0, area = 0;
	const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
	for (let v = 0; v < position.length; v += 3) for (let k = 0; k < 3; k += 1) { min[k] = Math.min(min[k], position[v + k]); max[k] = Math.max(max[k], position[v + k]); }
	for (let t = 0; t < tris.length; t += 3) {
		const a = tris[t] * 3, b = tris[t + 1] * 3, c = tris[t + 2] * 3;
		const ax = position[a], ay = position[a + 1], az = position[a + 2];
		const ux = position[b] - ax, uy = position[b + 1] - ay, uz = position[b + 2] - az;
		const vx = position[c] - ax, vy = position[c + 1] - ay, vz = position[c + 2] - az;
		const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
		area += Math.hypot(nx, ny, nz) / 2;
		volume += (ax * nx + ay * ny + az * nz) / 6;
	}
	return { volume, area, bounds: { min, max } };
}

/** Closed (every edge between welded positions met once each way) and the count of connected pieces. */
export function topology(position, tris) {
	const ids = new Map(), weld = new Uint32Array(position.length / 3);
	for (let v = 0; v < weld.length; v += 1) {
		const key = `${position[3 * v]},${position[3 * v + 1]},${position[3 * v + 2]}`;
		if (!ids.has(key)) ids.set(key, ids.size);
		weld[v] = ids.get(key);
	}
	const edges = new Map();
	for (let t = 0; t < tris.length; t += 3) for (let k = 0; k < 3; k += 1) {
		const a = weld[tris[t + k]], b = weld[tris[t + ((k + 1) % 3)]], key = `${a},${b}`;
		edges.set(key, (edges.get(key) ?? 0) + 1);
	}
	let closed = tris.length > 0;
	for (const [key, n] of edges) { const [a, b] = key.split(","); if (edges.get(`${b},${a}`) !== n) { closed = false; break; } }
	const parent = Array.from({ length: ids.size }, (_, i) => i), find = (x) => { while (parent[x] !== x) x = parent[x] = parent[parent[x]]; return x; };
	const used = new Set();
	for (let t = 0; t < tris.length; t += 3) {
		const a = find(weld[tris[t]]);
		used.add(weld[tris[t]]); used.add(weld[tris[t + 1]]); used.add(weld[tris[t + 2]]);
		parent[find(weld[tris[t + 1]])] = a;
		parent[find(weld[tris[t + 2]])] = a;
	}
	const roots = new Set([...used].map(find));
	return { closed, parts: roots.size };
}

function closestOnSegment(p, a, b) { // squared distance from p to segment ab
	const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], length2 = d[0] ** 2 + d[1] ** 2 + d[2] ** 2;
	const t = length2 > 0 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / length2)) : 0;
	return (p[0] - a[0] - t * d[0]) ** 2 + (p[1] - a[1] - t * d[1]) ** 2 + (p[2] - a[2] - t * d[2]) ** 2;
}

/** Squared distance from p to triangle abc; a degenerate (zero-area) triangle is measured by its edges. */
function closestOnTriangle(p, a, b, c) {
	const d = closestOnFace(p, a, b, c);
	return Number.isFinite(d) ? d : Math.min(closestOnSegment(p, a, b), closestOnSegment(p, b, c), closestOnSegment(p, c, a));
}

function closestOnFace(p, a, b, c) { // squared distance from p to triangle abc, by the region of the triangle p projects into
	const sub = (x, y) => [x[0] - y[0], x[1] - y[1], x[2] - y[2]], dot = (x, y) => x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
	const ab = sub(b, a), ac = sub(c, a), ap = sub(p, a);
	const d1 = dot(ab, ap), d2 = dot(ac, ap);
	const at = (q) => { const d = sub(p, q); return dot(d, d); };
	if (d1 <= 0 && d2 <= 0) return at(a);
	const bp = sub(p, b), d3 = dot(ab, bp), d4 = dot(ac, bp);
	if (d3 >= 0 && d4 <= d3) return at(b);
	const vc = d1 * d4 - d3 * d2;
	if (vc <= 0 && d1 >= 0 && d3 <= 0) { const v = d1 / (d1 - d3); return at([a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]]); }
	const cp = sub(p, c), d5 = dot(ab, cp), d6 = dot(ac, cp);
	if (d6 >= 0 && d5 <= d6) return at(c);
	const vb = d5 * d2 - d1 * d6;
	if (vb <= 0 && d2 >= 0 && d6 <= 0) { const w = d2 / (d2 - d6); return at([a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]]); }
	const va = d3 * d6 - d5 * d4;
	if (va <= 0 && d4 - d3 >= 0 && d5 - d6 >= 0) { const w = (d4 - d3) / (d4 - d3 + (d5 - d6)); return at([b[0] + w * (c[0] - b[0]), b[1] + w * (c[1] - b[1]), b[2] + w * (c[2] - b[2])]); }
	const denom = 1 / (va + vb + vc), v = vb * denom, w = vc * denom;
	return at([a[0] + ab[0] * v + ac[0] * w, a[1] + ab[1] * v + ac[1] * w, a[2] + ab[2] * v + ac[2] * w]);
}

/** The largest distance from a vertex of (pa, ta) to the surface (pb, tb), with a uniform grid over b's triangles. */
export function farthestVertex(pa, ta, pb, tb) {
	if (!tb.length || !ta.length) return ta.length || tb.length ? Infinity : 0;
	const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
	for (let v = 0; v < pb.length; v += 3) for (let k = 0; k < 3; k += 1) { lo[k] = Math.min(lo[k], pb[v + k]); hi[k] = Math.max(hi[k], pb[v + k]); }
	const cells = Math.max(1, Math.min(64, Math.round(Math.cbrt(tb.length / 3)))), span = [0, 1, 2].map((k) => Math.max(hi[k] - lo[k], 1e-9) / cells);
	const cellOf = (x, k) => Math.max(0, Math.min(cells - 1, Math.floor((x - lo[k]) / span[k])));
	const grid = new Map();
	const corner = (v) => [pb[3 * v], pb[3 * v + 1], pb[3 * v + 2]];
	for (let t = 0; t < tb.length; t += 3) {
		const p = [corner(tb[t]), corner(tb[t + 1]), corner(tb[t + 2])];
		const c0 = [0, 1, 2].map((k) => cellOf(Math.min(p[0][k], p[1][k], p[2][k]), k)), c1 = [0, 1, 2].map((k) => cellOf(Math.max(p[0][k], p[1][k], p[2][k]), k));
		for (let x = c0[0]; x <= c1[0]; x += 1) for (let y = c0[1]; y <= c1[1]; y += 1) for (let z = c0[2]; z <= c1[2]; z += 1) {
			const key = (x * cells + y) * cells + z;
			if (!grid.has(key)) grid.set(key, []);
			grid.get(key).push(t);
		}
	}
	const used = new Set(ta);
	let worst = 0;
	for (const v of used) {
		const p = [pa[3 * v], pa[3 * v + 1], pa[3 * v + 2]], c = [0, 1, 2].map((k) => cellOf(p[k], k));
		let best = Infinity;
		for (let ring = 0; ring <= cells; ring += 1) {
			for (let x = c[0] - ring; x <= c[0] + ring; x += 1) for (let y = c[1] - ring; y <= c[1] + ring; y += 1) for (let z = c[2] - ring; z <= c[2] + ring; z += 1) {
				if (Math.max(Math.abs(x - c[0]), Math.abs(y - c[1]), Math.abs(z - c[2])) !== ring) continue;
				for (const t of grid.get((x * cells + y) * cells + z) ?? []) best = Math.min(best, closestOnTriangle(p, corner(tb[t]), corner(tb[t + 1]), corner(tb[t + 2])));
			}
			// every cell further out is at least `ring` cells away
			const reach = ring * Math.min(...span);
			if (best <= reach * reach) break;
		}
		worst = Math.max(worst, Math.sqrt(best));
	}
	return worst;
}

/** A geometry (BufferGeometry-like plain data: attributes { name: { size, normalized, array } }, index, groups, drawRange)
 *  as written to the oracle: full arrays, or a digest with the solid measures. */
export function digestGeometry(g) {
	const attributes = {};
	for (const [name, a] of Object.entries(g.attributes)) attributes[name] = { size: a.size, normalized: a.normalized, digest: arrayDigest(a.array, a.size) };
	const position = g.attributes.position?.array;
	const tris = position ? triangles(g.index, position.length / 3, g.drawRange) : new Uint32Array(0);
	return {
		attributes, index: g.index ? arrayDigest(g.index, 0) : null, groups: g.groups, drawRange: g.drawRange,
		triangles: tris.length / 3, ...(position ? { measure: measures(position, tris), ...topology(position, tris) } : {}),
	};
}
