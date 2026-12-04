// Capsule figure dimensions in metres, shared by the renderer
// (proxy-figure-parts.js) and the rig-free bounds (character-kind.js).
export const PROXY_BODY_RADIUS = 0.22;
export const PROXY_BODY_HEIGHT = 1.45;
export const PROXY_HEAD_RADIUS = 0.12;
// Head centre sits this far above the top of the body or torso.
export const PROXY_HEAD_LIFT = 0.13;
// Sit is an L: a vertical torso at the hip and one leg capsule on the floor
// reaching this far forward of the hip, along the way the figure faces (+z).
export const PROXY_SIT_TORSO_HEIGHT = 0.85;
export const PROXY_SIT_LEG_REACH = 0.55;
// The seated parts (the pin is the hips): torso and leg radius, how far the torso's axis sits behind the hips, where the
// knees are ahead of them, and the seat height over the floor above which the lower legs hang from the knees.
// Shared by the drawing (proxy-figure-parts.js) and the measurement (box-person-path.js).
export const PROXY_SIT_TORSO_RADIUS = 0.17;
export const PROXY_SIT_LEG_RADIUS = 0.1;
export const PROXY_SIT_BACK = -0.08;
export const PROXY_SIT_KNEE = PROXY_SIT_LEG_REACH - PROXY_SIT_LEG_RADIUS;
export const PROXY_SIT_HANG = 0.15;
// The hips are the lower end of the torso: on the standing body they are the seated torso's length below its top.
export const PROXY_HIP_HEIGHT = PROXY_BODY_HEIGHT - PROXY_SIT_TORSO_HEIGHT;

// Where a figure's pin is, per posture, in its own frame (+z is the way it faces, the saved rot or heading):
// - stand: the pin is under the feet; the hips are PROXY_HIP_HEIGHT above it.
// - sit: the pin is the hips, on the seat; the thighs run forward (+z) to the knees.
// - lie: the pin is the feet, on the surface it lies on, as every saved lying figure was placed. The figure lies on its
//   back with the body along its heading: the hips are PROXY_HIP_HEIGHT ahead (+z) and the top of the head the whole
//   height ahead. The body's axis is one body radius over the pin.
/** How high a figure's hips are over its pin's y, in metres at scale 1. */
export function proxyHipLift(posture) {
	return posture === "sit" ? 0 : posture === "lie" ? PROXY_BODY_RADIUS : PROXY_HIP_HEIGHT;
}
