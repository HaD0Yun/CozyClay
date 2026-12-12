// The sculpt recipe, its reports and its silhouette compare, answered by the kernel: the viewport module's `sculpt.*`
// methods (crate cc-viewport, sculpt.rs, over cc-shape's recipe, report, compare and views), one synchronous JSON
// call each. The module is loaded when this file is first imported (the same instance the viewport uses; Node reads
// it from disk). Pictures cross as base64 bytes and come back as Uint8Array; nothing here computes a shape.
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's sculpt maker did not load: ${error?.message ?? error}`;
}

function sculpt(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's sculpt maker did not load");
	return kernel.view(method, params);
}

const B = globalThis.Buffer;

function toBase64(bytes) {
	const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes?.buffer ?? bytes ?? [], bytes?.byteOffset ?? 0, bytes?.byteLength);
	if (B) return B.from(view.buffer, view.byteOffset, view.byteLength).toString("base64");
	let text = "";
	for (let i = 0; i < view.length; i += 0x8000) text += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
	return btoa(text);
}

function fromBase64(text) {
	if (B) {
		const buffer = B.from(text, "base64");
		return new Uint8Array(buffer.buffer.slice(buffer.byteOffset, buffer.byteOffset + buffer.byteLength));
	}
	const binary = atob(text), out = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i += 1) out[i] = binary.charCodeAt(i);
	return out;
}

/** An RGBA picture ({ width, height, data }) as the kernel reads it. */
const image = picture => ({ width: picture?.width, height: picture?.height, rgba: toBase64(picture?.data ?? new Uint8Array(0)) });

/** Every picture's `data` and mask's `mask` text (an object with a width and a height) of an answer back to bytes. */
function unpack(value) {
	if (Array.isArray(value)) return value.map(unpack);
	if (!value || typeof value !== "object") return value;
	const sized = typeof value.width === "number" && typeof value.height === "number";
	const out = {};
	for (const [key, item] of Object.entries(value)) out[key] = sized && (key === "data" || key === "mask") && typeof item === "string" ? fromBase64(item) : unpack(item);
	return out;
}

const tables = sculpt("sculpt.constants") ?? {};
const freezeDeep = value => { if (value && typeof value === "object") { Object.values(value).forEach(freezeDeep); Object.freeze(value); } return value; };

/** Every shape a part may name, and every shape-specific key, in the recipe's order. */
export const SCULPT_SHAPES = freezeDeep(tables.shapes ?? []);
export const SCULPT_SHAPE_KEYS = freezeDeep(tables.keys ?? []);
/** The recipe's limits (after mirrors are expanded). */
export const SCULPT_LIMITS = freezeDeep(tables.limits ?? {});
/** The suffix a mirrored copy's id gets. */
export const SCULPT_MIRROR_SUFFIX = tables.mirrorSuffix ?? ".mirror";
/** The shapes (and `repeat`) a refusal carries a valid example part of. */
export const SCULPT_EXAMPLE_NAMES = freezeDeep(tables.exampleNames ?? []);
/** The default weight of each compared view, and the height:width tolerance against the front. */
export const VIEW_WEIGHTS = freezeDeep(tables.viewWeights ?? {});
export const VIEW_RATIO_TOLERANCE = tables.viewRatioTolerance;

/** The valid example part of a shape (or `repeat`), or undefined. */
export const sculptExamplePart = name => tables.examples?.[name];

/** `{ ok: true, recipe, read? }` or `{ ok: false, error, path, example?, partIndex?, byPosition? }`. */
export const normalizeSculptRecipe = recipe => sculpt("sculpt.normalize", { recipe });
/** `{ ok: true, recipe, read?, changed }` or a refusal. */
export const patchSculptRecipe = (recipe, edits) => sculpt("sculpt.patch", { recipe, edits });
/** The forgiving reads object.sculpt applies: bad parts kept out with what was read. */
export const normalizeSculptRecipeKeeping = recipe => sculpt("sculpt.normalizeKeeping", { recipe });
export const patchSculptRecipeKeeping = (recipe, edits) => sculpt("sculpt.patchKeeping", { recipe, edits });
/** Every drawn part, parents first, each with its object-frame `matrix` (16 numbers, column-major). */
export const expandSculptParts = recipe => sculpt("sculpt.expand", { recipe });
/** `{ min, max }` over the parts that are not cutters. */
export const sculptBounds = recipe => sculpt("sculpt.bounds", { recipe });
/** `{ footprint: { width, depth }, height }` the scene record stores. */
export const sculptStandingBox = recipe => sculpt("sculpt.standingBox", { recipe });
/** The local matrices of a drawn part's repeat copies (one identity for a part without repeat). */
export const repeatCopies = part => sculpt("sculpt.repeatCopies", { part });
/** A refused recipe's path as an object.sculpt argument path ("$.args.recipe.parts[].size[]"). */
export const sculptRefusalPath = path => sculpt("sculpt.refusalPath", { path: path ?? null });
/** The text a refusal of that shape (or field) ends with, "" for none. */
export const sculptRefusalExample = name => sculpt("sculpt.refusalExample", { name: name ?? null });
/** One short line on the recipe's gross errors, at most `limit` characters. */
export const sculptBuildReport = (recipe, limit) => sculpt("sculpt.buildReport", { recipe, ...(limit === undefined ? {} : { limit }) });
/** One short line on the recipe's surface reads, at most `limit` characters ("" for none). */
export const sculptSurfaceReport = (recipe, limit) => sculpt("sculpt.surfaceReport", { recipe, ...(limit === undefined ? {} : { limit }) });

