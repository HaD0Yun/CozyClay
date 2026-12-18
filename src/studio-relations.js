// What stands where, as text the agent reads before it edits: the compact relation list of inspect_studio scope "relations"
// and of the turn's context. Without it the observation is a list of coordinates, and support, occlusion and framing each take
// a separate verify call (#1030). Measured on the same world AABB proxies as the other checks, at the current frame; occlusion
// on the drawn shapes and the posed body, through the one function the framing check uses.
//   Lamp#cube-2 ON Table#cube-5                    its base within SUPPORT_M of the top, footprints overlapping
//   Hero#char-a OCCLUDED_BY Pillar#cube-3 60%      the framing check's answer (studio-geometry-facts.js occlusionOf): the
//                                                  character counts as hidden, and this prop hides this share of its body
//   Hero#char-a PARTLY_BEHIND Stairs#sculpt 20%    the same measure when the character still counts as seen
//   Hero#char-a IN_FRAME 1.00 height 0.42          share of its box inside the picture, and its height as a share of the picture
//   Hero#char-a OUT_OF_FRAME
//   Chair#cube-4 LEFT_OF Hero#char-a               in the picture, as the camera sees it
//   Chair#cube-4 NEAR Hero#char-a 0.35m            the gap between their boxes, under NEAR_M
import { aimOf, boxOf, factCall, withSessionCamera } from "./kernel/facts-call.js";
import { entityWorldBounds } from "./studio-agent-commands.js";
import { sightProps, sightSubject } from "./studio-geometry-facts.js";
import { isEffectivelyHidden } from "./object-hidden.js"; import { isEmptyObject } from "./kernel/doc-store.js";
import { focalMmToFov, SENSOR_FORMATS } from "./shot.js";
import { characterName } from "./character-name.js";

// The measures (support, near, in frame, left and right, occlusion) are the kernel's (crate cc-measure page_facts.rs,
// `relations` and `inView`, the port of this file's arithmetic); this file gathers the rows and their names.

/** The camera and lens the picture rows are read through, or null without a mounted camera and a known filmback. */
function lensOf(state) {
	const sensor = state.filmback?.sensorId, aspect = state.filmback?.aspectRatio;
	if (!state.camera || !SENSOR_FORMATS[sensor] || !(aspect > 0)) return null;
	return { camera: aimOf(state.camera), fov: focalMmToFov(state.camera.focalMm, sensor, aspect), aspect };
}

/** Every id the Studio camera as it stands sees any of at the playhead (the same measure as IN_FRAME, no bound), or null without a camera. */
export function inViewIds(state, ports) {
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-call.js)
	const lens = lensOf(state);
	if (!lens) return null;
	const rows = [...state.characters, ...state.objects].filter(entity => !isEffectivelyHidden(entity, state.objects, state.characters))
		.flatMap(entity => { const box = entityWorldBounds(entity, state, ports); return box ? [{ id: entity.id, box: boxOf(box) }] : []; });
	return new Set(factCall("measure.inView", { rows, ...lens }));
}

/**
 * state: the scene as commands read it (objects, characters, frame, camera, filmback). ports: { bounds }. Answers { relations: [strings],
 * characters: [{ id, bounds }], entityIds (what a check can target), camera: { position, lookAt, focalMm, inFrame, outOfFrame } | null, truncated? }, most telling rows first.
 */
export function studioRelations(state, ports) {
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-call.js)
	const solid = o => !isEmptyObject(o) && !isEffectivelyHidden(o, state.objects, state.characters);
	const row = (entity, kind) => {
		const box = entityWorldBounds(entity, state, ports);
		if (!box) return null;
		const label = `${kind === "character" ? characterName(entity) : entity.name || kind}#${entity.id}`;
		return { id: entity.id, label, kind, box: boxOf(box), ...(kind === "character" ? { posed: sightSubject(entity, state, ports, box).posed } : {}) };
	};
	const characters = state.characters.filter(c => !isEffectivelyHidden(c, state.objects, state.characters)).map(c => row(c, "character")).filter(Boolean);
	const objects = state.objects.filter(solid).map(o => row(o, "object")).filter(Boolean), lens = lensOf(state);
	return factCall("measure.relations", { rows: [...characters, ...objects], camera: lens ? { ...lens.camera, focalMm: state.camera.focalMm } : null, fov: lens?.fov, aspect: lens?.aspect, props: sightProps(state, ports) });
}
