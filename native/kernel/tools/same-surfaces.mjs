// The same calls through the native binary and through the WASM module must give the same response lines
// (CONTRACT.md, "Determinism"). Run from native/kernel after both builds:
//   cargo build --release -p cc-cli
//   cargo build --release -p cc-wasm --target wasm32-unknown-unknown
//   node tools/same-surfaces.mjs
// The calls: every fixture opened, read back, its script evaluated on a new project, measured and drawn. A call
// whose body is not built yet answers NOT_BUILT on both surfaces, which is equal too; the summary counts them, so
// "all equal" is never read as "all built".
import { readFileSync, readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const fixtures = join(root, "fixtures");
const names = readdirSync(fixtures).filter(f => f.endsWith(".cclayproject")).map(f => f.slice(0, -13)).sort();

const calls = [{ method: "version" }];
for (const name of names) {
	const document = JSON.parse(readFileSync(join(fixtures, `${name}.cclayproject`), "utf8"));
	const script = readFileSync(join(fixtures, "scripts", `${name}.script`), "utf8");
	calls.push(
		{ method: "open", session: name, params: { document } },
		{ method: "doc", session: name },
		{ method: "inspect", session: name, params: { topic: "unmeasured" } },
		{ method: "measure", session: name },
		{ method: "render", session: name, params: { view: "plan", width: 320, height: 180 } },
		{ method: "render", session: name, params: { frame: 0, width: 320, height: 180 } },
		{ method: "new", session: `${name}-new`, params: { form: "box" } },
		{ method: "eval", session: `${name}-new`, params: { script } },
		{ method: "doc", session: `${name}-new` },
		{ method: "measure", session: `${name}-new` },
		{ method: "tx", session: `${name}-new`, params: { action: "undo" } },
		{ method: "doc", session: `${name}-new` },
		{ method: "close", session: name },
	);
}
const lines = calls.map((call, id) => JSON.stringify({ id, ...call }));

const native = spawnSync(join(root, "target/release/cozykernel"), ["serve"], { input: `${lines.join("\n")}\n`, encoding: "utf8", maxBuffer: 1 << 28 });
if (native.status !== 0) throw new Error(`cozykernel serve ended with ${native.status}: ${native.stderr}`);
const nativeOut = native.stdout.trimEnd().split("\n");

const wasmBytes = readFileSync(join(root, "target/wasm32-unknown-unknown/release/cc_wasm.wasm"));
const imports = WebAssembly.Module.imports(new WebAssembly.Module(wasmBytes));
if (imports.length) throw new Error(`the WASM module must import nothing; it imports ${imports.map(i => `${i.module}.${i.name}`).join(", ")}`);
const { exports: wasm } = await WebAssembly.instantiate(new WebAssembly.Module(wasmBytes), {});
const encoder = new TextEncoder(), decoder = new TextDecoder();
function handle(line) {
	const bytes = encoder.encode(line), ptr = wasm.cc_alloc(bytes.length);
	new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
	const out = wasm.cc_handle(ptr, bytes.length);
	wasm.cc_free(ptr, bytes.length);
	const length = new DataView(wasm.memory.buffer).getUint32(out, true);
	return decoder.decode(new Uint8Array(wasm.memory.buffer, out + 4, length));
}
const wasmOut = lines.map(handle);

let different = 0, notBuilt = 0, failed = 0;
for (let i = 0; i < lines.length; i++) {
	if (nativeOut[i] !== wasmOut[i]) { different++; console.log(`DIFFERENT call ${i} (${calls[i].method} ${calls[i].session ?? ""}):\n  native ${String(nativeOut[i]).slice(0, 300)}\n  wasm   ${wasmOut[i].slice(0, 300)}`); }
	if (wasmOut[i].includes('"code":"NOT_BUILT"')) notBuilt++;
	else if (wasmOut[i].includes('"ok":false')) failed++;
}
console.log(`same-surfaces: ${lines.length} calls, ${different} different, ${notBuilt} not built yet, ${failed} other errors, ${lines.length - notBuilt - failed} answered`);
process.exit(different ? 1 : 0);
