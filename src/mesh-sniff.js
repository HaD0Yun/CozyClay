// Mesh file sniffing from header bytes only, with no three.js import.
// The MCP process uses it to reject a non-model file before it builds a large
// data URL; scene-mesh.js uses the same helpers before it picks a loader.

const GLB_MAGIC = 0x46546c67;
const FBX_BINARY_MAGIC = "Kaydara FBX Binary  \0";
const FBX_VERSION_SCAN_BYTES = 65536;
const OBJ_SCAN_BYTES = 262144;
const MESH_MIME = Object.freeze({
	glb: "model/gltf-binary",
	obj: "model/obj",
	fbx: "model/fbx",
});

function decodeHead(bytes, limit) {
	const view = bytesAsUint8(bytes);
	if (!view || view.byteLength === 0) return "";
	const head = view.byteLength > limit ? view.subarray(0, limit) : view;
	return new TextDecoder("utf-8").decode(head);
}

export function bytesAsUint8(bytes) {
	if (bytes instanceof ArrayBuffer) return new Uint8Array(bytes);
	if (ArrayBuffer.isView(bytes)) return new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	return null;
}

export function dataViewOf(bytes) {
	if (bytes instanceof ArrayBuffer) return new DataView(bytes);
	if (ArrayBuffer.isView(bytes)) return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	return null;
}

export function isGlbMagic(bytes) {
	const view = dataViewOf(bytes);
	if (!view || view.byteLength < 4) return false;
	return view.getUint32(0, true) === GLB_MAGIC;
}

export function isFbxBinaryMagic(bytes) {
	const view = bytesAsUint8(bytes);
	if (!view || view.byteLength < FBX_BINARY_MAGIC.length) return false;
	for (let i = 0; i < FBX_BINARY_MAGIC.length; i++) {
		if (view[i] !== FBX_BINARY_MAGIC.charCodeAt(i)) return false;
	}
	return true;
}

export function readFbxVersion(bytes) {
	const text = decodeHead(bytes, FBX_VERSION_SCAN_BYTES);
	if (!text) return null;
	const match = /FBXVersion: (\d+)/.exec(text);
	if (!match) return null;
	const version = Number(match[1]);
	return Number.isFinite(version) ? version : null;
}

function looksLikeObj(bytes) {
	const text = decodeHead(bytes, OBJ_SCAN_BYTES);
	if (!text) return false;
	for (const raw of text.split(/\r?\n/)) {
		const line = raw.trim();
		if (!/^v\s/.test(line)) continue;
		const parts = line.split(/\s+/).slice(1, 4);
		if (parts.length === 3 && parts.every((part) => Number.isFinite(Number(part)))) return true;
	}
	return false;
}

export function classifyMeshBytes(bytes) {
	if (isGlbMagic(bytes)) return "glb";
	const version = readFbxVersion(bytes);
	if (isFbxBinaryMagic(bytes) || (version !== null && version >= 7000)) return "fbx";
	if (version !== null) return "fbx-old";
	if (looksLikeObj(bytes)) return "obj";
	return null;
}

export function meshMimeForKind(kind) {
	return Object.prototype.hasOwnProperty.call(MESH_MIME, kind) ? MESH_MIME[kind] : null;
}
