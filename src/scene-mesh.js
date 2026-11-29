// Mesh props: measure GLB, OBJ and FBX bytes and import one file as an asset.
//
// Nothing here draws. A dropped or picked model becomes a storable asset record
// plus a fitted standing size in metres. GLB and OBJ measuring stays free of
// three.js: the GLB box comes from the accessors in the JSON chunk and the OBJ
// box from the `v` rows of the text. FBX bounds go through scene-fbx.js.
import {
	ASSET_MAX_SOURCE_BYTES,
	imageFilesFrom,
	meshIdForBytes,
	normalizeAsset,
} from "./scene-assets.js";
import { bytesAsUint8, dataViewOf, isFbxBinaryMagic, isGlbMagic, readFbxVersion } from "./mesh-sniff.js";
import { parseFbxBounds } from "./scene-fbx.js";

export { isFbxBinaryMagic, isGlbMagic, readFbxVersion } from "./mesh-sniff.js";
export { parseFbxBounds } from "./scene-fbx.js";

/** The shortest a mesh prop may stand, in metres. */
export const MESH_HEIGHT_MIN = 0.05;
/** The tallest a mesh prop may stand before import rescales it, in metres. */
export const MESH_HEIGHT_MAX = 10;
/** The height a mesh outside the range above is fitted to, in metres. */
export const MESH_DEFAULT_HEIGHT = 1;

const GLB_MAGIC = 0x46546c67;
const GLB_CHUNK_JSON = 0x4e4f534a;

/** The parsed JSON chunk of a GLB, or null. Never throws. */
function readGlbJson(bytes) {
	const view = dataViewOf(bytes);
	if (!view || view.byteLength < 12) return null;
	if (view.getUint32(0, true) !== GLB_MAGIC) return null;
	let offset = 12;
	while (offset + 8 <= view.byteLength) {
		const length = view.getUint32(offset, true);
		const type = view.getUint32(offset + 4, true);
		const start = offset + 8;
		if (start + length > view.byteLength) return null;
		if (type === GLB_CHUNK_JSON) {
			let end = start + length;
			while (end > start && view.getUint8(end - 1) === 0) end -= 1;
			const chunk = new Uint8Array(view.buffer, view.byteOffset + start, end - start);
			try {
				return JSON.parse(new TextDecoder().decode(chunk));
			} catch {
				return null;
			}
		}
		offset = start + length;
	}
	return null;
}

function isFiniteTriple(value) {
	return Array.isArray(value) && value.length === 3 && value.every((n) => typeof n === "number" && Number.isFinite(n));
}

function emptyBounds() {
	return {
		min: { x: Infinity, y: Infinity, z: Infinity },
		max: { x: -Infinity, y: -Infinity, z: -Infinity },
	};
}

function growBounds(bounds, x, y, z) {
	bounds.min.x = Math.min(bounds.min.x, x);
	bounds.min.y = Math.min(bounds.min.y, y);
	bounds.min.z = Math.min(bounds.min.z, z);
	bounds.max.x = Math.max(bounds.max.x, x);
	bounds.max.y = Math.max(bounds.max.y, y);
	bounds.max.z = Math.max(bounds.max.z, z);
}

/** The union of the declared POSITION boxes of a GLB's mesh primitives, or null. */
export function parseGlbBounds(bytes) {
	const json = readGlbJson(bytes);
	if (!json || typeof json !== "object") return null;
	const accessors = Array.isArray(json.accessors) ? json.accessors : [];
	const meshes = Array.isArray(json.meshes) ? json.meshes : [];
	const seen = new Set();
	const bounds = emptyBounds();
	let counted = 0;
	for (const mesh of meshes) {
		const primitives = Array.isArray(mesh?.primitives) ? mesh.primitives : [];
		for (const primitive of primitives) {
			const index = primitive?.attributes?.POSITION;
			if (!Number.isInteger(index) || seen.has(index)) continue;
			seen.add(index);
			const accessor = accessors[index];
			if (!isFiniteTriple(accessor?.min) || !isFiniteTriple(accessor?.max)) continue;
			growBounds(bounds, accessor.min[0], accessor.min[1], accessor.min[2]);
			growBounds(bounds, accessor.max[0], accessor.max[1], accessor.max[2]);
			counted += 1;
		}
	}
	return counted ? bounds : null;
}

