// The document store's record functions, run by the kernel (native/kernel/crates/cc-kernel/src/doc, `doc.call` and
// `doc.constants`): scene-objects.js, material-presets.js, light-blockers.js and kits/index.js were translated there,
// and this module gives the page and Node the same names they imported from those files. The kernel module is
// loaded once, before the first caller runs (top-level await), so every function here answers synchronously.
//
// What the kernel cannot see is handed over with each call: the ids the page's objects document has held (a fresh
// id skips them, object-made.js) and the page's world scale (world-scale.js). A function that answers "the same
// array" or keeps records of its input answers indices, which are put back here, so a caller keeps its references
// (an unchanged edit makes no history entry; React keeps an unchanged row).
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";
import { WORLD } from "../world-scale.js";
import { heldIds } from "../object-made.js";

const kernel = await loadKernelWasm();
const world = { position: WORLD.position, scale: WORLD.scale };

/** A number JSON cannot hold (NaN, Infinity) goes as { number: "NaN" }, the form the kernel reads as that number. */
const wire = value => {
	if (typeof value === "number") return Number.isFinite(value) ? value : { number: String(value) };
	if (Array.isArray(value)) return value.map(item => (item === undefined ? null : wire(item)));
	if (value && typeof value === "object") {
		const out = {};
		for (const [key, item] of Object.entries(value)) if (item !== undefined && typeof item !== "function") out[key] = wire(item);
		return out;
	}
	return value;
};
const hasOddNumber = value => (typeof value === "number" ? !Number.isFinite(value) : value && typeof value === "object" ? Object.values(value).some(hasOddNumber) : false);

function call(fn, ...args) {
	const undefinedAt = [];
	args.forEach((value, index) => { if (value === undefined) undefinedAt.push(index); });
	const sent = args.some(hasOddNumber) ? wire(args) : args;
	return kernelResult(kernel.call({ method: "doc.call", params: { fn, args: sent, undefined: undefinedAt, held: heldIds(), world } }));
}
/** A list the kernel answered: a number is input record i as it was, { of: i, set } is { ...records[i], ...set }
 * (its untouched fields keep their references), anything else a new record; null is the input itself. */
const rebuilt = (objects, out) => (out === null ? objects : out.map(item => (typeof item === "number" ? objects[item] : item && typeof item.of === "number" && item.set ? { ...objects[item.of], ...item.set } : item)));

const C = kernelResult(kernel.call({ method: "doc.constants" }));
const frozen = value => Object.freeze(value);

// ---- scene-objects.js ----
export const DEFAULT_SCENE_OBJECTS = C.DEFAULT_SCENE_OBJECTS;
export const SCENE_STORAGE_KEY = C.SCENE_STORAGE_KEY;
export const SCENE_QUARANTINE_KEY = C.SCENE_QUARANTINE_KEY;
export const SCENE_VERSION = C.SCENE_VERSION;
export const OBJECT_LIBRARY = C.OBJECT_LIBRARY;
export const CUTOUT_KIND = C.CUTOUT_KIND;
export const CUTOUT_THICKNESS = C.CUTOUT_THICKNESS;
export const CUTOUT_DEFAULT_HEIGHT = C.CUTOUT_DEFAULT_HEIGHT;
export const MESH_KIND = C.MESH_KIND;
export const SCULPT_KIND = C.SCULPT_KIND;
export const EMPTY_KIND = C.EMPTY_KIND;
export const EMPTY_MARKER_SIZE = C.EMPTY_MARKER_SIZE;
export const OBJECT_MENU_ENTRIES = frozen(C.OBJECT_MENU_ENTRIES.map(frozen));
export const SCENE_ATTACH_BONES = frozen(C.SCENE_ATTACH_BONES);

