#!/usr/bin/env node
// The Top-View's pan and zoom math: the opening framing comes close to a small
// scene, keeps a zoom its user set, frames a long scene whole, and a pan or a
// zoom keeps the floor point under the pointer.
import { PLAN_EXTENT, openingPlanView, pannedPlanView, planContentBounds, planFocusBoxes, planPixel, planZoomLabel, travelPoints, zoomedPlanView } from "../src/plan-view.js";
import { WORLD } from "../src/world-scale.js";

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};
const near = (a, b, eps = 1e-9) => Math.abs(a - b) <= eps;

// The floor point under pane point (u, v), v down, for a view on a pane of this aspect.
const floorAt = (view, u, v, aspect) => {
	const half = PLAN_EXTENT / view.zoom;
	return { x: view.x + u * half * aspect, z: view.z + v * half };
};

const small = planContentBounds({ points: [{ x: -3, z: 2 }, { x: 4, z: -5 }], boxes: [{ x: 0, z: 0, yaw: 0, width: 2, depth: 2 }] });
const close = openingPlanView(small, 1, 1), topLeft = floorAt(close, -1, -1, 1), bottomRight = floorAt(close, 1, 1, 1);
expect("a small scene is framed close and whole", close.zoom > 1.8 && topLeft.x < -3 && bottomRight.x > 4 && topLeft.z < -5 && bottomRight.z > 2, JSON.stringify(close));
expect("with room for the board's title over it", -5 - topLeft.z > bottomRight.z - 2, JSON.stringify({ topLeft, bottomRight }));
expect("one thing alone is not blown up", openingPlanView(planContentBounds({ points: [{ x: 1, z: 1 }] }), 1, 1).zoom === 2.4);
expect("a layout's own zoom stays", openingPlanView(small, 1, 1.5).zoom === 1.5 && openingPlanView(small, 1, 1.5).x === 0);
expect("an empty board opens on the stage centre", JSON.stringify(openingPlanView(null, 1, 0.8)) === JSON.stringify({ x: 0, z: 0, zoom: 0.8 }));

for (const span of [60, 200]) {
	const bounds = planContentBounds({ points: [{ x: 0, z: 0 }, { x: span, z: 0 }], boxes: [{ x: span / 2, z: 0, yaw: 0, width: span, depth: 4 }] });
	const view = openingPlanView(bounds, 1, 1);
	const left = floorAt(view, -1, 0, 1), right = floorAt(view, 1, 0, 1);
	expect(`a ${span} m scene is framed whole on a square pane`, left.x <= 0 && right.x >= span && near(view.x, span / 2), JSON.stringify({ view, left, right }));
}
// The old limit: zoom 0.25 about the stage centre, a 99.2 m square.
expect("the old widest view was 99.2 m", near(2 * PLAN_EXTENT / 0.25, 99.2, 1e-6));
const widest = openingPlanView({ minX: -WORLD.position, maxX: WORLD.position, minZ: 0, maxZ: 0 }, 1, 1);
expect("the widest view now holds the whole floor", 2 * PLAN_EXTENT / widest.zoom >= 2 * WORLD.position, JSON.stringify(widest));

// A ground, a sky and a far street are drawn, but the view is framed on the people and what stands among them.
const people = [{ x: 0, z: 0 }, { x: 4, z: 3 }], table = { x: 2, z: 1, width: 1, depth: 2 };
expect("the framing leaves out grounds and far things", JSON.stringify(planFocusBoxes(people, [table, { x: 0, z: 0, width: 400, depth: 400 }, { x: 80, z: 0, width: 6, depth: 6 }])) === JSON.stringify([table]));
expect("a pixel of the board is measured from its camera", near(planPixel({ isOrthographicCamera: true, top: 6, bottom: -6, zoom: 1 }, { clientHeight: 240 }), 0.05) && planPixel(null, null) === 0);

const rotated = planContentBounds({ boxes: [{ x: 0, z: 0, yaw: Math.PI / 2, width: 10, depth: 2 }] });
expect("a turned prop's footprint turns its bounds", near(rotated.maxZ, 5) && near(rotated.maxX, 1), JSON.stringify(rotated));

const start = { x: 10, z: -4, zoom: 0.5 };
const under = floorAt(start, 0.3, -0.2, 1.4);
const panned = pannedPlanView(start, 40, -25, 300);
// 40 px right and 25 px up on a 300 px tall pane: the floor point moves with the pointer.
const after = floorAt(panned, 0.3 + (2 * 40) / (300 * 1.4), -0.2 - (2 * 25) / 300, 1.4);
expect("a pan keeps the floor point under the pointer", near(after.x, under.x, 1e-9) && near(after.z, under.z, 1e-9), JSON.stringify({ under, after }));

const zoomed = zoomedPlanView(start, 1.6, 0.5, -0.4, 1.4);
const kept2 = floorAt(zoomed, 0.5, -0.4, 1.4), before2 = floorAt(start, 0.5, -0.4, 1.4);
expect("a zoom keeps the floor point under the pointer", near(kept2.x, before2.x, 1e-9) && near(kept2.z, before2.z, 1e-9) && near(zoomed.zoom, 0.8), JSON.stringify({ zoomed, kept2, before2 }));
expect("zoom stops at 4x in", zoomedPlanView(start, 100, 0, 0, 1).zoom === 4);

// The tag's readout: as it always read down to 0.1, and never "0" for a view that holds a whole large floor.
const labels = [[2, "2"], [1.26, "1.26"], [0.25, "0.25"], [0.141, "0.14"], [0.1, "0.1"], [0.0511, "0.051"], [0.00413, "0.0041"]].map(([zoom, text]) => [planZoomLabel(zoom), text]);
expect("the zoom readout keeps two decimals and never reads 0", labels.every(([got, want]) => got === want), JSON.stringify(labels));
// A body's travel: sampled every few frames and at the last frame, so both ends of a long move are in the bounds.
const walked = travelPoints(["a", "gone"], 240, (id, frame) => (id === "a" ? { x: -150 + (300 * frame) / 239, z: 0 } : null));
const walkedBounds = planContentBounds({ points: walked });
expect("a body's travel reaches from its first frame to its last", walked.length === 41 && near(walkedBounds.minX, -150) && near(walkedBounds.maxX, 150), JSON.stringify({ count: walked.length, walkedBounds }));
const walkedView = openingPlanView(walkedBounds, 280 / 240, 1);
expect("a 300 m travel is framed whole", floorAt(walkedView, -1, 0, 280 / 240).x <= -150 && floorAt(walkedView, 1, 0, 280 / 240).x >= 150, JSON.stringify(walkedView));
// A view farther out than the old one: its content fits, so a zoom the wheel set wide stays as set.
expect("a wide kept zoom is kept for a small scene", openingPlanView(small, 1, 0.3).zoom === 0.3 && openingPlanView(small, 1, 0.3).x === 0);

if (failures) process.exit(1);
console.log("PASS plan navigation: a small scene framed close; a set zoom kept; 60 m and 200 m framed whole; widest view 99.2 m -> the whole floor; pan and zoom keep the point under the pointer");
