import "./english.mjs";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { pickProjectFileForOpen, readProjectDocument, readProjectFile, PROJECT_VERSION } from "../src/project.js";
import { normalizeSceneSource, sourceDigest } from "../src/project-source.js";
import { createSource } from "../src/scene-node/source.js";
import { sourceDefaults, sourceUpdate } from "../src/scene-node/source-update.js";
import { decodeProject, saveProject } from "../src/scene-node/project-files.js";
import { programFor, resolveProjectSource } from "../src/scene-node/portable-source.js";
import { original, renamed, unrelated, projectName } from "./fixtures/portable-source.mjs";

const temp = mkdtempSync(join(tmpdir(), "cozyclay-"));
const old = globalThis.window;
const out = process.env.QA_PORTABLE_OUT ?? temp;
const incoming = process.env.QA_PORTABLE_IN;
if (process.env.QA_EXPECT_PLATFORM) assert.equal(process.platform, process.env.QA_EXPECT_PLATFORM);
mkdirSync(out, { recursive: true });
const local = join(out, projectName);
const files = new Map([["local", local], ["other", join(incoming ?? temp, projectName)], ["copy", join(temp, "copy.cclayproject")]]);
let token = "local", consent = false, prompts = 0, writes = 0, imports = 0;
const pick = async () => ({ token, name: basename(files.get(token)) });
globalThis.window = {
	confirm() { prompts++; return consent; },
	cozyclayHost: { projectFiles: {
		pickForOpen: pick, pickForSave: pick,
		read: async id => ({ text: readFileSync(files.get(id), "utf8") }),
		write: async (id, text) => { writeFileSync(files.get(id), text, "utf8"); writes++; },
	} },
};

const owned = [];
async function build(code, prior) {
	assert.ok([original, renamed, unrelated].includes(code), "only evaluate the test fixtures");
	const module = await import("data:text/javascript;base64," + Buffer.from(code).toString("base64"));
	const source = createSource(module.default, "en", new Map(), prior);
	source.program = normalizeSceneSource({ ...source.identities, code, sha256: await sourceDigest(code) });
	owned.push(source);
	return source;
}
function instantiate(saved) {
	imports++;
	return build(saved.code, saved);
}
async function open() {
	const handle = await pickProjectFileForOpen();
	return decodeProject({ file: await readProjectFile(handle), handle });
}
const check = (record, expected) => assert.deepEqual([record.x, record.rot, record.id], expected);
const save = (project, doc, program, handle) => saveProject(project, doc, { hierarchyWidth: 315 }, handle, () => {}, program);