const COMPRESSED_GLB_EXTENSIONS = new Set(["KHR_draco_mesh_compression", "EXT_meshopt_compression"]);

/** Every extension name a GLB JSON declares, at the top level or on a primitive. */
function glbExtensionNames(json) {
	const names = new Set();
	if (!json || typeof json !== "object") return names;
	for (const list of [json.extensionsUsed, json.extensionsRequired]) {
		if (!Array.isArray(list)) continue;
		for (const name of list) if (typeof name === "string") names.add(name);
	}
	const meshes = Array.isArray(json.meshes) ? json.meshes : [];
	for (const mesh of meshes) {
		const primitives = Array.isArray(mesh?.primitives) ? mesh.primitives : [];
		for (const primitive of primitives) {
			const extensions = primitive?.extensions;
			if (extensions && typeof extensions === "object") for (const name of Object.keys(extensions)) names.add(name);
		}
	}
	return names;
}

/** Refuse compression that our three.js loader cannot decode. */
export function compressedGlbReason(bytes) {
	const json = readGlbJson(bytes);
	if (!json) return null;
	for (const name of glbExtensionNames(json)) {
		if (!COMPRESSED_GLB_EXTENSIONS.has(name) && /compression|basisu/i.test(name)) return `That model uses unsupported compression — export it uncompressed (${name})`;
	}
	return null;
}

/** OBJ bytes as UTF-8 text without a byte-order mark; "" for unusable input. */
export function decodeObjText(bytes) {
	const view = bytesAsUint8(bytes);
	if (!view || !view.byteLength) return "";
	const text = new TextDecoder("utf-8").decode(view);
	return text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
}

/** The box around every `v` row of an OBJ text, or null. Never throws. */
export function parseObjBounds(bytes) {
	const text = decodeObjText(bytes);
	if (!text) return null;
	const bounds = emptyBounds();
	let counted = 0;
	for (const raw of text.split(/\r?\n/)) {
		const tokens = raw.trim().split(/[ \t]+/);
		if (tokens[0] !== "v" || tokens.length < 4) continue;
		const x = Number(tokens[1]);
		const y = Number(tokens[2]);
		const z = Number(tokens[3]);
		if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) continue;
		growBounds(bounds, x, y, z);
		counted += 1;
	}
	return counted ? bounds : null;
}

/** The file-unit box of a stored mesh asset, by its type; null for anything else. */
export function meshBoundsFromAsset(record) {
	if (!record) return null;
	const type = String(record.type ?? "").toLowerCase();
	if (type === "model/obj") return parseObjBounds(record.bytes);
	if (type === "model/fbx") return parseFbxBounds(record.bytes);
	if (type === "model/gltf-binary") return parseGlbBounds(record.bytes);
	return null;
}

/**
 * The standing size of a box. A height inside the allowed range is kept as it
 * is (file units read as metres); anything else is scaled so it stands
 * MESH_DEFAULT_HEIGHT tall, width and depth by the same factor.
 */
export function fitMeshBounds({ min, max } = {}) {
	const width = Number(max?.x) - Number(min?.x);
	const height = Number(max?.y) - Number(min?.y);
	const depth = Number(max?.z) - Number(min?.z);
	if (!Number.isFinite(height) || !(height > 0)) return null;
	const fitScale = height >= MESH_HEIGHT_MIN && height <= MESH_HEIGHT_MAX ? 1 : MESH_DEFAULT_HEIGHT / height;
	const fitted = { width: width * fitScale, height: height * fitScale, depth: depth * fitScale };
	return { ...fitted, fitScale, footprint: { width: fitted.width, depth: fitted.depth } };
}

function fileType(file) {
	return String(file?.type ?? "").toLowerCase();
}

function fileName(file) {
	return String(file?.name ?? "").toLowerCase();
}

function isGlbFile(file) {
	if (!file) return false;
	const type = fileType(file);
	if (type === "model/gltf-binary" || type === "application/gltf-binary") return true;
	return (type === "" || type === "application/octet-stream") && fileName(file).endsWith(".glb");
}

const OBJ_LOOSE_TYPES = ["", "text/plain", "application/octet-stream", "text/x-obj", "application/object"];
const FBX_LOOSE_TYPES = ["", "text/plain", "application/octet-stream"];

function isObjFile(file) {
	if (!file) return false;
	const type = fileType(file);
	if (type === "model/obj") return true;
	return fileName(file).endsWith(".obj") && OBJ_LOOSE_TYPES.includes(type);
}

