// Runs request lines through the kernel's WASM build (examples/determinism.rs) in Node and writes the response
// lines: node run-wasm.mjs <module.wasm> <requests.jsonl> <responses.jsonl> [export that answers = det_handle]
import { readFileSync, writeFileSync } from "node:fs";

const [wasmPath, requestsPath, outPath, handle = "det_handle"] = process.argv.slice(2);
// The kernel links the GPU layer (through the pose crate), whose generated imports no kernel method calls: each gets a
// throwing stub, as the page's loader gives them (src/kernel/kernel-wasm.js).
const module = await WebAssembly.compile(readFileSync(wasmPath)), imports = {};
for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
	if (kind !== "function") throw new Error(`the kernel asks for a ${kind} import (${from}.${name})`);
	(imports[from] ??= {})[name] = () => { throw new Error(`the kernel called ${from}.${name}`); };
}
const instance = await WebAssembly.instantiate(module, imports);
const { memory, det_alloc } = instance.exports, det_handle = instance.exports[handle];
const encoder = new TextEncoder(), decoder = new TextDecoder();
const out = [];
for (const line of readFileSync(requestsPath, "utf8").split("\n").filter(Boolean)) {
	const bytes = encoder.encode(line);
	const ptr = det_alloc(bytes.length);
	new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
	const at = det_handle(ptr, bytes.length);
	const length = new DataView(memory.buffer).getUint32(at, true);
	out.push(decoder.decode(new Uint8Array(memory.buffer, at + 4, length)));
}
writeFileSync(outPath, `${out.join("\n")}\n`);
