// Run the same edits on each executable. The GUI binary must work as a pipe
// server (including on Windows), without opening the window or a renderer.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { cwd, targetDir } from "../kernel-build-env.mjs";

const [appPath, wasm] = process.argv.slice(2);
const win = process.platform === "win32";
const studio = resolve(appPath, ...(
	win ? ["CozyClay.exe"] : process.platform === "darwin" ? ["Contents/MacOS/cozyclay-app"] : []
));
const core = join(targetDir, "compact", win ? "cozykernel.exe" : "cozykernel");
const size = statSync(core).size;
console.log(`Standalone editing core ${(size / 1048576).toFixed(2)} MiB (${size} bytes)`);
assert.ok(size < 3 * 1048576, "a renderer or generator may have been linked into the editing core");

const requests = [];
function add(session, method, params = {}) {
	requests.push({ id: requests.length + 1, session, method, params });
}
for (const folder of ["fixtures", "fixtures-human"]) {
	for (const file of readdirSync(join(cwd, folder)).filter(f => f.endsWith(".cclayproject")).sort()) {
		add(file, "open", { text: readFileSync(join(cwd, folder, file), "utf8") });
		add(file, "doc");
		add(file, "inspect");
		add(file, "measure", { frames: [0, 24, 120, 239] });
	}
}

// Ten seconds of authored movement and camera cuts without asking a model for motion.
const script = readFileSync(join(cwd, "examples/platform.script"), "utf8");
const counter = readFileSync(join(cwd, "examples/counter.script"), "utf8");
for (const [form, text] of [["box", script], ["human", counter]]) {
	add(form, "new", { form });
	add(form, "patch", { ops: [{ op: "timeline", frameCount: 240 }] });
	add(form, "eval", { script: text });
	add(form, "measure", { frames: [0, 24, 96, 120, 239] });
	add(form, "doc");
	add(form, "tx", { action: "undo" });
	add(form, "tx", { action: "redo" });
	add(form, "doc");
}
function execute(program, args, input) {
	const result = spawnSync(program, args, { input, encoding: "utf8", windowsHide: true, timeout: 45000, maxBuffer: 32 * 1024 * 1024 });
	assert.equal(result.status, 0, result.error?.message ?? (result.stderr || result.stdout.slice(-500)));
	return result.stdout.trim();
}
const input = requests.map(request => JSON.stringify(request) + "\n").join("");
const expected = execute(studio, ["serve"], input);
const answers = expected.split("\n").map(line => JSON.parse(line));
assert.equal(answers.length, requests.length);
for (const [i, { ok, id, error }] of answers.entries()) {
	assert.equal(id, requests[i].id);
	assert.ok(ok, `${id}: ${JSON.stringify(error)}`);
}
for (const form of ["box", "human"]) {
	const docs = answers.filter((_, i) => requests[i].method === "doc" && requests[i].session === form);
	assert.deepEqual(docs[0].result.document, docs[1].result.document);
}
assert.equal(execute(core, ["serve"], input), expected);
for (const method of ["motion", "compile.open", "pose", "render"]) {
	const start = JSON.stringify({ session: "box", method: "new", params: { form: "box" } });
	const reply = execute(core, ["serve"], start + "\n" + JSON.stringify({ session: "box", method }) + "\n").split("\n").at(-1);
	assert.equal(JSON.parse(reply).error?.code, "UNSUPPORTED");
}

const tmp = mkdtempSync(join(tmpdir(), "cozyclay-core-"));
try {
	const out = join(tmp, "장면 01.cclayproject");
	execute(core, ["eval", "-", "--frames", "240", "--out", out], script);
	const before = readFileSync(out, "utf8");
	const invalid = spawnSync(core, ["eval", "-", "--out", out], { input: "cart = box(", windowsHide: true, timeout: 5000 });
	assert.equal(invalid.status, 1);
	assert.equal(readFileSync(out, "utf8"), before, "a rejected script cannot replace the previous project");
	const saved = JSON.parse(before);
	assert.deepEqual(saved, answers[requests.findIndex(r => r.method === "doc" && r.session === "box")].result.document);
	const opened = execute(studio, ["serve"], JSON.stringify({ method: "open", session: "saved", params: { path: out } }) + "\n");
	const { counts } = JSON.parse(opened).result;
	assert.equal(counts.shots, 2);
	assert.equal(counts.frames, 240);
	const { objects } = saved.scenes.scenes[0];
	const [cart, parcel] = objects;
	assert.equal(parcel.parent, cart.id);
	assert.deepEqual([parcel.x, parcel.y, parcel.z], [cart.x, cart.y + cart.height, cart.z]);
	const actorFile = join(tmp, "two actors.cclayproject");
	execute(core, ["eval", "-", "--form", "human", "--frames", "240", "--out", actorFile], counter);
	const cast = JSON.parse(readFileSync(actorFile, "utf8"));
	assert.deepEqual(cast, answers[requests.findIndex(r => r.method === "doc" && r.session === "human")].result.document);
	const { result } = JSON.parse(execute(core, ["summary", actorFile]));
	assert.equal(result.form, "human");
	assert.equal(result.counts.people, 2);
	assert.equal(result.counts.frames, 240);
	assert.equal(result.counts.shots, 3);
	assert.equal(result.counts.takes, 0);
	execute(core, ["eval", "-", "--doc", actorFile, "--out", actorFile], "wall = box(6, 3, 0.2, at=(0, -2))");
	assert.equal(JSON.parse(execute(core, ["summary", actorFile])).result.counts.objects, result.counts.objects + 1);
} finally {
	rmSync(tmp, { recursive: true, force: true });
}

if (wasm) {
	const module = new WebAssembly.Module(readFileSync(wasm));
	assert.deepEqual(WebAssembly.Module.imports(module), []);
	const api = new WebAssembly.Instance(module).exports;
	for (const [i, request] of requests.entries()) {
		const bytes = Buffer.from(JSON.stringify(request)), ptr = api.cc_alloc(bytes.length);
		new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes);
		const out = api.cc_handle(ptr, bytes.length);
		api.cc_free(ptr, bytes.length);
		const length = new DataView(api.memory.buffer).getUint32(out, true);
		const answer = JSON.parse(Buffer.from(api.memory.buffer, out + 4, length).toString());
		assert.deepEqual(answer, answers[i], `WebAssembly result differed at request ${request.id}`);
	}
}
console.log(`PASS standalone scene authoring, save and reload, ${answers.length} matching replies${wasm ? " including WebAssembly" : ""}`);
