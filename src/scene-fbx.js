// FBX model files meet three.js here and nowhere else: the world-space box of
// a file, and the standalone byte buffer the GLTF and FBX loaders both want.
// Recognising FBX bytes (magic, version) is mesh-sniff.js's job, not this file's.
import { Box3 } from "three";
import { FBXLoader } from "three/examples/jsm/loaders/FBXLoader.js";

// Loaders read from offset 0 to the end of the buffer, so a view into a larger
// pool must be copied out or the loader would see its neighbours' bytes too.
export function arrayBufferOf(bytes) {
	if (bytes instanceof ArrayBuffer) return bytes;
	if (ArrayBuffer.isView(bytes)) return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
	return null;
}

function plainPoint(vector) {
	return { x: vector.x, y: vector.y, z: vector.z };
}

// The box of everything in the file after the scene graph's own transforms.
// Null, never a throw, for bytes the loader refuses or a model with no height,
// so a caller can treat "cannot measure" as one case.
export function parseFbxBounds(bytes) {
	const buffer = arrayBufferOf(bytes);
	if (!buffer || buffer.byteLength === 0) return null;
	let root;
	try {
		root = new FBXLoader().parse(buffer, "");
	} catch {
		return null;
	}
	if (!root) return null;
	root.updateMatrixWorld(true);
	const box = new Box3().setFromObject(root);
	const height = box.max.y - box.min.y;
	if (!Number.isFinite(height) || height <= 0) return null;
	return { min: plainPoint(box.min), max: plainPoint(box.max) };
}