export const wrapAngle = deg => call("wrapAngle", deg);
export const tidyAngle = deg => call("tidyAngle", deg);
export const isEmptyObject = object => call("isEmptyObject", object);
export const supportHeightForObject = object => call("supportHeightForObject", object);
export const cutoutFootprint = (height, aspect, stretch) => call("cutoutFootprint", height, aspect, stretch);
export const sceneObjectHierarchyId = id => call("sceneObjectHierarchyId", id);
export const sceneObjectIdFromHierarchy = hierarchyId => call("sceneObjectIdFromHierarchy", hierarchyId);
export const createSceneObject = (kind, existing = [], placement = {}, text = undefined) => call("createSceneObject", kind, existing, placement, text);
export const createCutoutObject = (options = {}, existing = [], placement = {}) => call("createCutoutObject", options, existing, placement);
export const duplicateCutoutOptions = object => call("duplicateCutoutOptions", object);
export const createMeshObject = (options = {}, existing = [], placement = {}) => call("createMeshObject", options, existing, placement);
export const duplicateMeshOptions = object => call("duplicateMeshOptions", object);
export const createSculptObject = (options = {}, existing = [], placement = {}) => call("createSculptObject", options, existing, placement);
export const duplicateSculptOptions = object => call("duplicateSculptOptions", object);
export const objectPatchFields = object => call("objectPatchFields", object);
export const descendantsOf = (objects, id) => call("descendantsOf", objects, id).map(index => objects[index]);
export const rigidMotionBetween = (before, after) => call("rigidMotionBetween", before, after);
export const carryPointByMotion = (point, motion) => call("carryPointByMotion", point, motion);
export const updateSceneObject = (objects, id, patch) => rebuilt(objects, call("updateSceneObject", objects, id, patch));
export const setSceneObjectParent = (objects, id, parentId) => rebuilt(objects, call("setSceneObjectParent", objects, id, parentId));
export const setSceneObjectAttach = (objects, id, attach) => rebuilt(objects, call("setSceneObjectAttach", objects, id, attach));
export const removeSceneObject = (objects, id) => rebuilt(objects, call("removeSceneObject", objects, id));
export function groupUnderNewEmpty(objects, id) {
	const out = call("groupUnderNewEmpty", objects, id);
	return out && { objects: rebuilt(objects, out.objects), emptyId: out.emptyId };
}
export const normalizeSceneObject = record => call("normalizeSceneObject", record);
export const serializeScene = objects => call("serializeScene", objects);
export const loadScene = raw => call("loadScene", raw);
export const translatePatch = (start, axis, distance, snap) => call("translatePatch", start, axis, distance, snap);
export const rotatePatch = (start, axis, deltaDeg, snap) => call("rotatePatch", start, axis, deltaDeg, snap);
export const scalePatch = (start, axis, factor, snap) => call("scalePatch", start, axis, factor, snap);
export const screenRotatePatch = (start, viewAxis, deltaDeg, snap) => call("screenRotatePatch", start, viewAxis, deltaDeg, snap);
export const objectFootprintBounds = object => call("objectFootprintBounds", object);
export const dropToSurfacePatch = (object, others, characters = []) => call("dropToSurfacePatch", object, others, characters);
export const placementInFront = (cameraPos, yaw, distance) => call("placementInFront", cameraPos, yaw, distance);

// ---- material-presets.js ----
export const GLASS_PANE_OPACITY = C.GLASS_PANE_OPACITY;
export const MATERIAL_LOOKS = frozen(C.MATERIAL_LOOKS);
export const MATERIAL_PRESETS = frozen(C.MATERIAL_PRESETS);
export const FINISH_ROUGHNESS = frozen(C.FINISH_ROUGHNESS);
export const MATERIAL_FINISHES = frozen(C.MATERIAL_FINISHES);
export const lookTint = (color, preset) => call("lookTint", color, preset);
export const objectMaterialKeys = renderer => call("objectMaterialKeys", renderer);
export const objectMaterialFields = (record, renderer) => call("objectMaterialFields", record, renderer);
export const objectMaterialPatch = (object, patch) => call("objectMaterialPatch", object, patch);

// ---- light-blockers.js ----
export const blockedLights = (objects = []) => call("blockedLights", objects);
/** The result with the warnings added, or the same result when the edit leaves none. */
export const withLightWarnings = (result, objects) => call("withLightWarnings", result, objects) ?? result;

// ---- kits/index.js ----
export const KIT_NAMES = C.KIT_NAMES;
export const KIT_CATALOGUE = C.KIT_CATALOGUE;
export const buildKit = (kit, existing = [], options = {}) => call("buildKit", kit, existing, options);
