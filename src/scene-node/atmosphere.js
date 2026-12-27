// Daylight worked out from where the sun stands: the light that is left of it, and what the air scatters into every
// direction. The numbers are measured properties of the Earth's air (Hillaire 2020, Bruneton 2017), in metres.
const GROUND = 6360e3, TOP = 6460e3, EYE = 2;
const RAYLEIGH = [5.802e-6, 13.558e-6, 33.1e-6], RAYLEIGH_HEIGHT = 8000;
const MIE = 3.996e-6, MIE_LOST = 4.44e-6, MIE_HEIGHT = 1200, MIE_FORWARD = 0.8;
const OZONE = [0.65e-6, 1.881e-6, 0.085e-6];
const RGB = [0, 1, 2];
const phaseRayleigh = c => 3 / (16 * Math.PI) * (1 + c * c);
const phaseMie = c => {
	const g = MIE_FORWARD, k = 3 / (8 * Math.PI) * (1 - g * g) / (2 + g * g);
	return k * (1 + c * c) / (1 + g * g - 2 * g * c) ** 1.5;
};

/** How far a ray from radius r, with cosine mu to the vertical, runs until it leaves the air or meets the ground. */
function reach(r, mu) {
	const b = r * mu, ground = b * b - r * r + GROUND * GROUND;
	if (mu < 0 && ground >= 0) return { length: -b - Math.sqrt(ground), hits: true };
	return { length: -b + Math.sqrt(b * b - r * r + TOP * TOP), hits: false };
}
function air(height) {
	const rayleigh = Math.exp(-height / RAYLEIGH_HEIGHT), mie = Math.exp(-height / MIE_HEIGHT), ozone = Math.max(0, 1 - Math.abs(height - 25e3) / 15e3);
	return { rayleigh: RGB.map(i => RAYLEIGH[i] * rayleigh), mie: MIE * mie, lost: RGB.map(i => RAYLEIGH[i] * rayleigh + MIE_LOST * mie + OZONE[i] * ozone) };
}

function table(width, height, sample) {
	const data = Array.from({ length: width * height }, (_, i) => sample((i % width) / (width - 1), Math.floor(i / width) / (height - 1)));
	return (u, v) => {
		const x = Math.min(1, Math.max(0, u)) * (width - 1), y = Math.min(1, Math.max(0, v)) * (height - 1);
		const i = Math.min(width - 2, Math.floor(x)), j = Math.min(height - 2, Math.floor(y)), a = x - i, b = y - j, at = j * width + i;
		return RGB.map(k => (data[at][k] * (1 - a) + data[at + 1][k] * a) * (1 - b) + (data[at + width][k] * (1 - a) + data[at + width + 1][k] * a) * b);
	};
}
// The cosine is squeezed toward the horizon, where the path through the air changes fastest.
const toCosine = u => Math.sign(u * 2 - 1) * (u * 2 - 1) ** 2, fromCosine = mu => (1 + Math.sign(mu) * Math.sqrt(Math.abs(mu))) / 2;
const toHeight = v => (TOP - GROUND) * v * v, fromHeight = h => Math.sqrt(Math.max(0, h) / (TOP - GROUND));

let shared;
/** What is left of light from outside the air, and the light that has been scattered more than once. Built on first use. */
function tables() {
	if (shared) return shared;
	const through = table(128, 32, (u, v) => {
		const r = GROUND + toHeight(v), mu = toCosine(u), { length, hits } = reach(r, mu), depth = [0, 0, 0], steps = 40;
		if (hits) return [0, 0, 0];
		for (let i = 0; i < steps; i++) {
			const t = (i + 0.5) / steps * length, { lost } = air(Math.sqrt(r * r + t * t + 2 * r * mu * t) - GROUND);
			for (const k of RGB) depth[k] += lost[k] * length / steps;
		}
		return depth.map(d => Math.exp(-d));
	});
	const passed = (h, mu) => through(fromCosine(mu), fromHeight(h));
	const again = table(24, 8, (u, v) => {
		const sun = toCosine(u), h = Math.max(EYE, toHeight(v) * 0.999), seen = [0, 0, 0], returned = [0, 0, 0], rows = 8, columns = 8;
		for (let i = 0; i < rows; i++) for (let j = 0; j < columns; j++) {
			const y = (i + 0.5) / rows * 2 - 1, turn = (j + 0.5) / columns * Math.PI, x = Math.sqrt(1 - y * y) * Math.cos(turn);
			const ray = march({ h, mu: y, sun, toSun: x * Math.sqrt(1 - sun * sun) + y * sun, passed, albedo: 0.3, even: true, steps: 16 });
			for (const k of RGB) { seen[k] += ray.light[k] / (rows * columns); returned[k] += ray.share[k] / (rows * columns); }
		}
		return RGB.map(k => seen[k] / (1 - returned[k]));
	});
	return shared = { passed, again: (h, mu) => again(fromCosine(mu), fromHeight(h)) };
}

function march({ h, mu, sun, toSun, passed, again, albedo, even, steps }) {
	const r = GROUND + h, { length, hits } = reach(r, mu), light = [0, 0, 0], share = [0, 0, 0], left = [1, 1, 1];
	const flat = 1 / (4 * Math.PI), rayleighPhase = even ? flat : phaseRayleigh(toSun), miePhase = even ? flat : phaseMie(toSun);
	for (let i = 0, from = 0; i < steps; i++) {
		// Short steps near the eye, where the air is thick.
		const to = length * ((i + 1) / steps) ** 2, t = (from + to) / 2, step = to - from, at = Math.sqrt(r * r + t * t + 2 * r * mu * t);
		const height = at - GROUND, high = (r * sun + t * toSun) / at, { rayleigh, mie, lost } = air(height), sunlight = passed(height, high), more = again?.(height, high);
		for (const k of RGB) {
			const kept = Math.exp(-lost[k] * step), part = left[k] * (1 - kept) / lost[k];
			light[k] += part * (sunlight[k] * (rayleigh[k] * rayleighPhase + mie * miePhase) + (more ? more[k] * (rayleigh[k] + mie) : 0));
			share[k] += part * (rayleigh[k] + mie);
			left[k] *= kept;
		}
		from = to;
	}
	if (hits) {
		const high = Math.max(0, sun), sunlight = passed(0, sun);
		for (const k of RGB) light[k] += left[k] * albedo / Math.PI * sunlight[k] * high;
	}
	return { light, share, left, hits };
}

/**
 * Both for sunlight 1 above the air: `sun` is what is left of it on a plane that faces it, look(y, toSun) the radiance
 * from the direction of height y. The ground is lit by the sun and by the whole sky.
 */
export function daylight(height, albedo = 0.3) {
	const { passed, again } = tables(), ray = (y, toSun) => march({ h: EYE, mu: y, sun: height, toSun, passed, again, albedo, steps: 24 });
	const sky = [0, 0, 0], rows = 10, columns = 8, flat = Math.sqrt(1 - height * height);
	for (let i = 0; i < rows; i++) for (let j = 0; j < columns; j++) {
		const y = Math.sqrt((i + 0.5) / rows), { light } = ray(y, Math.sqrt(1 - y * y) * Math.cos((j + 0.5) / columns * Math.PI) * flat + y * height);
		for (const k of RGB) sky[k] += light[k] * Math.PI / (rows * columns);
	}
	return { sun: passed(EYE, height), look(y, toSun) {
		const { light, left, hits } = ray(y, toSun);
		return hits ? RGB.map(k => light[k] + left[k] * albedo / Math.PI * sky[k]) : light;
	} };
}
