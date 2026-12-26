import { Euler, Quaternion, Vector3 } from "three";
import { createIkState, ikEvaluate, ikSeedTargets } from "../motion/ik.js";
import { bakeIkDragKey } from "../motion/ik-drag.js";
import { decodeMotionKeys, encodeMotionKeys } from "../domains/motion/motion-intent-codec.js";
import { keepSolid } from "../pose-fade.js";
import { findFigures } from "./figure-joints.js";
import { takeKeys } from "../motion/fix-key-edits.js";
import { applyMerged, changeOf, mergeChanges, namedJoints } from "./merged-motion.js";

// A key holds what the user changed, over the pose the code has on that frame. It stays on until the next key.
const HELD = Infinity;
const noKeys = [];

/** The way from an object to a body inside it, by name, so that it is found again after the module changes. */
function placeIn(root, node) {
	const names = [];
	for (let at = node; at && at !== root; at = at.parent) names.unshift(at.userData.cozyId || at.name || String(at.parent.children.indexOf(at)));
	return names.join("/") || "body";
}

/**
 * The people the module built out of joints. The code poses them on every frame; the user's keys go on top, inside the
 * same seek, so the view, the pictures and the exports all show them.
 */
export function createFigures(bindings) {
	const list = [];
	for (const [owner, { content, record }] of bindings) {
		const root = content.children[0], found = findFigures(root);
		for (const body of found) {
			const place = placeIn(root, body.figure);
			list.push({ ...body, owner, place, id: owner + "#" + place,
				name: found.length > 1 || body.figure !== root ? body.figure.userData.label || body.figure.name || record.name : record.name });
		}
	}
	for (const entry of list) entry.names = namedJoints(entry);
	// `raw` is the pose the code gave the frame, `posed` the same with what was merged into it: the ground the keys lie on.
	const states = new Map(), raw = new Map(), posed = new Map();
	// Keep one slot per joint instead of looking it up in a Map for every seek.
	// The maps remain the public-internal lookup used by codePose/tracks.
	const slots = [...new Set(list.flatMap(({ nodes }) => nodes))];
	const makeSlots = () => slots.map(node => ({ node, own: { position: new Vector3(), quaternion: new Quaternion(), rotation: new Euler() } }));
	const rawSlots = makeSlots(), posedSlots = makeSlots();
	const ready = new Set();
	const keep = (store, ownSlots) => {
		for (const { node, own } of ownSlots) {
			own.position.copy(node.position);
			own.quaternion.copy(node.quaternion);
			own.rotation.copy(node.rotation);
		}
		if (!ready.has(store)) {
			for (const { node, own } of ownSlots) store.set(node, own);
			ready.add(store);
		}
	};
	// By the angles (they set the quaternion too): code that sets only one of them must find the other two as it left them.
	const back = (store, ownSlots) => {
		if (!ready.has(store)) return;
		for (const { node, own } of ownSlots) { node.position.copy(own.position); node.rotation.copy(own.rotation); }
	};
	const restore = () => back(posed, posedSlots);
	let layeredFrame = null, layerVersion = 0, appliedVersion = -1;
	const invalidate = () => { layerVersion += 1; };
	function layer(frame) {
		for (const { id, names } of list) applyMerged(names, states.get(id)?.merged, frame);
		keep(posed, posedSlots);
		for (const { id, figure } of list) {
			const state = states.get(id);
			const updated = state?.keys.size ? ikEvaluate(state.chains, state, frame, state.fkJoints, HELD) : 0;
			if (!updated) figure.updateMatrixWorld(true);
		}
		layeredFrame = frame;
		appliedVersion = layerVersion;
	}
	return {
		list,
		// Contact batches only need a rebuild while keyed figure motion can move
		// one of their parents. Empty states stay on the static fast path.
		hasMotion: () => { for (const state of states.values()) if (state?.keys?.size || state?.merged) return true; return false; },
		before: () => back(raw, rawSlots),
		after(frame) { keep(raw, rawSlots); layer(frame); },
		/** Put what the document says on, over the pose the code gave the frame on screen. */
		show(frame) {
			if (layeredFrame === frame && appliedVersion === layerVersion) return;
			back(raw, rawSlots); layer(frame);
		},
		/** Where the code alone has every part of each body on the frame on screen, and what carries the body. */
		codePose: () => new Map(list.map(({ id, figure }) => {
			const parts = [];
			figure.traverse(node => parts.push(raw.get(node) ?? node));
			for (let up = figure.parent; up; up = up.parent) parts.push(up);
			return [id, parts.map(({ position, quaternion }) => ({ position: position.clone(), quaternion: quaternion.clone() }))];
		})),
		/** The bodies as they stand, also with a drag no key holds yet: the way back to that after a look at other frames. */
		hold() {
			const kept = list.flatMap(({ nodes }) => [...nodes].map(node => [node, node.position.clone(), node.quaternion.clone()]));
			return () => {
				for (const [node, position, quaternion] of kept) { node.position.copy(position); node.quaternion.copy(quaternion); }
				for (const { figure } of list) figure.updateMatrixWorld(true);
			};
		},
		/** While a body is posed the rest of the scene is see-through, also what stands in the same object. */
		solo: (id, copies) => keepSolid(list.find(entry => entry.id === id).figure, [...copies, ...[...bindings.values()].map(({ content }) => content)]),
		/** The solver's state for one body with these keys. */
		state(id, rows = noKeys, merged) {
			const { chains, fkJoints, figure, contactHeights, contactRadii } = list.find(entry => entry.id === id);
			const state = { ...createIkState(), chains, fkJoints, contactHeights, contactRadii, rig: figure, merged, keys: decodeMotionKeys(rows),
				tracked: new Set(rows.flatMap(row => Object.keys(row.tracks))) };
			ikSeedTargets(chains, state);
			states.set(id, state);
			invalidate();
			return state;
		},
		/** The parts `ids` as they stand now, as the tracks of a key at `frame`; every part of the body without ids. */
		tracks(id, frame, ids) {
			const { chains, fkJoints } = list.find(entry => entry.id === id);
			const entry = bakeIkDragKey(chains, fkJoints, frame, ids ?? [...chains.keys(), ...fkJoints.keys()], restore);
			// A part that only moved still says how it is turned, so that the way to a key that turns it is smooth.
			for (const [part, key] of entry ?? []) if (!key.q) {
				const { bone } = fkJoints.get(part);
				Object.assign(key, { q: [bone.quaternion.clone()], baseQ: [posed.get(bone).quaternion.clone()] });
			}
			return entry ? encodeMotionKeys(new Map([[frame, entry]]))[0].tracks : null;
		},
		/** The keys `rows` of a body, for one part of it (null: all), merged into its movement: { rows, merged }, what is left
		 * of the keys and the movement's changes with them in. `look(frame)` puts a frame on the scene. */
		merge(id, rows, part, last, look) {
			const { names, nodes } = list.find(entry => entry.id === id), before = states.get(id), changes = {};
			const { taken, left, start, end } = takeKeys(decodeMotionKeys(rows), part, last);
			states.set(id, { ...before, keys: taken, tracked: new Set([...taken.values()].flatMap(entry => [...entry.keys()])) });
			invalidate();
			try {
				for (let frame = start; frame <= end; frame++) {
					look(frame);
					this.show(frame);
					for (const node of nodes) (changes[names.get(node)] ??= []).push(changeOf(node, raw.get(node)));
				}
			} finally { states.set(id, before); invalidate(); }
			return { rows: encodeMotionKeys(left), merged: mergeChanges(before.merged, start, changes) };
		},
	};
}
