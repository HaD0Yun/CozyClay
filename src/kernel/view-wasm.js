// The viewport session's module (native/kernel crate cc-view, page/surface.rs) in the page: the scene kernel's WASM
// module with the `view.*` methods, instantiated on its own beside the document kernel (kernel-wasm.js), so the
// viewport's session never shares memory or state with the document's owner. The module links the GPU layer, whose
// generated imports (wasm-bindgen placeholders) the viewport methods never call: each is given a stub that throws.
// Loaded only when the page switch COZYCLAY_KERNEL_VIEW is on (view-shadow.js).
const url = new URL("./cc-kernel.wasm", import.meta.url);
let loading = null;

/** Imports for every function the module asks for, each throwing when called (none is on the viewport's path). */
export function stubImports(module) {
	const imports = {};
	for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
		if (kind !== "function") throw new Error(`the viewport module asks for a ${kind} import (${from}.${name})`);
		(imports[from] ??= {})[name] = () => { throw new Error(`the viewport module called ${from}.${name}, which the page does not give`); };
	}
	return imports;
}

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
	/** A `view.*` method's result, or a thrown Error with the module's code and message. */
	function view(method, params = {}) {
		const response = call({ method, params });
		if (response?.ok) return response.result;
		throw Object.assign(new Error(response?.error?.message ?? "the viewport session gave no answer"), { code: response?.error?.code ?? "KERNEL" });
	}
	return { call, view };
}

/** Instantiates `bytes` as the viewport module: { call, view }. */
export async function viewModule(bytes) {
	const module = await WebAssembly.compile(bytes);
	const instance = await WebAssembly.instantiate(module, stubImports(module));
	return surface(instance.exports);
}

/** The viewport module, loaded once (from disk in Node, fetched in the page). */
export function loadViewWasm(from = url) {
	if (loading) return loading;
	const fs = globalThis.process?.getBuiltinModule?.("node:fs");
	loading = (fs && from.protocol === "file:" ? Promise.resolve(fs.readFileSync(from)) : fetch(from).then(response => {
		if (!response.ok) throw new Error(`the viewport module did not load (${response.status})`);
		return response.arrayBuffer();
	})).then(viewModule);
	loading.catch(() => { loading = null; });
	return loading;
}
