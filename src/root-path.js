import { isProxyFigure } from "./scenes.js";
import { samplePlacement } from "./motion/placement-keys.js";
import { proxyHipLift } from "./proxy-figure-shape.js";

// How long a change a pin asks for takes, in seconds: a turn to the pin's heading and a change of posture or height
// are spread over this much time before the pin's frame (never starting before the pin before it).
export const PIN_TRANSITION_SECONDS = 0.5;

const smooth = u => (u <= 0 ? 0 : u >= 1 ? 1 : u * u * (3 - 2 * u));
// From one heading to another the short way round, in degrees; the end heading itself at u = 1.
const turn = (from, to, u) => (u >= 1 ? to : u <= 0 ? from : from + ((((to - from) % 360) + 540) % 360 - 180) * u);

/**
 * The state a leg (`from` to `to`, both resolved pins) draws at `frame`, one rule for every posture and every pin:
 * - x and z travel in a straight line at an even speed over the whole leg, as before.
 * - heading: on a leg that moves the figure faces the way it travels; it turns from the heading it had at `from` into
 *   that direction over the leg's first transition span, and from it to `to`'s heading over the last one (each at most
 *   half the leg). On a leg that stays in place it turns from `from`'s heading to `to`'s over the last span.
 * - posture and height: a leg that moves and keeps its posture carries its height along with x and z (steps, a ramp).
 *   Otherwise the hips' height (proxy-figure-shape.js proxyHipLift: the one body point every posture shares) eases from
 *   `from`'s to `to`'s over the last span, and the drawn shape switches from `from`'s posture to `to`'s at the span's
 *   midpoint (the capsule figure's postures are separate shapes and cannot blend). y is then the pin height that puts
 *   the hips there in the posture drawn.
 */
function sampleLeg(from, to, frame, { fps, scale }) {
	const frames = to.frame - from.frame;
	const moving = Boolean(to.x - from.x || to.z - from.z);
	const weight = frames > 0 ? Math.min(1, Math.max(0, (frame - from.frame) / frames)) : 1;
	const span = Math.min(PIN_TRANSITION_SECONDS * fps, Math.max(0, frames));
	const left = to.frame - frame, since = frame - from.frame;
	let heading;
	if (moving) {
		const turnSpan = Math.min(span, frames / 2);
		heading = turnSpan > 0 && left < turnSpan
			? turn(to.travel, to.heading, smooth(1 - left / turnSpan))
			: turn(from.heading, to.travel, turnSpan > 0 ? smooth(since / turnSpan) : 1);
	} else heading = turn(from.heading, to.heading, span > 0 ? smooth(1 - left / span) : 1);
	let posture, y;
	if (moving && to.posture === from.posture) {
		posture = to.posture;
		y = from.y + (to.y - from.y) * weight;
	} else {
		const u = span > 0 ? Math.min(1, Math.max(0, 1 - left / span)) : 1;
		posture = u >= 0.5 ? to.posture : from.posture;
		const hips = a => a.y + proxyHipLift(a.posture) * scale;
		y = hips(from) + (hips(to) - hips(from)) * smooth(u) - proxyHipLift(posture) * scale;
	}
	return { x: from.x + (to.x - from.x) * weight, z: from.z + (to.z - from.z) * weight, heading, posture, y };
}

// Frame-addressed scene placement. No renderer or waypoint authoring state.
// A pin is { frame, x, z, heading?, posture?, y? }: what the figure is at that frame. A pin without a heading faces the
// way it arrives; without a posture or a height it keeps the one before. In between, sampleLeg.
export function sampleRootPath(character, frame, { fps = 24 } = {}) {
	const waypoints = character.layer?.waypoints ?? [];
	if (!waypoints.length) return null;
	const scale = Number.isFinite(character.scale) && character.scale > 0 ? character.scale : 1;
	const start = { frame: 0, x: character.x, z: character.z, heading: Number.isFinite(character.rot) ? character.rot : 0,
		posture: character.posture === "sit" || character.posture === "lie" ? character.posture : "stand",
		y: Number.isFinite(character.y) ? character.y : 0 };
	const state = ({ x, z, heading, posture, y }) => ({ x, z, heading, posture, y });
	if (frame <= 0) return state(start);
	let previous = start;
	for (const pin of waypoints) {
		const dx = pin.x - previous.x, dz = pin.z - previous.z;
		const travel = dx || dz ? Math.atan2(dx, dz) * 180 / Math.PI : previous.heading;
		const resolved = {
			frame: pin.frame, x: pin.x, z: pin.z, travel,
			heading: Number.isFinite(pin.heading) ? pin.heading : travel,
			// A pin's posture (box previs: stand, sit, lie) and height hold from its frame on; a pin without them keeps the one before.
			posture: pin.posture === "stand" || pin.posture === "sit" || pin.posture === "lie" ? pin.posture : previous.posture,
			y: Number.isFinite(pin.y) ? pin.y : previous.y,
		};
		if (frame <= pin.frame) return sampleLeg(previous, resolved, frame, { fps, scale });
		previous = resolved;
	}
	return state(previous);
}

// takeRoot is an already sampled world-space { x, z, rot? } supplied by the
// take owner.
export function resolveCharacterPlacement(character, frame, { takeRoot = null } = {}) {
	const base = { x: character.x, ...(Number.isFinite(character.y) ? { y: character.y } : {}), z: character.z, rot: character.rot, posture: character.posture, pose: character.pose };
	if (takeRoot) return { ...base, ...takeRoot };
	const root = sampleRootPath(character, frame);
	if (root) return { ...base, x: root.x, z: root.z, rot: root.heading, posture: root.posture, y: root.y };
	return base;
}

// Rendering and export share the same placement policy. A rigged character's
// authored waypoints belong to its take, not its world transform; only proxy
// figures use the root-path sampler without a take.
export function placementAt(character, frame, { takeRoot = null } = {}) {
	if (takeRoot) return resolveCharacterPlacement(character, frame, { takeRoot });
	// Pose-mode placement keys (motion/placement-keys.js) move a character without a take between its keyed spots.
	const keyed = samplePlacement(character.placementKeys, frame);
	if (keyed) return { ...character, ...keyed };
	if (isProxyFigure(character)) return resolveCharacterPlacement(character, frame);
	return character;
}