/** Projected convex outline of every drawn part, in view metres: [{ id, polygon, hole }]. */
export const sculptViewPolygons = (recipe, { yaw = 0, elevation = 0 } = {}) => sculpt("sculpt.viewPolygons", { recipe, yaw, elevation });
/** The reference's subject as a mask: { width, height, mask, source, image }. Throws when no subject separates. */
export const referenceMask = (picture, { tolerance = 40, size = 256 } = {}) => unpack(sculpt("sculpt.referenceMask", { image: image(picture), tolerance, size }));
/** The sculpt's fitted silhouette against the reference: { report, sheet }. */
export const compareSculptToReference = (recipe, picture, { yaw = 0, elevation = 0 } = {}) => unpack(sculpt("sculpt.compare", { recipe, image: image(picture), yaw, elevation }));
/** The best of `yaws` (default -45..45 by 15): { report, sheet }. */
export const bestViewForReference = (recipe, picture, { yaws, elevation = 0 } = {}) => unpack(sculpt("sculpt.bestView", { recipe, image: image(picture), ...(yaws ? { yaws } : {}), elevation }));
/** One view (or the best of -45..45 when yaw is undefined), candidates ranked: { result, ranked?, refused? }. */
export const scoreSculptAgainstReference = (recipe, picture, { yaw, elevation = 0, candidates } = {}) =>
	unpack(sculpt("sculpt.scoreReference", { recipe, image: image(picture), ...(yaw === undefined ? {} : { yaw }), elevation, ...(candidates ? { candidates } : {}) }));
/** Several weighted views ([{ yaw, image, weight? }]), candidates ranked: { result, ranked?, refused? }. */
export function scoreSculptAgainstViews(recipe, views, { elevation = 0, candidates } = {}) {
	if (!Array.isArray(views) || !views.length) throw new Error("views needs at least one { yaw, reference }.");
	const given = views.map(view => ({ yaw: view.yaw, image: image(view.image), ...(view.weight === undefined ? {} : { weight: view.weight }) }));
	return unpack(sculpt("sculpt.scoreViews", { recipe, views: given, elevation, ...(candidates ? { candidates } : {}) }));
}
/** One ranking row: the candidate's score against the current sculpt's. */
export const rankingRow = ({ label, result }, current) => sculpt("sculpt.rankingRow", { label, report: result.report, current: current.report });
/** The reference outline measured in pixels: { widthToHeight, rows, box }. */
export const measureReferenceOutline = (picture, { rows = 12 } = {}) => sculpt("sculpt.outline", { image: image(picture), rows });
/** front, side or back, from the camera yaw in degrees. */
export const viewOfYaw = yaw => sculpt("sculpt.viewOfYaw", { yaw: Number(yaw) });
/** The weight each view gets ([{ yaw, weight?, heightToWidth }]): [{ weight, excluded? }]. */
export const viewWeights = views => sculpt("sculpt.viewWeights", { views });

/** One layout panel of an RGBA sheet, cut on whole pixels: { width, height, data }. */
export const cropPanel = (picture, panel) => unpack(sculpt("sculpt.cropPanel", { image: image(picture), panel }));
/** A model sheet cut into its masked views: { views: [{ view, label, yaw, image, mask }], notices }. */
export const blueprintViews = (picture, layout) => unpack(sculpt("sculpt.blueprintViews", { image: image(picture), layout }));
/** The orbit target and camera position that frame a sculpt from one of its views: { target, position, radius, floorY }. */
export const sculptFramingOf = (object, size, view, fovDeg) =>
	sculpt("sculpt.framing", { object: object ?? null, size: size ?? null, ...(view === undefined ? {} : { view }), ...(fovDeg === undefined ? {} : { fovDeg }) });
