// Contact between posed things, read from what the viewport draws instead of one box per record: how deep one body
// stands inside another (the placement check's overlap) and which drawn surface holds a body up (its support gap). The
// arithmetic is the kernel's (crate cc-measure page_facts.rs: contactBody, interpenetration, topIn; the solids
// themselves page_solid.rs); this file hands over the record as the viewport draws it on the frame and its world box.
import { solidOf } from './kernel/solid-kernel.js';
import { sceneObjectsAt } from './kernel/camera-kernel.js';
import { boxOf, factCall } from './kernel/facts-call.js';

const drawnCache = new WeakMap();
/** The record as the viewport draws it on state.frame (object-travel.js: a route, or a parent's route, places and turns it;
 * the timeline at 24 fps), with no route left on it; the record itself when nothing moves it, it is attached, or it is not
 * one of state.objects (a draft's copy). */
export function drawnOf(o, state) {
	if (o.attach || !state?.objects?.includes(o)) return o;
	let byFrame = drawnCache.get(state.objects);
	if (!byFrame) drawnCache.set(state.objects, (byFrame = new Map()));
	const key = `${state.frame ?? 0}/${state.frameCount}`;
	if (!byFrame.has(key)) {
		const list = sceneObjectsAt(state.objects, state.frame ?? 0, { frameCount: state.frameCount, fps: 24 });
		byFrame.set(key, list === state.objects ? null : new Map(list.map(r => [r.id, r])));
	}
	const at = byFrame.get(key)?.get(o.id);
	return at && at !== o ? { ...at, path: null } : o;
}

/** Where an object stands as a motion box ({ pos: base centre, R, half }: motion3/scene.js) with its solid (null: the box is
 * the shape). With state ({ objects, frame, frameCount }), a routed object (or one under a routed parent) is its drawn shape
 * where it is drawn on that frame; without it, and for a carried object, it is the world box worldBox() answers ({ min, max }
 * or null), with no solid. The body keeps (unlisted) what the kernel needs to ask it again: its record and world box. */
export function contactBody(o, worldBox, state = null) {
	if (state) o = drawnOf(o, state);
	const carried = Boolean(o.attach || o.path), world = carried ? boxOf(worldBox()) : null;
	const answer = factCall('measure.contactBox', { record: o, world });
	if (!answer) return null;
	const body = carried ? { box: answer.box } : { box: answer.box, solid: solidOf(o) };
	return Object.defineProperty(body, 'piece', { value: { record: o, world } });
}

/** The highest world height at which the body reaches into region ({ min, max } as [x, y, z], world axes), or null: its drawn
 * surface, else its box (a box reaches in when any of it lies inside the region's footprint and height). */
export function topIn(body, region) {
	if (!body?.piece) return null;
	return factCall('measure.topIn', { ...body.piece, box: body.box, region });
}

/** One side of interpenetration as the kernel reads it. */
const pieceOf = x => (!x ? null : 'body' in x ? (x.body?.piece ?? null) : { points: x.points ?? null, bones: x.bones ?? [], radii: x.radii ?? null });

/**
 * How deep two posed things stand inside each other, in metres: 0 when they only touch. a and b are { body } (contactBody)
 * for an object or { points, bones, radii } (posed bone points, [parent, child] pairs, drawn radii) for a character; null for
 * either, or a character without bone points, answers null (the caller's box overlap stands); two characters answer 1 when
 * they share space. boxA, boxB: their world boxes as { x: { min, max }, y, z }; only what lies where the two meet is read.
 */
export function interpenetration(a, b, boxA, boxB) {
	return factCall('measure.interpenetration', { a: pieceOf(a), b: pieceOf(b), boxA, boxB });
}
