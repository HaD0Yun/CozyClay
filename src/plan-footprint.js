import { EMPTY_MARKER_SIZE, isEmptyObject, objectSize } from "./scene-objects.js";
import { aimAt } from "./controls.jsx";

// A whole room or street is one object of its scene. It is picked by its marker, or no press would reach what stands in it.
const SET_SIZE = 8;

/** Where an object is on the board and how much of it: what the scene's code draws lies where that has it (`boxOf`), not at
 * its record. An Empty has its marker's size. `lies` is how its footprint is turned. */
export function footprintOf(object, boxOf) {
	const box = boxOf?.(object.id), yaw = (object.rot * Math.PI) / 180;
	const width = box && box.max.x - box.min.x, depth = box && box.max.z - box.min.z;
	if (box && Math.max(width, depth) <= SET_SIZE) return { x: (box.min.x + box.max.x) / 2, z: (box.min.z + box.max.z) / 2, yaw, lies: 0, footprint: { width, depth } };
	const size = isEmptyObject(object) ? { width: EMPTY_MARKER_SIZE, depth: EMPTY_MARKER_SIZE } : objectSize(object);
	return { x: object.x, z: object.z, yaw, lies: yaw, footprint: { width: size.width, depth: size.depth } };
}

/** Everything of the set that a press can take. On a route or by code a thing is drawn away from its record: it is picked
 * where it is drawn, and a drag moves the record by as much (`away`). */
export function objectTargets({ sceneObjects, drawnObjects, selectedSceneObjectId, boxOf }, unit) {
	const drawn = new Map(drawnObjects.map((object) => [object.id, object]));
	return sceneObjects.map((object) => {
		const shown = drawn.get(object.id) ?? object, at = footprintOf(shown, boxOf);
		return { id: `object:${object.id}`, objectId: object.id, ...at,
			away: { x: at.x - object.x, z: at.z - object.z, rot: shown.rot - object.rot },
			handleDist: at.footprint.depth / 2 + 14 * unit, selected: object.id === selectedSceneObjectId };
	});
}

/** What the camera stays turned to while it is dragged, and how far beside it it looks. `kept` is what the picture holds:
 * null on a rail, whose head turns by itself; undefined for the middle of the cast. */
export function cameraHold(position, look, kept, castAim) {
	if (kept === null) return null;
	if (!kept) return { target: castAim(), yaw: 0, pitch: 0 };
	const { yaw, pitch } = aimAt(position, kept);
	return { target: kept, yaw: look.yaw - yaw, pitch: look.pitch - pitch };
}
