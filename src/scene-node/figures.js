import { Quaternion, Vector3 } from "three";
import { createIkState, ikEvaluate, ikSeedTargets } from "../motion/ik.js";
import { bakeIkDragKey } from "../motion/ik-drag.js";
import { decodeMotionKeys, encodeMotionKeys } from "../domains/motion/motion-intent-codec.js";
import { keepSolid } from "../pose-fade.js";
import { findFigures } from "./figure-joints.js";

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
	const states = new Map(), posed = new Map();
	function restore() {
		for (const [node, { position, quaternion }] of posed) { node.position.copy(position); node.quaternion.copy(quaternion); }
	}
	function layer(frame) {
		for (const { id, figure } of list) {
			const state = states.get(id);
			if (!state?.keys.size) continue;
			ikEvaluate(state.chains, state, frame, state.fkJoints, HELD);
			figure.updateMatrixWorld(true);
		}
	}
	return {
		list,
		before: restore,
		after(frame) {
			for (const { nodes } of list) for (const node of nodes) {
				let own = posed.get(node);
				if (!own) posed.set(node, own = { position: new Vector3(), quaternion: new Quaternion() });
				own.position.copy(node.position);
				own.quaternion.copy(node.quaternion);
			}
			layer(frame);
		},
		/** Put the keys of the document on, over the pose the code gave the frame on screen. */
		show(frame) { restore(); layer(frame); for (const { figure } of list) figure.updateMatrixWorld(true); },
		/** Where the code alone has every part of each body on the frame on screen, and what carries the body. */
		codePose: () => new Map(list.map(({ id, nodes, figure }) => {
			const parts = nodes.map(node => posed.get(node) ?? node);
			for (let up = figure; up; up = up.parent) if (!nodes.includes(up)) parts.push(up);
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
		solo: id => keepSolid(list.find(entry => entry.id === id).figure, [...bindings.values()].map(({ content }) => content)),
		/** The solver's state for one body with these keys. */
		state(id, rows = noKeys) {
			const { chains, fkJoints, figure, contactHeights, contactRadii } = list.find(entry => entry.id === id);
			const state = { ...createIkState(), chains, fkJoints, contactHeights, contactRadii, rig: figure, keys: decodeMotionKeys(rows),
				tracked: new Set(rows.flatMap(row => Object.keys(row.tracks))) };
			ikSeedTargets(chains, state);
			states.set(id, state);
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
	};
}
