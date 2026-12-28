import { Box3, Vector3 } from "three";
import { placementInFront } from "../scene-objects.js";
import { openStageRect } from "./open-stage.js";

const BODY = { width: 0.6, depth: 0.6 }, BODY_HEIGHT = 1.8;
// A light, an effect or an Empty has no size of its own; its handle and its picture still need room.
const SMALLEST = 0.4;
// A room, a wall or a row of trees is one box with mostly air in it: a thing lands inside, not beside it.
const SCENERY = 6;

/** Where a new thing stands when nobody named a place: on the floor at the middle of the view, beside what already stands
 * there. A light hangs over that spot, as high as it is meant to and still in the picture. */
function landing(view, { footprint = BODY, height = BODY_HEIGHT, y = 0 }) {
	const through = view.lookThroughShot, camera = (through ? view.shotCamRef : view.editorCamRef).current;
	if (!camera) return {};
	const { yaw, pitch } = (through ? view.look : view.editorLook).current, eye = camera.position;
	// The floor at the middle of the picture, or nearer: no farther than needed to be seen above its lower edge.
	const floorAt = angle => angle > 0 && eye.y > 0 ? eye.y / Math.tan(angle) : Infinity;
	const near = Math.max(1.5, floorAt(Math.min(1.5, camera.fov * Math.PI / 180 * 0.35 - pitch)));
	const distance = Number.isFinite(near) ? Math.max(near, Math.min(6, floorAt(-pitch))) : undefined;
	const spot = placementInFront(eye, yaw, distance);
	const taken = view.sceneObjects.filter(row => !row.hidden && !row.attach).map(row => view.source?.instances.boxOf(row.id) ?? standing(row))
		.concat(view.characters.filter(row => !row.hidden).map(row => standing({ ...row, footprint: BODY, height: BODY_HEIGHT })))
		.filter(({ min, max }) => max.x - min.x < SCENERY && max.z - min.z < SCENERY);
	const top = eye.y + Math.hypot(spot.x - eye.x, spot.z - eye.z) * Math.tan(Math.min(1.4, pitch + camera.fov * Math.PI / 180 * 0.25)); // with room for its handles above it
	const hung = y && Math.round(Math.min(y, Math.max(0.5, top)) * 20) / 20;
	// To the right and the left in turn, as far as the picture shows and 5 m at most, then in rows behind.
	const stage = openStageRect(), seen = Math.hypot(spot.x - eye.x, spot.z - eye.z) * Math.tan(camera.fov * Math.PI / 360) * (stage ? stage.width / stage.height : 1) * 0.75;
	const row = 2 * Math.floor(Math.min(5, Math.max(0.5, seen - footprint.width / 2)) / 0.5) + 1;
	const beside = step => {
		const inRow = step % row, aside = Math.ceil(inRow / 2) * (inRow % 2 ? 0.5 : -0.5), behind = Math.floor(step / row);
		return { x: Math.round((spot.x + Math.cos(yaw) * aside - Math.sin(yaw) * behind) * 20) / 20,
			z: Math.round((spot.z - Math.sin(yaw) * aside - Math.cos(yaw) * behind) * 20) / 20, y: hung, footprint, height };
	};
	const free = Array.from({ length: row * 12 }, (_, step) => beside(step)).find(place => {
		const box = standing(place);
		return !taken.some(other => other.intersectsBox(box));
	});
	const at = free ?? beside(0);
	return { x: at.x, z: at.z, ...(y ? { y: hung } : {}) };
}

function standing({ x, y = 0, z, footprint, height, scaleX = 1, scaleY = 1, scaleZ = 1 }) {
	const width = Math.max(SMALLEST, footprint.width * scaleX) / 2, depth = Math.max(SMALLEST, footprint.depth * scaleZ) / 2;
	return new Box3(new Vector3(x - width, y + 0.05, z - depth), new Vector3(x + width, y + Math.max(SMALLEST, height * scaleY), z + depth));
}

/** The record at the place that was asked for, or else where a new thing lands. */
export function land(view, record, placement) {
	return placement?.x === undefined && placement?.z === undefined ? { ...record, ...landing(view, record) } : record;
}
