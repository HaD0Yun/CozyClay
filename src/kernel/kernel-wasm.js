// The scene kernel inside the page (native/kernel, crate cc-wasm; CONTRACT.md 15): one WASM module, no imports, JSON
// requests in and JSON responses out. It is fetched only when a box project asks for it (scene-kernel.js), so a human
// project never loads the file. Node (tests) reads the file from disk.
const url = new URL("./cc-kernel.wasm", import.meta.url);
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
const GIVEN = { cc: { now_ms: () => performance.now() } };

/** Imports for every function the module asks for: the host's own (GIVEN), else one throwing when called (none is on a kernel method's path). */
function stubImports(module) {
	const imports = {};
	for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
		if (kind !== "function") throw new Error(`the scene kernel asks for a ${kind} import (${from}.${name})`);
		(imports[from] ??= {})[name] = GIVEN[from]?.[name] ?? (() => { throw new Error(`the scene kernel called ${from}.${name}, which the page does not give`); });
	}
	return imports;
}

/**
 * The module with a throwing stub for each import it asks for: the module links the GPU layer (the viewport's draw
 * list types), whose generated imports no kernel method calls.
 */
async function instantiate(bytes) {
	const module = await WebAssembly.compile(bytes);
	return WebAssembly.instantiate(module, stubImports(module));
}

/** The kernel module, loaded once: a promise of { call(request) -> response }. */
export function loadKernelWasm() {
	if (loading) return loading;
	const fs = globalThis.process?.getBuiltinModule?.("node:fs");
	loading = (fs && url.protocol === "file:"
		? Promise.resolve(fs.readFileSync(url)).then(instantiate)
		: fetch(url).then(response => {
			if (!response.ok) throw new Error(`the scene kernel did not load (${response.status})`);
			return response.arrayBuffer();
		}).then(instantiate))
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
