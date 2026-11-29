/**
 * Tell which 3D model format a run of bytes holds, from its first bytes only.
 * Shared by the Studio import path and the MCP process, so it must stay free of
 * the renderer library and of anything Node or a browser does not both provide.
 */

const GLB_MAGIC = 0x46546c67;
const FBX_BINARY_SIGNATURE = "Kaydara FBX Binary  \0";
const FBX_VERSION_WINDOW = 65536;
const OBJ_WINDOW = 262144;
const FBX_VERSION_FIELD = /FBXVersion: (\d+)/;
const OBJ_VERTEX = /^v\s+(\S+)\s+(\S+)\s+(\S+)/;

// A frozen null-prototype table so inherited names like `toString` never match
// and callers cannot rewrite the mapping.
const MIME_BY_KIND = Object.freeze(Object.assign(Object.create(null), {
	glb: "model/gltf-binary",
	obj: "model/obj",
	fbx: "model/fbx",
}));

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
	return !!view && view.byteLength >= 4 && view.getUint32(0, true) === GLB_MAGIC;
}

export function isFbxBinaryMagic(bytes) {
	const view = bytesAsUint8(bytes);
	if (!view || view.byteLength < FBX_BINARY_SIGNATURE.length) return false;
	for (let i = 0; i < FBX_BINARY_SIGNATURE.length; i++) {
		if (view[i] !== FBX_BINARY_SIGNATURE.charCodeAt(i)) return false;
	}
	return true;
}

// Decoding only a leading window keeps a large file from being turned into text whole.
function leadingText(bytes, limit) {
	const view = bytesAsUint8(bytes);
	if (!view || view.byteLength === 0) return null;
	return new TextDecoder("utf-8").decode(view.subarray(0, Math.min(limit, view.byteLength)));
}

export function readFbxVersion(bytes) {
	const text = leadingText(bytes, FBX_VERSION_WINDOW);
	if (text === null) return null;
	const match = FBX_VERSION_FIELD.exec(text);
	if (!match) return null;
	const version = Number(match[1]);
	return Number.isFinite(version) ? version : null;
}

function looksLikeObj(bytes) {
	const text = leadingText(bytes, OBJ_WINDOW);
	if (text === null) return false;
	for (const line of text.split(/\r?\n/)) {
		const match = OBJ_VERTEX.exec(line.trim());
		if (match && match.slice(1, 4).every(field => Number.isFinite(Number(field)))) return true;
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
	if (typeof kind !== "string") return null;
	return MIME_BY_KIND[kind] ?? null;
}
