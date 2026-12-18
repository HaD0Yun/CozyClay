// Human projects through the native binary and through the WASM module: the same response lines (CONTRACT.md 14).
// Run from native/kernel after both builds (cargo build --release -p cc-cli; cargo build --release -p cc-wasm
// --target wasm32-unknown-unknown):
//   node crates/cc-measure/tools/body-surfaces.mjs [<corpus dir> [count=60]]
// The calls per document: open, measure, inspect unmeasured, measure with extra frames, render a frame, close; each
// human fixture also with a keyed shot of its figures added (the camera facts of rig figures), and the first `count`
// documents of a body corpus (tools/body-corpus.mjs).
import { readFileSync, readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";

const root = process.cwd();
const [corpus = "", countArg = "60"] = process.argv.slice(2);
const docs = [];
const fixtures = join(root, "fixtures-human");
for (const f of readdirSync(fixtures).filter(f => f.endsWith(".cclayproject")).sort()) {
	const document = JSON.parse(readFileSync(join(fixtures, f), "utf8"));
	docs.push([f, document]);
	const scene = document.scenes.scenes[0], subjects = scene.stage.characters.map(c => c.id), last = (scene.shotDocument?.frameCount ?? 360) - 1;
	const shot = { id: "shot-k1", name: "s", startFrame: 0, endFrame: last, subjectIds: subjects, cameraKeys: [{ id: "camera-key-k1", frame: 0, framing: { pos: { x: 0.5, y: 1.2, z: 6 }, yaw: 0, pitch: -0.05, fovDeg: 40 } }, { id: "camera-key-k2", frame: last, framing: { pos: { x: 3, y: 1.6, z: 4 }, yaw: 0.6, pitch: -0.1, fovDeg: 30 } }], camera: { mode: "keys" } };
	const shotted = structuredClone(document);
	shotted.scenes.scenes[0].shotDocument = { ...(scene.shotDocument ?? { version: 8, waypoints: [] }), frameCount: last + 1, shots: [shot] };
	docs.push([`${f} with a shot`, shotted]);
}
if (corpus) for (const f of readdirSync(corpus).filter(f => f.endsWith(".cclayproject")).sort().slice(0, Number(countArg))) docs.push([f, JSON.parse(readFileSync(join(corpus, f), "utf8"))]);

const calls = [];
docs.forEach(([, document], n) => {
	const session = `d${n}`;
	calls.push(
		{ method: "open", session, params: { document } },
		{ method: "measure", session },
		{ method: "inspect", session, params: { topic: "unmeasured" } },
		{ method: "measure", session, params: { frames: [1, 17, 50] } },
		{ method: "render", session, params: { view: "plan", width: 320, height: 180 } },
		{ method: "close", session },
	);
});
const lines = calls.map((call, id) => JSON.stringify({ id, ...call }));
const native = spawnSync(join(root, "target/release/cozykernel"), ["serve"], { input: `${lines.join("\n")}\n`, encoding: "utf8", maxBuffer: 1 << 30 });
if (native.status !== 0) throw new Error(`cozykernel serve ended with ${native.status}: ${native.stderr}`);
const nativeOut = native.stdout.trimEnd().split("\n");
const { exports: wasm } = await WebAssembly.instantiate(new WebAssembly.Module(readFileSync(join(root, "target/wasm32-unknown-unknown/release/cc_wasm.wasm"))), {});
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
let different = 0, failed = 0, facts = 0, bodyFacts = 0;
for (let i = 0; i < lines.length; i++) {
	if (nativeOut[i] !== wasmOut[i]) { different++; console.log(`DIFFERENT call ${i} (${calls[i].method} ${docs[Math.floor(i / 6)][0]}):\n  native ${String(nativeOut[i]).slice(0, 300)}\n  wasm   ${wasmOut[i].slice(0, 300)}`); }
	const answer = JSON.parse(wasmOut[i]);
	if (!answer.ok) { failed++; console.log(`error: ${calls[i].method} ${docs[Math.floor(i / 6)][0]}: ${wasmOut[i].slice(0, 200)}`); }
	if (calls[i].method === "measure" && answer.ok) { facts += answer.result.facts.length; bodyFacts += answer.result.facts.filter(f => ["pose", "travel", "floor", "inside", "contact"].includes(f.kind)).length; }
}
console.log(`body-surfaces: ${docs.length} documents, ${lines.length} calls, ${different} different, ${failed} errors; ${facts} facts measured (${bodyFacts} body facts)`);
process.exit(different ? 1 : 0);
