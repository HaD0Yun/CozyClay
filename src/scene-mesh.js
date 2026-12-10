// Imported mesh props: a dropped or picked GLB, OBJ or FBX becomes a stored
// asset record plus a standing size in metres. Nothing here draws.
//
// GLB and OBJ boxes are read straight from the bytes so this file measures
// them in plain Node; an FBX box is read by the kernel's FBX reader
// (kernel/model-file-kernel.js).
// The content of a file decides its format, never its name or type: a model
// saved with the wrong extension still imports, and a renamed picture does not.
import { ASSET_MAX_SOURCE_BYTES, imageFilesFrom, meshIdForBytes, normalizeAsset } from "./scene-assets.js";
import { bytesAsUint8, dataViewOf, isFbxBinaryMagic, isGlbMagic, readFbxVersion } from "./mesh-sniff.js";
import { modelBounds } from "./kernel/model-file-kernel.js";

export { isGlbMagic, isFbxBinaryMagic, readFbxVersion };

/** The shortest standing height (metres) taken as is. */
export const MESH_HEIGHT_MIN = 0.05;
/** The tallest standing height (metres) taken as is. */
export const MESH_HEIGHT_MAX = 10;
/** The height a model outside that range is scaled to. */
export const MESH_DEFAULT_HEIGHT = 1;

const GLB_HEADER_BYTES = 12;
const GLB_CHUNK_HEADER_BYTES = 8;
// "JSON" read as a little-endian uint32.
const GLB_CHUNK_JSON = 0x4e4f534a;
const OLDEST_FBX_VERSION = 7000;
// Decoded by the stage's loaders, so a box declared on them is honest.
const SUPPORTED_COMPRESSION = new Set(["KHR_draco_mesh_compression", "EXT_meshopt_compression"]);

const TYPE_GLB = "model/gltf-binary";
const TYPE_OBJ = "model/obj";
const TYPE_FBX = "model/fbx";

const MESSAGE = Object.freeze({
	noFile: "No model file was given.",
	tooLarge: `That model is too large to import — larger than ${Math.round(ASSET_MAX_SOURCE_BYTES / (1024 * 1024))} MB.`,
	notGlb: "That file is not a GLB model.",
	notObj: "That file is not an OBJ model.",
	notFbx: "That file is not an FBX model.",
	fbxTooOld: "That FBX file is too old to import.",
	notModel: "That file is not a 3D model.",
	noGeometry: "That model has no measurable geometry.",
	notStored: "That model could not be prepared for storage.",
});

// A file counts as a model by its MIME type alone, or by its extension when
// the browser gave a type that says nothing (empty, generic binary or text).
const MESH_FILE_RULES = [
	{ kind: "glb", extension: ".glb", types: ["model/gltf-binary", "application/gltf-binary"], vagueTypes: ["", "application/octet-stream"] },
	{
		kind: "obj",
		extension: ".obj",
		types: ["model/obj"],
		vagueTypes: ["", "text/plain", "application/octet-stream", "text/x-obj", "application/object"],
	},
	{ kind: "fbx", extension: ".fbx", types: ["model/fbx"], vagueTypes: ["", "text/plain", "application/octet-stream"] },
];

function lowerString(value) {
	return typeof value === "string" ? value.toLowerCase() : "";
}

function meshKindOfFile(file) {
	if (!file) return null;
	const type = lowerString(file.type);
	const name = lowerString(file.name);
	for (const rule of MESH_FILE_RULES) {
		if (rule.types.includes(type)) return rule.kind;
		if (name.endsWith(rule.extension) && rule.vagueTypes.includes(type)) return rule.kind;
	}
	return null;
}

// Whether the user meant `kind`: used only to word a refusal.
function fileClaims(file, kind) {
	const rule = MESH_FILE_RULES.find((entry) => entry.kind === kind);
	return meshKindOfFile(file) === kind || lowerString(file?.name).endsWith(rule.extension);
}

// ---- bounds -----------------------------------------------------------------

function createBoxGrower() {
	const min = [Infinity, Infinity, Infinity];
	const max = [-Infinity, -Infinity, -Infinity];
	let count = 0;
	return {
		add(low, high) {
			for (let axis = 0; axis < 3; axis++) {
				min[axis] = Math.min(min[axis], low[axis]);
				max[axis] = Math.max(max[axis], high[axis]);
			}
			count += 1;
		},
		result() {
			if (!count) return null;
			return { min: { x: min[0], y: min[1], z: min[2] }, max: { x: max[0], y: max[1], z: max[2] } };
		},
	};
}

function isPoint(value) {
	return Array.isArray(value) && value.length === 3 && value.every((n) => typeof n === "number" && Number.isFinite(n));
}

