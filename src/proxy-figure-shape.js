// The box person (box previs): one flat, tall, solid box per person, with no limbs, head or face. It carries where
// someone is, how big, and a posture; the video model fills in the body. Three fixed formats, in metres at scale 1:
// - stand: the box upright, as tall as a person (BOX_HEIGHT), as wide as the shoulders, as deep as the chest.
// - sit: a shorter box (BOX_SIT_HEIGHT, a seated person from the seat to the top of the head) resting on the seat.
// - lie: the standing box laid flat on its surface along the heading, its depth now its height.
// Shared by the drawing (proxy-figure-parts.js), the bounds (character-kind.js) and the measurement (box-person-path.js).
export const BOX_WIDTH = 0.5;
export const BOX_DEPTH = 0.22;
export const BOX_HEIGHT = 1.7;
export const BOX_SIT_HEIGHT = 0.9;

// Where a figure's pin is, per posture, in its own frame (+z is the way it faces, the saved rot or heading):
// - stand: under the middle of the box.
// - sit: the hips, under the middle of the box, on the seat.
// - lie: the feet, the box's end on its surface; the box runs BOX_HEIGHT ahead (+z) along the heading.
/** The box of a figure in `posture` in its own frame: { min: [x, y, z], max: [x, y, z] } in metres at scale 1. */
export function boxPersonBox(posture) {
	const w = BOX_WIDTH / 2, d = BOX_DEPTH / 2;
	if (posture === "lie") return { min: [-w, 0, 0], max: [w, BOX_DEPTH, BOX_HEIGHT] };
	return { min: [-w, 0, -d], max: [w, posture === "sit" ? BOX_SIT_HEIGHT : BOX_HEIGHT, d] };
}

// The hips: on a standing box they are the seated box's height below its top; a seated box sits on them; a lying box
// has them at half its depth. root-path.js eases this one point between postures.
/** How high a figure's hips are over its pin's y, in metres at scale 1. */
export function proxyHipLift(posture) {
	return posture === "sit" ? 0 : posture === "lie" ? BOX_DEPTH / 2 : BOX_HEIGHT - BOX_SIT_HEIGHT;
}
