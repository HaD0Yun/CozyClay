import { Color, DirectionalLight, FogExp2 } from "three";
import { idleCasters } from "./shadow-need.js";
import { shadows } from "./shadows.js";
import { surroundings } from "./surroundings.js";

const NAMES = ["from", "size", "level", "color", "back", "haze", "paint"];

/**
 * light({ from, size, level, color, back, haze, paint }): one lamp far away, and what it makes of its surroundings. In
 * the open that is the sky. With `back`, a paint, it is a room or a studio of that paint. Nothing here is a look of its
 * own: a low `from` is an evening, a small `level` a night.
 */
export function sceneLight(scene, hang) {
	let sun;
	function light(asked = {}) {
		if (!asked || typeof asked !== "object") throw new TypeError("light({from:[x,y,z],...}) takes one object with " + NAMES.join(", "));
		for (const name of Object.keys(asked)) if (!NAMES.includes(name)) throw new TypeError("light has no " + name + ". Use " + NAMES.join(", "));
		if (sun) throw new Error("Call light once. Add lamps with THREE lights.");
		const { from = [3, 5, 4], size = 0.53, level = 1, haze } = asked;
		if (!Array.isArray(from) || from.length !== 3 || !from.every(Number.isFinite) || !from.some(Boolean)) throw new TypeError("light from is [x,y,z], the direction the light comes from");
		if (!(size > 0 && size < 180) || !(level >= 0)) throw new RangeError("light needs a size in degrees and a level of 0 or more");
		// The distance at which a dark thing keeps 2 % of its contrast, as visibility is defined.
		const density = haze ? Math.sqrt(-Math.log(0.02)) / haze : 0;
		const { power, reflected, backdrop, horizon } = surroundings({ ...asked, from, size, level, haze: density });
		hang(scene, { reflected, backdrop });
		const strength = Math.max(...power, 1e-6);
		sun = new DirectionalLight(new Color(...power.map(value => value / strength)), strength);
		sun.position.set(...from);
		sun.userData.lampSize = size;
		scene.add(sun, sun.target);
		if (density) scene.fog = new FogExp2(new Color(...horizon), density);
		return sun;
	}
	// Once the module is built, so that it need not list what casts.
	const finish = () => {
		if (!sun || sun.castShadow) return;
		shadows(sun, scene.children.filter(child => !child.isLight));
		for (const mesh of idleCasters(scene, sun)) mesh.castShadow = false;
	};
	return { light, finish };
}