function listOf(value) {
	return Array.isArray(value) ? value : [];
}

function primitivesOf(json) {
	return listOf(json.meshes).flatMap((mesh) => listOf(mesh?.primitives)).filter((primitive) => primitive && typeof primitive === "object");
}

// The parsed JSON chunk of a GLB, or null for anything else.
function readGlbJson(bytes) {
	try {
		if (!isGlbMagic(bytes)) return null;
		const view = dataViewOf(bytes);
		let offset = GLB_HEADER_BYTES;
		while (offset + GLB_CHUNK_HEADER_BYTES <= view.byteLength) {
			const length = view.getUint32(offset, true);
			const type = view.getUint32(offset + 4, true);
			const start = offset + GLB_CHUNK_HEADER_BYTES;
			if (start + length > view.byteLength) return null;
			if (type === GLB_CHUNK_JSON) {
				const chunk = new Uint8Array(view.buffer, view.byteOffset + start, length);
				// Exporters pad the chunk to four bytes with spaces or, wrongly, with NULs.
				const json = JSON.parse(new TextDecoder("utf-8").decode(chunk).replace(/[\s\0]+$/, ""));
				return json && typeof json === "object" ? json : null;
			}
			offset = start + length;
		}
		return null;
	} catch {
		return null;
	}
}

/**
 * Box of a GLB from the declared min / max of its POSITION accessors. No vertex
 * data is read, so Draco and meshopt files measure without being decoded.
 */
export function parseGlbBounds(bytes) {
	const json = readGlbJson(bytes);
	if (!json) return null;
	const accessors = listOf(json.accessors);
	const seen = new Set();
	const box = createBoxGrower();
	for (const primitive of primitivesOf(json)) {
		const index = primitive.attributes?.POSITION;
		if (!Number.isInteger(index) || seen.has(index)) continue;
		seen.add(index);
		const accessor = accessors[index];
		if (isPoint(accessor?.min) && isPoint(accessor?.max)) box.add(accessor.min, accessor.max);
	}
	return box.result();
}

/** A sentence refusing a GLB the stage cannot decode, or null when it can (or it is no GLB). */
export function compressedGlbReason(bytes) {
	const json = readGlbJson(bytes);
	if (!json) return null;
	const names = new Set([...listOf(json.extensionsUsed), ...listOf(json.extensionsRequired)]);
	for (const primitive of primitivesOf(json)) {
		const extensions = primitive.extensions;
		if (extensions && typeof extensions === "object") for (const name of Object.keys(extensions)) names.add(name);
	}
	for (const name of names) {
		if (typeof name !== "string" || SUPPORTED_COMPRESSION.has(name)) continue;
		if (/compression|basisu/i.test(name)) {
			return `That model uses unsupported compression (${name}). Export it uncompressed and import it again.`;
		}
	}
	return null;
}

/** OBJ bytes as text, without a byte-order mark; "" for anything that is not bytes. */
export function decodeObjText(bytes) {
	const view = bytesAsUint8(bytes);
	if (!view || view.byteLength === 0) return "";
	return new TextDecoder("utf-8").decode(view).replace(/^\uFEFF/, "");
}

/**
 * The box of everything in an FBX file after the scene graph's own transforms. Null, never a throw, for bytes the
 * loader refuses or a model with no height, so a caller can treat "cannot measure" as one case.
 */
export function parseFbxBounds(bytes) {
	let box;
	try {
		box = modelBounds(TYPE_FBX, bytes);
	} catch {
		return null;
	}
	if (!box) return null;
	const height = box.max.y - box.min.y;
	if (!Number.isFinite(height) || height <= 0) return null;
	return { min: box.min, max: box.max };
}

/** Box over the `v x y z` rows of an OBJ; extra values (vertex colours) are ignored. */
export function parseObjBounds(bytes) {
	const box = createBoxGrower();
	for (const line of decodeObjText(bytes).split(/\r?\n/)) {
		const tokens = line.trim().split(/[ \t]+/);
		if (tokens[0] !== "v" || tokens.length < 4) continue;
		const point = tokens.slice(1, 4).map(Number);
		if (point.every(Number.isFinite)) box.add(point, point);
	}
	return box.result();
}

const BOUNDS_BY_TYPE = new Map([
	[TYPE_OBJ, parseObjBounds],
	[TYPE_FBX, parseFbxBounds],
	[TYPE_GLB, parseGlbBounds],
]);

/** Box of a stored asset record, chosen by its type; null for a non-mesh record. */
export function meshBoundsFromAsset(record) {
	const measure = BOUNDS_BY_TYPE.get(lowerString(record?.type));
	return measure ? measure(record.bytes) : null;
}

