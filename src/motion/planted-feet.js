import { Quaternion, Vector3 } from "three";
import { aimChain, LEG_IDS, solveIk } from "./ik.js";

const STEP = Math.PI / 36;

/** Re-solve each planted leg chain so its ankle returns to its plant point.
 * Runs after every hips transform while the body drag is active: the hips
 * move, the feet stay, the knees bend. Legs that cannot reach their plant
 * stretch toward it and the foot comes off — the natural reach limit. */
export function ikSolvePlantedFeet(chains, ikState) {
	const ankle = new Vector3();
	for (const id of LEG_IDS) {
		const plant = ikState.plants.get(id);
		const chain = chains.get(id);
		if (!plant || !chain) continue;
		// A bent leg lands short of its plant in one solve: the farther the hips went since the last one, the more. (An exact
		// hinge would land at once, and send the knee through the floor on a deep crouch.)
		for (let pass = 0; pass < 24; pass++) {
			solveIk(chain, plant);
			if (chain.bones[2].getWorldPosition(ankle).distanceTo(plant) < 5e-4) break;
		}
	}
}

/** A deep crouch over planted feet folds a leg through the floor where the foot stands behind the hip. The knee turns about
 * the line from hip to ankle, which both stay, by the least that brings it up to the floor. */
export function keepKneesUp(chains, plants, floorY = 0) {
	for (const [id] of plants) {
		const chain = chains.get(id);
		if (!chain) continue;
		const [hip, knee, ankle] = chain.bones.map(bone => bone.getWorldPosition(new Vector3()));
		const least = floorY + (chain.contactHeights?.[id === "leftFoot" ? "LeftLeg" : "RightLeg"] ?? 0.04);
		if (knee.y >= least) continue;
		const line = ankle.clone().sub(hip).normalize(), middle = hip.clone().addScaledVector(line, knee.clone().sub(hip).dot(line));
		const arm = knee.sub(middle), turned = new Vector3(), turn = new Quaternion();
		let best = null;
		for (let step = 1; step <= 36 && !(best?.y >= least); step++) for (const side of [1, -1]) {
			turned.copy(arm).applyQuaternion(turn.setFromAxisAngle(line, side * step * STEP)).add(middle);
			if (!best || turned.y > best.y) best = turned.clone();
		}
		aimChain(chain.bones, [hip, best, ankle], chain.rig);
	}
}
