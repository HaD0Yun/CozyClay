/**
 * FBX bounds through the loader. Magic / version sniffing lives in
 * `mesh-sniff.js`, which stays three-free.
 *
 * GLB and OBJ boxes are read from their bytes without three. An FBX box
 * needs the loader and the world matrices of the parsed graph, so this file
 * is the three.js boundary for FBX meshes.
 */
import { Box3, Vector3 } from "three";
import { FBXLoader } from "three/examples/jsm/loaders/FBXLoader.js";

export function arrayBufferOf(bytes) {
	if (bytes instanceof ArrayBuffer) return bytes;
	if (ArrayBuffer.isView(bytes)) {
		// The loader needs a standalone buffer, not a view into a larger pool.
		const copy = new Uint8Array(bytes.byteLength);
		copy.set(new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
		return copy.buffer;
	}
	return null;
}

function parseFbxGroup(bytes) {
	const buffer = arrayBufferOf(bytes);
	if (!buffer || buffer.byteLength === 0) return null;
	return new FBXLoader().parse(buffer, "");
}

/**
 * World-space bounding box of an FBX file, or `null` when it has no
 * measurable geometry. Never throws, like `parseGlbBounds`.
 */
export function parseFbxBounds(bytes) {
	try {
		const group = parseFbxGroup(bytes);
		if (!group) return null;
		group.updateMatrixWorld(true);
		const box = new Box3().setFromObject(group);
		const size = box.getSize(new Vector3());
		if (!Number.isFinite(size.y) || size.y <= 0) return null;
		return {
			min: { x: box.min.x, y: box.min.y, z: box.min.z },
			max: { x: box.max.x, y: box.max.y, z: box.max.z },
		};
	} catch {
		return null;
	}
}
