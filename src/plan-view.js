// The Top-View's view as numbers: a centre on the floor and a zoom, how it is framed, panned and zoomed.
import { WORLD } from "./world-scale.js";

/** Half the plan's height at zoom 1, in metres. */
export const PLAN_EXTENT = 12.4;
const ZOOM_MAX = 4;
// Zoomed all the way out the plan holds the whole floor and a margin.
const ZOOM_MIN = PLAN_EXTENT / (WORLD.position * 1.1);
const FRAME_MARGIN = 2; // metres around the content when the view frames it
const FRAME_ZOOM_MAX = 2.4; // the closest a framing comes by itself: about 10 m of floor from top to bottom
const TAG_SHARE = 0.14; // the share of the board's height its title takes at the top
const FOCUS_SIZE = 30, FOCUS_NEAR = 12; // metres: a prop wider than this, or farther off, is not framed

export const clampZoom = (zoom) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Number.isFinite(zoom) ? zoom : 1));
const clampCentre = (value) => Math.max(-WORLD.position, Math.min(WORLD.position, value));
/** Three significant digits for the stored zoom (the tag's readout); the live view keeps its own. */
export const roundZoom = (zoom) => Number(clampZoom(zoom).toPrecision(3));
/** The tag's readout: two decimals as before, two significant digits below 0.1 (a whole large floor is 0.0041). */
export const planZoomLabel = (zoom) => (zoom >= 0.1 ? zoom.toFixed(2).replace(/\.?0+$/, "") : String(Number(zoom.toPrecision(2))));

/** Set the orthographic plan camera to a view, for a pane of this aspect. */
export function applyPlanView(camera, view, aspect) {
	const extent = PLAN_EXTENT / clampZoom(view.zoom);
	camera.top = extent;
	camera.bottom = -extent;
	camera.left = -extent * aspect;
	camera.right = extent * aspect;
	camera.position.x = view.x;
	camera.position.z = view.z;
	camera.updateProjectionMatrix();
	camera.updateMatrixWorld();
}

/** Metres in one CSS pixel of the board, or 0 before it is laid out. */
export function planPixel(camera, host) {
	return camera?.isOrthographicCamera && host?.clientHeight ? (camera.top - camera.bottom) / camera.zoom / host.clientHeight : 0;
}

/** What the view is about: the people, the cameras and their routes (`points`), with the props that stand among them. A
 * ground, a backdrop or a far street is not what the board is for: framed too, it left the people a speck in a corner. */
export function planFocusBoxes(points, boxes) {
	const about = planContentBounds({ points });
	if (!about) return boxes;
	return boxes.filter(({ x, z, width, depth }) => Math.max(width, depth) <= FOCUS_SIZE
		&& x >= about.minX - FOCUS_NEAR && x <= about.maxX + FOCUS_NEAR && z >= about.minZ - FOCUS_NEAR && z <= about.maxZ + FOCUS_NEAR);
}

/** The floor box the board's content covers, or null when there is none. */
export function planContentBounds({ points = [], boxes = [] }) {
	let minX = Infinity, maxX = -Infinity, minZ = Infinity, maxZ = -Infinity;
	const add = (x, z) => {
		if (!Number.isFinite(x) || !Number.isFinite(z)) return;
		minX = Math.min(minX, x); maxX = Math.max(maxX, x);
		minZ = Math.min(minZ, z); maxZ = Math.max(maxZ, z);
	};
	for (const point of points) if (point) add(point.x, point.z);
	for (const box of boxes) {
		const cos = Math.cos(box.yaw ?? 0), sin = Math.sin(box.yaw ?? 0);
		for (const [u, v] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
			const lx = (u * box.width) / 2, lz = (v * box.depth) / 2;
			add(box.x + lx * cos + lz * sin, box.z - lx * sin + lz * cos);
		}
	}
	return minX <= maxX ? { minX, maxX, minZ, maxZ } : null;
}

/** Where bodies are over the timeline (`at(id, frame)`: a take, a carrier), every few frames and at the last one. */
export function travelPoints(ids, frameCount, at, step = 6) {
	const points = [];
	for (const id of ids) {
		for (let frame = 0; frame < frameCount; frame += step) points.push(at(id, frame));
		points.push(at(id, Math.max(0, frameCount - 1)));
	}
	return points.filter(Boolean);
}

/**
 * The framing the plan opens with: all of the content, close enough to read. A
 * zoom the wheel set (any but 1) stays while the content fits it, so a layout
 * keeps the view its user chose; otherwise the view goes as far out as the
 * content needs, up to the zoom limit.
 */
export function openingPlanView(bounds, aspect, zoom) {
	const kept = { x: 0, z: 0, zoom: clampZoom(zoom) };
	if (!bounds) return kept;
	const half = PLAN_EXTENT / kept.zoom;
	const inside = Math.max(Math.abs(bounds.minX), Math.abs(bounds.maxX)) <= half * aspect && Math.max(Math.abs(bounds.minZ), Math.abs(bounds.maxZ)) <= half;
	if (inside && kept.zoom !== 1) return kept;
	const needHalf = Math.max((bounds.maxZ - bounds.minZ) / 2 / (1 - TAG_SHARE), (bounds.maxX - bounds.minX) / 2 / aspect) + FRAME_MARGIN;
	const framed = clampZoom(Math.min(kept.zoom === 1 ? FRAME_ZOOM_MAX : kept.zoom, PLAN_EXTENT / needHalf));
	return {
		x: clampCentre((bounds.minX + bounds.maxX) / 2),
		z: clampCentre((bounds.minZ + bounds.maxZ) / 2 - (TAG_SHARE * PLAN_EXTENT) / framed),
		zoom: framed,
	};
}

/** Pan by a pointer movement in CSS pixels: the floor under the pointer follows it. */
export function pannedPlanView(view, dx, dy, paneHeight) {
	const perPixel = (2 * PLAN_EXTENT) / clampZoom(view.zoom) / Math.max(1, paneHeight);
	return { ...view, x: clampCentre(view.x - dx * perPixel), z: clampCentre(view.z - dy * perPixel) };
}

/** Zoom by a factor about a pane point (u, v in -1..1, v down), keeping the floor point there. */
export function zoomedPlanView(view, factor, u, v, aspect) {
	const zoom = clampZoom(view.zoom * factor);
	const before = PLAN_EXTENT / clampZoom(view.zoom), after = PLAN_EXTENT / zoom;
	return {
		x: clampCentre(view.x + u * aspect * (before - after)),
		z: clampCentre(view.z + v * (before - after)),
		zoom,
	};
}

/** Whether two footprints (plan-footprint.js) are one place and size on the board, to a tenth of a millimetre. */
export function sameFootprint(a, b) {
	const near = (x, y) => Math.abs(x - y) < 1e-4;
	return near(a.x, b.x) && near(a.z, b.z) && near(a.yaw, b.yaw) && near(a.lies, b.lies) && near(a.footprint.width, b.footprint.width) && near(a.footprint.depth, b.footprint.depth);
}
