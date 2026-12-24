import { Box3, Matrix4, Vector3 } from "three";

const MOVED = 0.01;

/** The node's middle in the frame of the object's record, as far as the module's own code places it. */
function placeIn(content, node, local, out) {
	const matrix = new Matrix4();
	for (let at = node; at; at = at === content ? null : at.parent) {
		at.updateMatrix();
		matrix.premultiply(at.matrix);
	}
	return out.copy(local).applyMatrix4(matrix);
}

/**
 * Where the module's code has the middle of each object, frame by frame. A camera that follows an object needs the whole
 * way at once, so the film is run through one time per object, when a shot first names it.
 */
export function codeMotion({ bindings, seek, frameCount, shownFrame, anchorOf }) {
	const tracks = new Map();
	function sample(id) {
		const { content } = bindings.get(id), root = content.children[0];
		const box = new Box3(), at = new Vector3(), inverse = new Matrix4();
		const middle = () => {
			root.updateWorldMatrix(true, true);
			return box.setFromObject(root).isEmpty() ? null
				: box.getCenter(at).applyMatrix4(inverse.copy(content.parent?.matrixWorld ?? inverse.identity()).invert()).toArray();
		};
		const back = shownFrame();
		seek(0);
		const start = middle(), joint = anchorOf(id), node = joint ?? root;
		// A swinging arm must not rock the picture: the object's own place carries its middle as it stands on the first frame.
		const local = joint || !start ? new Vector3() : new Vector3(...start).applyMatrix4(placeMatrix(content, root).invert());
		const carried = [], boxes = [];
		for (let frame = 0; frame < frameCount; frame++) {
			seek(frame);
			carried.push(placeIn(content, node, local, at).toArray());
			if (!joint) boxes.push(middle() ?? carried.at(-1));
		}
		seek(back);
		const moves = carried.some(p => Math.hypot(...p.map((v, i) => v - carried[0][i])) > MOVED);
		return joint || moves || !start ? carried : boxes;
	}
	function placeMatrix(content, root) {
		content.updateMatrix(); root.updateMatrix();
		return new Matrix4().multiplyMatrices(content.matrix, root.matrix);
	}
	/** frame => [x, y, z] from the object's record, or null for an object the module does not own. */
	return id => {
		if (!bindings.has(id)) return null;
		if (!tracks.has(id)) {
			// Code that fails on some frame says so where it is drawn; the camera then goes by the object's own place.
			try { tracks.set(id, sample(id)); } catch { tracks.set(id, null); }
		}
		const track = tracks.get(id);
		return track && (frame => track[Math.max(0, Math.min(track.length - 1, Math.round(frame)))]);
	};
}