try {
	const source = await build(original);
	const scene = source.createDocument();
	const first = scene.scenes[0];
	const previous = sourceDefaults(first);
	const ship = first.objects[0];
	Object.assign(ship, { x: 16, rot: 73, name: "항해 중" });
	first.objects.push({ ...ship, id: "copy", ...source.instances.duplicateFields(ship, [ship]), x: -5 });
	first.shotDocument.shots[0].camera.cameraRail[0].x = 4.125;
	const revision = await build(renamed, source.identities);
	const doc = sourceUpdate(previous, revision.createDocument().scenes[0])(scene);
	check(doc.scenes[0].objects[0], [16, 73, "three-ship"]);
	await save({ name: "Voyage" }, doc, revision.program);
	const bytes = readFileSync(local, "utf8");
	const raw = JSON.parse(bytes);
	assert.equal(raw.version, PROJECT_VERSION);
	assert.equal(raw.resources.sceneSource.code, renamed);
	assert.deepEqual(raw.resources.sceneSource.roots, [{ id: "three-ship", name: "freighter" }]);
	assert.equal(raw.resources.sceneSource.sha256, await sourceDigest(renamed));
	assert.equal(bytes.includes(temp), false);
	console.log("PASS", process.platform, "native host file write with CRLF, UTF-8 and a hand-edited rail", Buffer.byteLength(bytes), "bytes");

	const live = await build(unrelated);
	const current = await open();
	assert.equal(await resolveProjectSource(current, revision, instantiate), revision);
	assert.equal(prompts, 0);
	await assert.rejects(resolveProjectSource(current, live, instantiate), { name: "AbortError" });
	assert.equal(prompts, 1);
	assert.equal(imports, 0);
	assert.equal(globalThis.__portableShip.geometry.type, "SphereGeometry");
	assert.equal(readFileSync(local, "utf8"), bytes);
	const edited = structuredClone(raw);
	edited.resources.sceneSource.code += "// modified";
	await assert.rejects(resolveProjectSource(decodeProject({ file: { text: JSON.stringify(edited) } }), live, instantiate), /do not match/);
	assert.equal(prompts, 1);
	assert.equal(imports, 0);
	const broken = structuredClone(raw);
	const value = broken.resources.sceneSource;
	for (const bad of [null, { ...value, roots: [...value.roots, ...value.roots] }, { ...value, code: "한".repeat(1400000) }]) {
		broken.resources.sceneSource = bad;
		assert.equal(readProjectDocument(JSON.stringify(broken)).reason, "scene-source-invalid");
	}
	await assert.rejects(save({ name: "Lost" }, doc, null), /original scene/);
	assert.equal(writes, 1);
	assert.equal(programFor({ scenes: [{ id: "manual", objects: [] }] }, revision.program), undefined);
	assert.equal(programFor({ scenes: [{ id: "copy", objects: [doc.scenes[0].objects[1]] }] }, revision.program), revision.program);
	const older = structuredClone(raw);
	delete older.resources.sceneSource;
	older.version = 5;
	const v5 = decodeProject({ file: { text: JSON.stringify(older) }, handle: current.handle });
	await assert.rejects(resolveProjectSource(v5, { program: { ...live.program, id: "source-elsewhere" } }, instantiate), /original scene/);
	await assert.rejects(resolveProjectSource(v5, live, instantiate), { name: "AbortError" });
	consent = true;
	assert.equal(await resolveProjectSource(v5, revision, instantiate), revision);
	assert.equal(v5.handle, null);
	console.log("PASS cancellation, damaged or mismatched sources, plain projects and legacy copy protection");

	for (const sourceToken of incoming ? ["local", "other"] : ["local"]) {
		token = sourceToken;
		const opened = await open();
		assert.equal(opened.project.sceneSource.code, renamed);
		assert.equal(opened.project.workspaceLayout.hierarchyWidth, 315);
		const restored = await resolveProjectSource(opened, live, instantiate);
		assert.notEqual(restored, live);
		restored.restoreRails(opened.document);
		const row = opened.document.scenes[0], [main, clone] = row.objects;
		check(main, [16, 73, "three-ship"]);
		check(clone, [-5, 73, "copy"]);
		assert.equal(main.name, "항해 중");
		assert.equal(row.shotDocument.shots.length, 3);
		assert.equal(row.shotDocument.frameCount, 240);
		assert.equal(row.shotDocument.shots[0].camera.cameraRail[0].x, 4.125);
		const binding = restored.instances.bindingFor(main);
		assert.equal(binding, restored.instances.bindingFor(clone));
		const mesh = binding.content.children[0];
		assert.equal(mesh.name, "freighter");
		assert.deepEqual([mesh.geometry.type, mesh.children[0].geometry.type], ["BoxGeometry", "BoxGeometry"]);
		for (const f of [0, 97, 239, 11]) {
			restored.seek(f);
			assert.ok(Math.abs(mesh.position.y - (1.5 + Math.sin(f / 18))) < 1e-10);
		}
		token = "copy";
		main.x = 19;
		await save(opened.project, opened.document, restored.program);
		const copy = await open();
		check(copy.document.scenes[0].objects[0], [19, 73, "three-ship"]);
		assert.deepEqual(copy.project.sceneSource, opened.project.sceneSource);
		assert.equal(readFileSync(local, "utf8"), bytes);
		console.log("PASS", process.platform, sourceToken, "host file restored both meshes, copies, transforms, 3 shots and animation, re-saved and reopened");
	}
} finally {
	for (const source of owned) source.dispose();
	globalThis.window = old;
	delete globalThis.__portableShip;
	rmSync(temp, { recursive: true, force: true });
}
