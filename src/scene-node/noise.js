const X = 374761393, Y = 668265263, Z = 1440662683;

/** A value from 0 to 1 for one corner of the lattice, from the sum of its three products. */
function corner(sum) {
	const n = Math.imul(sum ^ (sum >>> 13), 1274126177);
	return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
}

// Scenes call this millions of times while they are built, so it is one straight run without a closure or an array.
function smooth(x, y, z) {
	const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z);
	let u = x - i, v = y - j, w = z - k;
	u = u * u * (3 - 2 * u); v = v * v * (3 - 2 * v); w = w * w * (3 - 2 * w);
	const x0 = Math.imul(i, X), x1 = Math.imul(i + 1, X), y0 = Math.imul(j, Y), y1 = Math.imul(j + 1, Y), z0 = Math.imul(k, Z), z1 = Math.imul(k + 1, Z);
	const a = y0 + z0 | 0, b = y1 + z0 | 0, a0 = corner(x0 + a | 0), b0 = corner(x0 + b | 0);
	const near = a0 + (corner(x1 + a | 0) - a0) * u, front = near + (b0 + (corner(x1 + b | 0) - b0) * u - near) * v;
	if (w === 0) return front; // on the lattice, as every place of a noise(x, y) is
	const c = y0 + z1 | 0, d = y1 + z1 | 0, c0 = corner(x0 + c | 0), d0 = corner(x0 + d | 0), far = c0 + (corner(x1 + c | 0) - c0) * u;
	return front + (far + (d0 + (corner(x1 + d | 0) - d0) * u - far) * v - front) * w;
}

/** Fractal noise from 0 to 1, the same for the same place in every revision. */
export function noise(x, y = 0, z = 0) {
	let sum = 0;
	for (let i = 0, part = 0.5; i < 5; i++, part /= 2) { sum += part * smooth(x, y, z); x = 2 * x + 17; y = 2 * y + 9; z = 2 * z + 5; }
	return sum / 0.96875;
}
