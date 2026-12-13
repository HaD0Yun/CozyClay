// Node-only readers share the desktop's compressed module with the local web view.
// A checkout and the public npm source exports keep the original files.
function wasmFile(fs, url) {
	if (fs.existsSync(url)) return fs.readFileSync(url);
	const packed = new URL(url);
	packed.pathname += ".br";
	if (!fs.existsSync(packed)) return fs.readFileSync(url);
	return globalThis.process.getBuiltinModule("node:zlib").brotliDecompressSync(fs.readFileSync(packed));
}

const url = new URL("./viewport/cc_viewport_bg.wasm", import.meta.url);
let compiled;

async function compile(from) {
	const fs = globalThis.process?.getBuiltinModule?.("node:fs");
	if (fs && from.protocol === "file:") return WebAssembly.compile(wasmFile(fs, from));
	const response = await fetch(from);
	if (!response.ok) throw new Error(`Studio WebAssembly did not load (${response.status})`);
	if (WebAssembly.compileStreaming && response.headers.get("content-type")?.split(";")[0] === "application/wasm") {
		return WebAssembly.compileStreaming(response);
	}
	return WebAssembly.compile(await response.arrayBuffer());
}

// The document and viewport use separate memories and sessions. Only the compiled code is shared.
export function studioModule(from = url) {
	if (from !== url) return compile(from);
	if (!compiled) {
		compiled = compile(from);
		compiled.catch(() => { compiled = null; });
	}
	return compiled;
}