function isFbxFile(file) {
	if (!file) return false;
	const type = fileType(file);
	if (type === "model/fbx") return true;
	return fileName(file).endsWith(".fbx") && FBX_LOOSE_TYPES.includes(type);
}

function isMeshFile(file) {
	return isGlbFile(file) || isObjFile(file) || isFbxFile(file);
}

/** The GLB, OBJ and FBX files of a drop, in drop order. */
export function meshFilesFrom(transfer) {
	return Array.from(transfer?.files ?? []).filter(isMeshFile);
}

/** Sort dropped files into meshes, pictures and the rest; each file lands in one list. */
export function splitDroppedFiles(filesOrTransfer) {
	const result = { images: [], meshes: [], rejected: [] };
	if (!filesOrTransfer) return result;
	let files;
	if (Array.isArray(filesOrTransfer)) files = filesOrTransfer;
	else if (filesOrTransfer.files !== undefined) files = Array.from(filesOrTransfer.files ?? []);
	else if (typeof filesOrTransfer.length === "number") files = Array.from(filesOrTransfer);
	else files = [];
	for (const file of files) {
		if (meshFilesFrom({ files: [file] }).length) result.meshes.push(file);
		else if (imageFilesFrom({ files: [file] }).length) result.images.push(file);
		else result.rejected.push(file);
	}
	return result;
}

function fittedOrThrow(bounds) {
	const fitted = bounds ? fitMeshBounds(bounds) : null;
	if (!fitted) throw new Error("That model has no measurable geometry");
	return fitted;
}

async function preparedImport(file, subtle, type, bytes, fitted) {
	const name = typeof file.name === "string" ? file.name : "";
	const id = await meshIdForBytes(bytes, subtle);
	const asset = normalizeAsset({ id, type, bytes, name });
	if (!asset) throw new Error("That model could not be prepared for the set");
	return { asset, height: fitted.height, footprint: fitted.footprint };
}

function fbxImportError(error) {
	const message = String(error?.message ?? error ?? "");
	if (/too old to import|no measurable geometry|not an FBX/i.test(message)) return error instanceof Error ? error : new Error(message);
	if (/version not supported|FileVersion/i.test(message)) return new Error("That FBX file is too old to import");
	return new Error("That file is not an FBX model");
}

/**
 * Read one dropped or picked model file into an asset record and its fitted
 * standing size. Every failure throws an Error whose message fits a toast.
 */
export async function importMeshFile(file, subtle = globalThis.crypto?.subtle) {
	if (!file || typeof file.arrayBuffer !== "function") throw new Error("importMeshFile needs a File or Blob");
	if (Number(file.size) > ASSET_MAX_SOURCE_BYTES) {
		throw new Error(`That model is too large to import — larger than ${Math.round(ASSET_MAX_SOURCE_BYTES / (1024 * 1024))} MB`);
	}
	const bytes = await file.arrayBuffer();
	const name = fileName(file);
	const namedGlb = isGlbFile(file) || name.endsWith(".glb");
	const namedFbx = isFbxFile(file) || name.endsWith(".fbx");
	const namedObj = isObjFile(file) || name.endsWith(".obj");

	if (isGlbMagic(bytes)) {
		const reason = compressedGlbReason(bytes);
		if (reason) throw new Error(reason);
		const fitted = fittedOrThrow(parseGlbBounds(bytes));
		return preparedImport(file, subtle, "model/gltf-binary", bytes, fitted);
	}
	if (namedGlb) throw new Error("That file is not a GLB model");

	const fbxVersion = readFbxVersion(bytes);
	if (isFbxBinaryMagic(bytes) || (fbxVersion !== null && fbxVersion >= 7000)) {
		try {
			const fitted = fittedOrThrow(parseFbxBounds(bytes));
			return await preparedImport(file, subtle, "model/fbx", bytes, fitted);
		} catch (error) {
			throw fbxImportError(error);
		}
	}
	if (fbxVersion !== null) throw new Error("That FBX file is too old to import");
	if (namedFbx) throw new Error("That file is not an FBX model");

	const bounds = parseObjBounds(bytes);
	if (!bounds) throw new Error(namedObj ? "That file is not an OBJ model" : "That file is not a 3D model");
	const fitted = fittedOrThrow(bounds);
	return preparedImport(file, subtle, "model/obj", bytes, fitted);
}
