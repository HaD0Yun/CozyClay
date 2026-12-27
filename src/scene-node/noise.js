const hash = (x, y, z) => {
	let n = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1440662683);
	n = Math.imul(n ^ (n >>> 13), 1274126177);
	return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
};
const ease = t => t * t * (3 - 2 * t), blend = (a, b, t) => a + (b - a) * t;

function smooth(x, y, z) {
	const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), u = ease(x - i), v = ease(y - j), w = ease(z - k);
	const row = (b, c) => blend(hash(i, b, c), hash(i + 1, b, c), u), layer = c => blend(row(j, c), row(j + 1, c), v);
	return blend(layer(k), layer(k + 1), w);
}

/** Fractal noise from 0 to 1, the same for the same place in every revision. */
export function noise(x, y = 0, z = 0) {
	let sum = 0;
	for (let i = 0, part = 0.5; i < 5; i++, part /= 2) { sum += part * smooth(x, y, z); x = 2 * x + 17; y = 2 * y + 9; z = 2 * z + 5; }
	return sum / 0.96875;
}
