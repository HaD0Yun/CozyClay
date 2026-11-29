// drei's <Line> is three-stdlib's Line2, screen-space by default (worldUnits
// false). Its raycast reads raycaster.camera to turn the pixel width into a
// world width and throws a TypeError on camera.near when the raycaster was aimed
// with set(origin, dir) instead of setFromCamera (#1429). The studio has many
// such raycasters that intersect recursively over groups holding a <Line>;
// patching callers one at a time kept missing some (#1197). Without a camera a
// screen-space line has no width to hit, so "no hit" is the right answer.
import { LineSegments2 } from "three-stdlib";

const GUARDED = Symbol.for("cozyclay.line2CameraGuard");

/** Idempotent: wrap LineSegments2.prototype.raycast (Line2 inherits it) once. */
export function installLine2RaycastGuard(proto = LineSegments2.prototype) {
	const original = proto.raycast;
	if (typeof original !== "function" || original[GUARDED]) return;
	const guarded = function raycast(raycaster, intersects) {
		if (!raycaster?.camera && !this.material?.worldUnits) return;
		return original.call(this, raycaster, intersects);
	};
	guarded[GUARDED] = true;
	proto.raycast = guarded;
}
