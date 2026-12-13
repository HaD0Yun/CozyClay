// Shared scene and motion kernel (native/kernel, crate cc-wasm; CONTRACT.md 15).
// Both human and box projects use the JSON interface. Node reads the module from disk.
import { studioModule } from "./wasm-file.js";
import { now_ms } from "./viewport/clock.js";
let loading = null;

function surface(exports) {
	const encoder = new TextEncoder(), decoder = new TextDecoder();
	let sequence = 0;
	/** One request object -> one response object ({ id, ok, result } or { id, ok: false, error }). */
	function call(request) {
		const bytes = encoder.encode(JSON.stringify({ id: ++sequence, ...request }));
		const ptr = exports.cc_alloc(bytes.length);
		new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
		const out = exports.cc_handle(ptr, bytes.length);
		exports.cc_free(ptr, bytes.length);
		const view = new DataView(exports.memory.buffer), length = view.getUint32(out, true);
		return JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, out + 4, length)));
	}
	return { call };
}

// what the module may ask of its host: the clock its motion compile reads (ms, time limits)
const GIVEN = { "./clock.js": { now_ms } };

/** Imports for every function the module asks for: the host's own (GIVEN), else one throwing when called (none is on a kernel method's path). */
function stubImports(module) {
	const imports = {};
	for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
		if (kind !== "function") throw new Error(`the scene kernel asks for a ${kind} import (${from}.${name})`);
		(imports[from] ??= {})[name] = GIVEN[from]?.[name] ?? (() => { throw new Error(`the scene kernel called ${from}.${name}, which the page does not give`); });
	}
	return imports;
}

/** The document instance has its own memory. It cannot call the viewport's browser or GPU imports. */
export function loadKernelWasm() {
	if (loading) return loading;
	loading = studioModule()
		.then(module => WebAssembly.instantiate(module, stubImports(module)))
		.then(instance => surface(instance.exports));
	loading.catch(() => { loading = null; });
	return loading;
}

/** The kernel's answer, or a thrown Error carrying the kernel's code, message, line and path. */
export function kernelResult(response) {
	if (response?.ok) return response.result;
	const error = new Error(response?.error?.message ?? "the scene kernel gave no answer");
	Object.assign(error, { code: response?.error?.code ?? "KERNEL", line: response?.error?.line, path: response?.error?.path });
	throw error;
}
