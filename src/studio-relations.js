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
import { Vector3, withSessionCamera } from "./kernel/facts-kernel.js";
import { entityWorldBounds, projectSubject } from "./studio-agent-commands.js";
import { occlusionOf } from "./studio-geometry-facts.js";
import { isEffectivelyHidden } from "./object-hidden.js"; import { isEmptyObject } from "./kernel/doc-store.js";
import { focalMmToFov, SENSOR_FORMATS } from "./shot.js";
import { characterName } from "./character-name.js";

// MIN_SHARE: under this much of a box in the picture reads as out of it (a figure against the lens rounded to IN_FRAME 0.00).
const SUPPORT_M = 0.02, NEAR_M = 1, SIDE_MARGIN = 0.02, MIN_OCCLUDED = 0.1, MIN_SHARE = 0.005, ROWS = 40;
const r2 = v => Math.round(v * 100) / 100 + 0;
// A list past its 24 says how many it left out (inspect_studio entities with inView, or ids, reads every one).
const leftOut = (list, key) => (list.length > 24 ? { [key]: list.length - 24 } : {});
const corners = ({ min, max }) => [min.x, max.x].flatMap(x => [min.y, max.y].flatMap(y => [min.z, max.z].map(z => new Vector3(x, y, z))));
const overlapsXZ = (a, b) => a.min.x < b.max.x && b.min.x < a.max.x && a.min.z < b.max.z && b.min.z < a.max.z;
const gap = (a, b) => Math.hypot(...["x", "y", "z"].map(k => Math.max(0, a.min[k] - b.max[k], b.min[k] - a.max[k])));

/** Where a box lands in the picture: { share (0..1 of it inside), height (of the picture), x (-1..1 of its visible middle) }. */
function landing(box, camera, fov, aspect) {
	const { screenBounds: s, checks } = projectSubject(corners(box), camera, fov, aspect);
	if (checks.behindCamera) return { share: 0, height: 0, x: 0 };
	const span = (lo, hi) => Math.max(0, Math.min(hi, 1) - Math.max(lo, -1)), w = s.x.max - s.x.min, h = s.y.max - s.y.min;
	const share = w > 0 && h > 0 ? (span(s.x.min, s.x.max) * span(s.y.min, s.y.max)) / (w * h) : 0;
	return { share: share < MIN_SHARE ? 0 : Math.min(1, share), height: h / 2, x: (Math.max(s.x.min, -1) + Math.min(s.x.max, 1)) / 2 };
}

/** Every id the Studio camera as it stands sees any of at the playhead (the same measure as IN_FRAME, no bound), or null without a camera. */
export function inViewIds(state, ports) {
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-kernel.js)
	const sensor = state.filmback?.sensorId, aspect = state.filmback?.aspectRatio;
	if (!state.camera || !SENSOR_FORMATS[sensor] || !(aspect > 0)) return null;
	const fov = focalMmToFov(state.camera.focalMm, sensor, aspect), seen = new Set();
	for (const entity of [...state.characters, ...state.objects]) {
		if (isEffectivelyHidden(entity, state.objects, state.characters)) continue;
		const box = entityWorldBounds(entity, state, ports);
		if (box && landing(box, state.camera, fov, aspect).share > 0) seen.add(entity.id);
	}
	return seen;
}

/**
 * state: the scene as commands read it (objects, characters, frame, camera, filmback). ports: { bounds }. Answers { relations: [strings],
 * characters: [{ id, bounds }], entityIds (what a check can target), camera: { position, lookAt, focalMm, inFrame, outOfFrame } | null, truncated? }, most telling rows first.
 */
export function studioRelations(state, ports) {
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-kernel.js)
	const solid = o => !isEmptyObject(o) && !isEffectivelyHidden(o, state.objects, state.characters);
	const row = (entity, kind) => { const box = entityWorldBounds(entity, state, ports); return box ? { id: entity.id, label: `${kind === "character" ? characterName(entity) : entity.name || kind}#${entity.id}`, box, entity, kind } : null; };
	const characters = state.characters.filter(c => !isEffectivelyHidden(c, state.objects, state.characters)).map(c => row(c, "character")).filter(Boolean);
	const objects = state.objects.filter(solid).map(o => row(o, "object")).filter(Boolean), all = [...characters, ...objects];
	const occluded = [], framed = [], support = [], side = [], near = [];
	for (const a of all) {
		const under = all.filter(b => b !== a && b.kind === "object" && overlapsXZ(a.box, b.box) && Math.abs(a.box.min.y - b.box.max.y) <= SUPPORT_M).sort((p, q) => q.box.max.y - p.box.max.y)[0];
		if (under && a.box.min.y > SUPPORT_M) support.push(`${a.label} ON ${under.label}`);
	}
	const pairs = characters.flatMap(c => all.filter(o => o !== c).map(o => [o, c])), seen = new Set();
	for (const [a, b] of pairs) {
		const key = [a.id, b.id].sort().join("|");
		if (seen.has(key)) continue;
		seen.add(key);
		const d = gap(a.box, b.box);
		if (d < NEAR_M) near.push({ d, text: `${a.label} NEAR ${b.label} ${r2(d)}m` });
	}
	let camera = null;
	const sensor = state.filmback?.sensorId, aspect = state.filmback?.aspectRatio;
	if (state.camera && SENSOR_FORMATS[sensor] && aspect > 0) {
		const fov = focalMmToFov(state.camera.focalMm, sensor, aspect), eye = state.camera.position, land = new Map(all.map(a => [a.id, landing(a.box, state.camera, fov, aspect)]));
		const inFrame = all.filter(a => land.get(a.id).share > 0).map(a => a.id), outOfFrame = all.filter(a => land.get(a.id).share === 0).map(a => a.id);
		camera = { position: state.camera.position, lookAt: state.camera.lookAt, focalMm: state.camera.focalMm, inFrame: inFrame.slice(0, 24), outOfFrame: outOfFrame.slice(0, 24), ...leftOut(inFrame, "inFrameLeftOut"), ...leftOut(outOfFrame, "outOfFrameLeftOut") };
		for (const c of characters) {
			const at = land.get(c.id);
			framed.push(at.share > 0 ? `${c.label} IN_FRAME ${at.share.toFixed(2)} height ${at.height.toFixed(2)}` : `${c.label} OUT_OF_FRAME`);
			const occ = occlusionOf(c.entity, eye, state, ports, c.box), word = occ.hidden ? "OCCLUDED_BY" : "PARTLY_BEHIND";
			for (const { id, share } of occ.by) { const o = objects.find(row => row.id === id); if (o && share >= MIN_OCCLUDED) occluded.push({ n: share, text: `${c.label} ${word} ${o.label} ${Math.round(100 * share)}%` }); }
			if (at.share === 0) continue;
			for (const o of all) {
				const other = land.get(o.id);
				if (o === c || other.share === 0 || Math.abs(other.x - at.x) < SIDE_MARGIN) continue;
				side.push(`${o.label} ${other.x < at.x ? "LEFT_OF" : "RIGHT_OF"} ${c.label}`);
			}
		}
	}
	const relations = [...occluded.sort((a, b) => b.n - a.n).map(x => x.text), ...framed, ...support, ...near.sort((a, b) => a.d - b.d).map(x => x.text), ...side];
	return { relations: relations.slice(0, ROWS), ...(relations.length > ROWS ? { truncated: relations.length - ROWS } : {}), characters: characters.slice(0, 24).map(c => ({ id: c.id, bounds: c.box })), ...leftOut(characters, "charactersLeftOut"), entityIds: all.map(a => a.id), camera };
}
