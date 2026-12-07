// The measure lane's own native-against-WASM check, wider than tools/same-surfaces.mjs: for every document of a
// corpus (crates/cc-measure/tools/corpus.mjs), `measure` and `render` of the plan, of each shot at its first, middle
// and last frame, and a sheet, through `cozykernel serve` and through the WASM module. Run from native/kernel after
// both release builds:
//   node crates/cc-render/tools/same-pixels.mjs <corpus dir> [documents=60]
import { readFileSync, readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const [dir, limit = "60"] = process.argv.slice(2);
const names = readdirSync(dir).filter(f => f.endsWith(".cclayproject")).sort().slice(0, Number(limit));
const calls = [];
for (const name of names) {
	const document = JSON.parse(readFileSync(join(dir, name), "utf8"));
	const session = name;
	calls.push({ method: "open", session, params: { document } }, { method: "measure", session, params: { frames: [5, 77] } }, { method: "render", session, params: { view: "plan", width: 160, height: 90 } });
	for (const shot of document.scenes.scenes[0].shotDocument?.shots ?? []) {
		for (const frame of [shot.startFrame, Math.round((shot.startFrame + shot.endFrame) / 2), shot.endFrame]) calls.push({ method: "render", session, params: { shot: shot.id, frame, width: 192, height: 108 } });
		calls.push({ method: "render", session, params: { view: "sheet", shot: shot.id, frames: [shot.startFrame, shot.endFrame], width: 256, height: 96 } });
	}
	calls.push({ method: "close", session });
}
const lines = calls.map((call, id) => JSON.stringify({ id, ...call }));
const native = spawnSync(join(root, "target/release/cozykernel"), ["serve"], { input: `${lines.join("\n")}\n`, encoding: "utf8", maxBuffer: 1 << 30 });
if (native.status !== 0) throw new Error(`cozykernel serve ended with ${native.status}: ${native.stderr}`);
const nativeOut = native.stdout.trimEnd().split("\n");
const bytes = readFileSync(join(root, "target/wasm32-unknown-unknown/release/cc_wasm.wasm"));
const { exports: wasm } = await WebAssembly.instantiate(new WebAssembly.Module(bytes), {});
const encoder = new TextEncoder(), decoder = new TextDecoder();
const handle = line => {
	const b = encoder.encode(line), ptr = wasm.cc_alloc(b.length);
	new Uint8Array(wasm.memory.buffer, ptr, b.length).set(b);
	const out = wasm.cc_handle(ptr, b.length);
	wasm.cc_free(ptr, b.length);
	const n = new DataView(wasm.memory.buffer).getUint32(out, true);
	return decoder.decode(new Uint8Array(wasm.memory.buffer, out + 4, n));
};
let different = 0, renders = 0, measures = 0, errors = 0;
lines.forEach((line, i) => {
	const w = handle(line), n = nativeOut[i];
	const method = calls[i].method;
	if (w !== n) { different += 1; if (different <= 3) console.log(`different: ${line.slice(0, 120)}`); }
	const r = JSON.parse(n);
	if (!r.ok) { errors += 1; if (errors <= 5) console.log(`error: ${method} ${JSON.stringify(calls[i].params ?? {}).slice(0, 80)}: ${r.error.code} ${r.error.message}`); }
	else if (method === "render") renders += 1;
	else if (method === "measure") measures += 1;
});
console.log(`same-pixels: ${names.length} documents, ${lines.length} calls (${renders} pictures, ${measures} measures answered), ${different} different, ${errors} errors`);
