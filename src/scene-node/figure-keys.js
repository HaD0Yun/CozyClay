import { decodeMotionKeys, encodeMotionKeys } from "../domains/motion/motion-intent-codec.js";
import { addRest, keyPose, moveKeys, removeKeys } from "../motion/fix-key-edits.js";
import { poseKeyFields } from "../pose-key-fields.js";

const noKeys = [];

/** What the document has for a body: its key rows and the keys merged into its movement. */
export function bodyRecord(objects, { owner, place }) {
	const object = objects.find(entry => entry.id === owner);
	return { rows: object?.poseKeys?.[place] ?? noKeys, merged: object?.poseMotion?.[place] };
}

/** The pose keys of the bodies a scene's code is made of. Every edit is one step to undo. */
export function createFigureKeys({ editor, source, frameCount }) {
	const find = id => source?.figures.list.find(figure => figure.id === id), last = frameCount - 1;
	const record = id => bodyRecord(editor.scene().objects, find(id));
	function write(id, rows, merged = record(id).merged) {
		const { owner, place } = find(id);
		editor.edit(row => ({ ...row, objects: row.objects.map(object => {
			if (object.id !== owner) return object;
			const { poseKeys, poseMotion, ...own } = object;
			return { ...own, ...poseKeyFields({ poseKeys: { ...poseKeys, [place]: rows }, poseMotion: { ...poseMotion, [place]: merged } }) };
		}) }));
	}
	function edit(id, change) {
		const keys = decodeMotionKeys(record(id).rows);
		if (change(keys) === false) return false;
		write(id, encodeMotionKeys(keys));
		return true;
	}
	return {
		find, record,
		key: (id, frame, tracks) => edit(id, keys => keyPose(keys, frame, decodeMotionKeys([{ frame, tracks }]).get(frame),
			{ last, eases: Boolean(record(id).merged) || source.bodyMotion.moves(id) })),
		// `part`: one part of the body, or null for all of it
		remove: (id, part, frame) => edit(id, keys => removeKeys(keys, part, frame)),
		move: (id, part, from, to, copy) => edit(id, keys => moveKeys(keys, part, from, to, { last, copy })),
		rest: (id, part, frame) => edit(id, keys => addRest(keys, part, frame)),
		merge(id, part) {
			const { rows, merged } = source.mergeKeys(id, record(id).rows, part);
			write(id, rows, merged);
		},
		clear: id => write(id, noKeys, null),
	};
}
