import { Object3D } from "three";
import { followSet } from "../stage-shadow-fit.js";
import "../soft-shadows.js";

const SOFT_TEXELS = 4;

// Directional shadows are opt-in. Reuse the editor's moving, texel-snapped
// shadow camera so the author does not have to fit a fixed box by hand.
export function shadows(sun, casters, receivers = []) {
	if (!sun?.isDirectionalLight) throw new TypeError("shadows needs a THREE.DirectionalLight");
	sun.castShadow = true;
	// The box follows what is seen, so a penumbra counted in its texels is as soft on a table top as in a street.
	sun.userData.shadowTexels = sun.shadow.radius > 1 ? Math.min(sun.shadow.radius, 8) : SOFT_TEXELS;
	if (!Object.hasOwn(sun.shadow, "updateMatrices")) followSet(sun);
	function enable(roots, cast) {
		for (const root of [roots].flat()) root.traverse(node => {
			if (!node.isMesh || node.userData.beautyOnly) return;
			node.receiveShadow = true;
			const transparent = Array.isArray(node.material) ? node.material.every(m => m.transparent) : node.material?.transparent;
			if (cast && !transparent) node.castShadow = true;
		});
	}
	enable(casters, true);
	enable(receivers, false);
	return sun;
}

// Scenes written before shadows were worked out laid a dark ellipse under things. Their calls still answer a handle, which
// is not drawn.
export const contactShadow = () => Object.assign(new Object3D(), { opacity: 0 });
