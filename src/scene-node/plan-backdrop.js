import { Color } from "three";
import { STAGE_BACKGROUND } from "../grid-view.js";

const GROUND = new Color(STAGE_BACKGROUND);

/** Draw the plan over the studio's plain ground: seen from above, a set's sky and its haze only wash the board out. */
export function onPlanBackdrop(scene, draw) {
	const { background, fog } = scene, kept = fog && { near: fog.near, far: fog.far, density: fog.density };
	scene.background = GROUND;
	if (fog) Object.assign(fog, fog.isFogExp2 ? { density: 0 } : { near: 1e5, far: 2e5 });
	try { draw(); } finally {
		scene.background = background;
		if (fog?.isFogExp2) fog.density = kept.density;
		else if (fog) Object.assign(fog, { near: kept.near, far: kept.far });
	}
}