/**
 * Standing size in metres. File units are taken as metres while the height is
 * plausible for a prop; outside that range the unit is surely something else
 * (centimetres, kilometres), so the model is scaled evenly to the default height.
 */
export function fitMeshBounds(bounds = {}) {
	const { min, max } = bounds ?? {};
	const side = (axis) => Number(max?.[axis]) - Number(min?.[axis]);
	const height = side("y");
	if (!Number.isFinite(height) || height <= 0) return null;
	const kept = height >= MESH_HEIGHT_MIN && height <= MESH_HEIGHT_MAX;
	const fitScale = kept ? 1 : MESH_DEFAULT_HEIGHT / height;
	const width = side("x") * fitScale;
	const depth = side("z") * fitScale;
	return { width, height: height * fitScale, depth, fitScale, footprint: { width, depth } };
}

// ---- drops ------------------------------------------------------------------

/** The model files of a drop or file input, in order. */
export function meshFilesFrom(transfer) {
	return Array.from(transfer?.files ?? []).filter((file) => meshKindOfFile(file) !== null);
}

function filesOf(input) {
	if (Array.isArray(input)) return input;
	if (!input || typeof input !== "object") return [];
	if (input.files != null) return Array.from(input.files);
	if (typeof input.length === "number") return Array.from(input);
	return [];
}

/** Sort a drop into pictures, models and the rest; models are checked first. */
export function splitDroppedFiles(filesOrTransfer) {
	const images = [];
	const meshes = [];
	const rejected = [];
	for (const file of filesOf(filesOrTransfer)) {
		if (!file) continue;
		if (meshKindOfFile(file)) meshes.push(file);
		else if (imageFilesFrom({ files: [file] }).length) images.push(file);
		else rejected.push(file);
	}
	return { images, meshes, rejected };
}

// ---- import -----------------------------------------------------------------

function fitOrRefuse(bounds) {
	const fitted = fitMeshBounds(bounds);
	if (!fitted) throw new Error(MESSAGE.noGeometry);
	return fitted;
}

// The loader's own errors are not sentences for a toast; map them to ours.
function fbxFailureMessage(error) {
	const message = String(error?.message ?? "");
	if (/no measurable geometry|too old to import|not an FBX/i.test(message)) return message;
	if (/unsupported.*version|FileVersion/i.test(message)) return MESSAGE.fbxTooOld;
	return MESSAGE.notFbx;
}

function fitFbx(bytes) {
	try {
		return fitOrRefuse(parseFbxBounds(bytes));
	} catch (error) {
		throw new Error(fbxFailureMessage(error), { cause: error });
	}
}

// Stored type and standing size, from what the bytes are.
function measureByContent(file, bytes) {
	if (isGlbMagic(bytes)) {
		const reason = compressedGlbReason(bytes);
		if (reason) throw new Error(reason);
		return { type: TYPE_GLB, fitted: fitOrRefuse(parseGlbBounds(bytes)) };
	}
	if (fileClaims(file, "glb")) throw new Error(MESSAGE.notGlb);
	const version = readFbxVersion(bytes);
	if (isFbxBinaryMagic(bytes) || (version !== null && version >= OLDEST_FBX_VERSION)) {
		return { type: TYPE_FBX, fitted: fitFbx(bytes) };
	}
	if (version !== null) throw new Error(MESSAGE.fbxTooOld);
	if (fileClaims(file, "fbx")) throw new Error(MESSAGE.notFbx);
	const bounds = parseObjBounds(bytes);
	if (!bounds) throw new Error(fileClaims(file, "obj") ? MESSAGE.notObj : MESSAGE.notModel);
	return { type: TYPE_OBJ, fitted: fitOrRefuse(bounds) };
}

/**
 * Read, sniff, measure and fit one model file. The id hashes the bytes, so
 * the same model always gets the same `mesh-` id whatever it is called.
 */
export async function importMeshFile(file, subtle = globalThis.crypto?.subtle) {
	if (!file || typeof file.arrayBuffer !== "function") throw new Error(MESSAGE.noFile);
	// Refuse before reading, so a huge file never lands in memory.
	if (Number(file.size) > ASSET_MAX_SOURCE_BYTES) throw new Error(MESSAGE.tooLarge);
	const bytes = await file.arrayBuffer();
	const { type, fitted } = measureByContent(file, bytes);
	const id = await meshIdForBytes(bytes, subtle);
	const asset = normalizeAsset({ id, type, bytes, name: typeof file.name === "string" ? file.name : "" });
	if (!asset) throw new Error(MESSAGE.notStored);
	return { asset, height: fitted.height, footprint: fitted.footprint };
}
