// The solid shape of a scene record, for sight-line tests ("does this body hide that point from this eye"). A record's
// box (footprint x height) is mostly air for a stair, a table, an arch or a bench: a sight line through the empty part
// of the box is not hidden. The shapes come from what the viewport draws: a sculpt's parts (cutters applied), an
// imported model's file fitted the way imported-mesh.jsx fits it, and the round primitives' geometries with props.jsx's
// arguments. A cube is its box; so is a model whose file has not been handed over here (node, or still loading).
// A sight line passes what the viewport draws see-through (a glass part, a glass primitive, a model's transmissive or
// mostly transparent mesh, while its tint and finish still show what is behind): it still counts for contact (depth,
// top), never for hiding.
//
// The kernel makes and asks the shapes (native/kernel crate cc-measure page_solid.rs, through the viewport module's
// `measure.solidModel`, `measure.solidOf` and `measure.solidAsk`; model files are read by crate cc-shape
// model_import.rs). This file only hands records, boxes, points and model files over (it was src/solid-shape.js).
import { loadViewWasm } from "./view-wasm.js";
import { loadKernelWasm } from "./kernel-wasm.js";

/** The word every kernel answer of a solid carries: the solid was made by the kernel. */
export const SOLID_SIGN = "kernel-solid-cc-measure";

// The viewport module the page loads for its kernel view; Node reads it from disk. A module that cannot load makes
// every solid throw with its reason.
const viewport = await loadViewWasm().catch((error) => ({ failed: error }));
// The kernel module (cc-kernel) answers the take's sight lines (motion.v3.takeBlockersAt) from its own copy of the model
// files: each file goes to both modules. A module that cannot load keeps the records of its models their boxes.
const motionKernel = await loadKernelWasm().catch(() => null);
const alsoMotion = params => { try { motionKernel?.call({ method: "measure.solidModel", params }); } catch { /* the viewport's answer stands */ } };

/** How many solids and questions the kernel answered (globalThis.__cozyclaySolidKernel). */
const counts = { solids: 0, questions: 0, models: 0 };

function kernel(method, params) {
	if (viewport.failed) throw new Error(`the solid maker did not load: ${viewport.failed?.message ?? viewport.failed}`);
	const response = viewport.call({ method, params });
	if (!response?.ok) throw Object.assign(new Error(response?.error?.message ?? "the solid maker gave no answer"), { code: response?.error?.code });
	return response.result;
}

/** Base64 of a byte array (the kernel's JSON envelope carries text). */
function base64(bytes) {
	const view = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	const B = globalThis.Buffer;
	if (B) return B.from(view.buffer, view.byteOffset, view.byteLength).toString("base64");
	let text = "";
	for (let i = 0; i < view.length; i += 0x8000) text += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
	return btoa(text);
}

/** Hands a model file ({ type, bytes }) to the kernel for the asset `id`; true when the kernel read it. */
export function registerSolidModel(id, asset) {
	if (typeof id !== "string" || !id || !asset?.bytes) return false;
	try {
		const params = { id, type: String(asset.type ?? ""), bytes: base64(asset.bytes) };
		const { loaded } = kernel("measure.solidModel", params);
		alsoMotion(params);
		counts.models++;
		globalThis.__cozyclaySolidKernel = counts;
		return loaded === true;
	} catch (error) {
		console.warn(`the kernel could not read model ${id}`, error);
		return false;
	}
}

/** Forgets the model file of `id` (a deleted asset): its records are their boxes again. */
export function forgetSolidModel(id) {
	if (typeof id !== "string" || !id) return;
	try {
		alsoMotion({ id, forget: true });
		kernel("measure.solidModel", { id, forget: true });
	} catch {
		// nothing to forget
	}
}

/** A box as the kernel reads it (base centre, rows of the turn, half sizes). */
const boxOf = box => (box ? { pos: box.pos, R: box.R, half: box.half } : box);

/**
 * The record's solid, or null when its box is its shape. box is where the record stands now, a motion box ({ pos: base
 * centre, R: rows of the turn, half }: motion3/scene.js), so a carried or hinged copy moves its solid too; points are
 * [x, y, z] in the world. hits(box, eye, p): the segment eye -> p crosses the drawn surface. depth(box, p): how far p lies
 * inside the drawn solid (0 outside). top(box, region): the highest world height at which the drawn surface reaches into
 * region ({ min, max } as [x, y, z], world axes), null when it does not reach in: a wall's top under a roof, a seat under
 * a cup. depth and top answer null when the shape cannot be built (the box stands in).
 */
export function solidOf(record) {
	if (!record) return null;
	let { solid } = kernel("measure.solidOf", { record });
	if (solid === null) return null;
	counts.solids++;
	globalThis.__cozyclaySolidKernel = counts;
	const ask = question => {
		counts.questions++;
		try {
			return kernel("measure.solidAsk", { solid, ...question });
		} catch (error) {
			// the kernel keeps the newest solids only: ask for this record's again
			if (!/^no solid \d+ is kept$/.test(error.message)) throw error;
			solid = kernel("measure.solidOf", { record }).solid;
			return kernel("measure.solidAsk", { solid, ...question });
		}
	};
	return {
		hits: (box, eye, p) => ask({ q: "hits", box: boxOf(box), eye, p }),
		depth: (box, p) => ask({ q: "depth", box: boxOf(box), p }),
		top: (box, region) => ask({ q: "top", box: boxOf(box), region }),
	};
}

/** { id: solid } for the records that have a shape of their own (solidOf). */
export function solidsOf(records = []) {
	return Object.fromEntries(records.flatMap(o => { const solid = o && !o.hidden ? solidOf(o) : null; return solid ? [[o.id, solid]] : []; }));
}
