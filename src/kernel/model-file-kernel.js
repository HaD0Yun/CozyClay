// Model files read by the kernel for the importers: the viewport module's `model.*` methods (crate cc-viewport,
// model_file.rs, over crate cc-shape's sh_assets.rs and fbx.rs, which read a glTF binary, an OBJ or an FBX file as
// three.js r187's loaders build it), one synchronous JSON call each. The module is loaded when this file is first
// imported (the same instance the viewport uses; Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS reader in its place: every call below throws this reason
	reason = `the kernel's model reader did not load: ${error?.message ?? error}`;
}

function model(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's model reader did not load");
	return kernel.view(method, params);
}

/** Base64 of a byte array or buffer (the kernel's JSON envelope carries text). */
function base64(bytes) {
	const view = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	const B = globalThis.Buffer;
	if (B) return B.from(view.buffer, view.byteOffset, view.byteLength).toString("base64");
	let text = "";
	for (let i = 0; i < view.length; i += 0x8000) text += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
	return btoa(text);
}

const isBytes = bytes => bytes instanceof ArrayBuffer || ArrayBuffer.isView(bytes);

/**
 * The world box of a model file of MIME type `type` (the root's matrices updated, then every object's box joined):
 * { min: { x, y, z }, max }, an empty box's corners null; null for no bytes or bytes the loader refuses.
 */
export function modelBounds(type, bytes) {
	if (!isBytes(bytes) || bytes.byteLength === 0) return null;
	return model("model.bounds", { type: String(type ?? ""), bytes: base64(bytes) });
}

/**
 * The objects of a model file's loaded tree in walk order (the root first): [{ name, parent (index, -1 for the
 * root), position, quaternion, scale, bone }]. Throws the loader's message for bytes it refuses.
 */
export function modelNodes(type, bytes) {
	if (!isBytes(bytes)) throw new Error("no model bytes were given");
	return model("model.nodes", { type: String(type ?? ""), bytes: base64(bytes) }).nodes;
}
