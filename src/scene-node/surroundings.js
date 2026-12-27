import { Color, DataUtils, Vector3 } from "three";
import { daylight } from "./atmosphere.js";

// What stands around a scene and lights it from every side: the open sky under the sun, or an enclosure of one paint.
// Both answer the light that falls straight from the lamp, and the radiance that comes from each direction.
const WIDE = 1024, PIXEL = 2 * Math.PI / WIDE;
const luminance = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

function open(from) {
	const toSun = new Vector3(...from).normalize(), { sun, look } = daylight(toSun.y), rows = 48, columns = 32, known = [];
	// The sky is the same on both sides of the sun. Rows crowd at the horizon.
	const side = Math.hypot(toSun.x, toSun.z) || 1, level = v => Math.sign(v * 2 - 1) * (v * 2 - 1) ** 2;
	for (let j = 0; j <= rows; j++) for (let i = 0; i <= columns; i++) {
		const y = level(j / rows), across = Math.cos(i / columns * Math.PI);
		known.push(look(y, Math.sqrt(1 - y * y) * across * Math.sqrt(1 - toSun.y ** 2) + y * toSun.y));
	}
	const radiance = (x, y, z) => {
		const flat = Math.hypot(x, z) || 1, across = Math.acos(Math.min(1, Math.max(-1, (x * toSun.x + z * toSun.z) / (flat * side)))) / Math.PI * columns;
		const down = (1 + Math.sign(y) * Math.sqrt(Math.abs(y))) / 2 * rows, i = Math.min(columns - 1, Math.floor(across)), j = Math.min(rows - 1, Math.floor(down));
		const a = across - i, b = down - j, at = j * (columns + 1) + i;
		return [0, 1, 2].map(k => (known[at][k] * (1 - a) + known[at + 1][k] * a) * (1 - b) + (known[at + columns + 1][k] * (1 - a) + known[at + columns + 2][k] * a) * b);
	};
	return { key: sun, radiance };
}

/**
 * Walls of one paint far around, as in an integrating sphere: they send on what the lamp throws on them, over and over.
 * The indirect light is key/4 · p/(1-p) for a paint that returns the share p.
 */
function enclosed(from, paint, lamp) {
	const toSun = new Vector3(...from).normalize(), key = lamp.toArray(), share = paint.toArray().map(value => Math.min(0.9, value));
	const indirect = share.map((p, k) => key[k] / 4 * p / (1 - p));
	return { key, radiance(x, y, z) {
		const struck = Math.max(0, -(x * toSun.x + y * toSun.y + z * toSun.z));
		return share.map((p, k) => p / Math.PI * (key[k] * struck + indirect[k]));
	} };
}

function map(width, height, radiance) {
	const data = new Uint16Array(width * height * 4), half = DataUtils.toHalfFloat;
	for (let row = 0, at = 0; row < height; row++) {
		const up = Math.PI * ((row + 0.5) / height - 0.5), y = Math.sin(up), flat = Math.cos(up);
		for (let i = 0; i < width; i++, at += 4) {
			const turn = 2 * Math.PI * ((i + 0.5) / width - 0.5), color = radiance(Math.cos(turn) * flat, y, Math.sin(turn) * flat);
			for (let k = 0; k < 3; k++) data[at + k] = half(Math.min(65000, color[k]));
			data[at + 3] = half(1);
		}
	}
	return { width, height, data };
}

// As a light meter with a white dome reads it: the lamp over the half that faces it, and the mean of all around.
function metered({ key, radiance }) {
	const around = [0, 0, 0], count = 512;
	for (let i = 0; i < count; i++) {
		const y = 1 - 2 * (i + 0.5) / count, turn = i * Math.PI * (3 - Math.sqrt(5)), flat = Math.sqrt(1 - y * y), color = radiance(Math.cos(turn) * flat, y, Math.sin(turn) * flat);
		for (let k = 0; k < 3; k++) around[k] += color[k] * Math.PI / count;
	}
	return luminance(key) / 2 + luminance(around);
}

/** The radiance that the film curve the editor draws with shows as `shown`. */
function exposed(shown) {
	const film = v => (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081);
	let low = 0, high = 100;
	for (let i = 0; i < 50; i++) { const middle = (low + high) / 2; if (film(middle / 0.6) < shown) low = middle; else high = middle; }
	return low;
}
// An 18 % grey card is to come out as 18 % grey, and nothing need be brighter than white.
const GREY = exposed(0.18) / 0.18 * Math.PI, WHITE = exposed(0.99);

/**
 * `size` is how wide the lamp looks, in degrees; `haze` the density of the fog, per metre. `level` 1 is what a camera sets itself to. `paint(x, y, z, color)` may
 * return another radiance for a direction, in the same units.
 */
export function surroundings({ from, back, color = 0xffffff, size, level, haze, paint }) {
	const lamp = new Color(color), base = back === undefined ? open(from) : enclosed(from, new Color(back), lamp);
	const key = back === undefined ? base.key.map((value, k) => value * lamp.toArray()[k]) : base.key;
	const scale = level * GREY / Math.max(1e-6, metered({ ...base, key }));
	const lit = (x, y, z) => base.radiance(x, y, z).map(value => value * scale);
	const seen = paint ? (x, y, z) => { const own = lit(x, y, z), other = paint(x, y, z, new Color(...own)); return other?.isColor ? other.toArray() : other ?? own; } : lit;
	const toSun = new Vector3(...from).normalize(), half = size * Math.PI / 360, power = key.map(value => value * scale);
	const horizon = around(seen);
	// Haze lies over the ground of the backdrop too, thicker the farther a look goes before it lands.
	const veiled = !haze || back !== undefined ? seen : (x, y, z) => {
		const own = seen(x, y, z), clear = y < 0 ? Math.exp(-((haze * 2 / -y) ** 2)) : 1;
		return own.map((value, k) => horizon[k] + (value - horizon[k]) * clear);
	};
	// The sun itself is drawn in the backdrop and left out of the reflections, where the lamp already is.
	const disc = (x, y, z) => {
		const own = veiled(x, y, z);
		if (back !== undefined) return own;
		// Its rim is as soft as a pixel of the picture is wide, and its light is the lamp's, spread over what it covers.
		const away = Math.acos(Math.min(1, x * toSun.x + y * toSun.y + z * toSun.z)), cover = Math.min(1, Math.max(0, (half - away) / PIXEL + 0.5));
		return cover ? own.map((value, k) => value + cover * Math.min(WHITE * power[k] / Math.max(...power), power[k] / (2 * Math.PI * (1 - Math.cos(half))))) : own;
	};
	return { power, reflected: map(128, 64, seen), backdrop: map(WIDE, WIDE / 2, disc), horizon };
}
function around(radiance) {
	const mean = [0, 0, 0], count = 32;
	for (let i = 0; i < count; i++) radiance(Math.cos(i / count * 2 * Math.PI), 0.01, Math.sin(i / count * 2 * Math.PI)).forEach((value, k) => { mean[k] += value / count; });
	return mean;
}
