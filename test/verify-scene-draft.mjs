import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";
import { createEditSession, replaceSource } from "../bin/scene/changes.mjs";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

const poses = [], samples = [], draws = [];
function build({ THREE: T, scene, group, mesh, rand }) {
	const root = group("Rotor");
	const part = group("Part", root);
	const blade = mesh(part, new T.BoxGeometry(), new T.MeshBasicMaterial(), 4, 5, 6);
	assert.equal(root.parent, scene);
	assert.equal(blade.parent.parent, root);
	assert.ok(root.isGroup && blade.isMesh);
	assert.deepEqual(blade.position.toArray(), [4, 5, 6]);
	draws.push([rand(), rand()]);
	return {
		cuts: [0, { start: 72, name: "Push" }, 168],
		frame(f) {
			poses.push(f);
			part.rotation.x = f / 20;
		},
		shot(f, cut, u) {
			samples.push([f, cut, u]);
			return [cut + u, 1, 5, 0, 0, 0, 36 + 2 * u, 0.1];
		},
	};
}
const source = createSource(build, "ko");
const doc = source.createDocument();
const scene = doc.scenes[0], shots = scene.shotDocument.shots;
assert.deepEqual(scene.objects.map(e => e.name), ["Rotor"]);
assert.deepEqual(poses, [0]);
assert.equal(scene.shotDocument.frameCount, 240);
assert.deepEqual(shots.map(s => [s.name, s.startFrame, s.endFrame, s.camera.mode, s.cameraKeys.length]), [
	["샷 1", 0, 71, "rail", 72], ["Push", 72, 167, "rail", 96], ["샷 3", 168, 239, "rail", 72],
]);
for (const [i, shot] of shots.entries()) {
	assert.deepEqual(samples[shot.startFrame], [shot.startFrame, i, 0]);
	assert.deepEqual(samples[shot.endFrame], [shot.endFrame, i, 1]);
	const last = shot.cameraKeys.at(-1).framing;
	assert.equal(last.pos.x, i + 1);
	assert.equal(last.fovDeg, 38);
	assert.ok(Math.abs(last.rollDeg - 18 / Math.PI) < 1e-8);
}
for (const f of [167, 72, 72, 70, 167]) source.seek(f);
assert.deepEqual(poses, [0, 167, 72, 70, 167]);
assert.deepEqual(samples.at(-1), [167, 1, 1]);
const again = createSource(build);
assert.deepEqual(draws[0], draws[1]);
assert.notEqual(draws[0][0], draws[0][1]);
const restored = readSceneDocument(serializeSceneDocument(doc)).document;
const chinese = createSource(build, "zh");
chinese.localizeDefaults(restored, {});
assert.deepEqual(restored.scenes[0].shotDocument.shots.map(s => s.name), ["镜头 1", "Push", "镜头 3"]);
chinese.dispose();
again.localizeDefaults(restored, {});
assert.deepEqual(restored.scenes[0].shotDocument.shots.map(s => s.name), ["Shot 1", "Push", "Shot 3"]);
source.dispose();
again.dispose();
console.log("PASS compact scene, seeded geometry, editable rails, independent frame sampling and localized cuts");

const lens = createSource(({ THREE }) => ({
	camera: new THREE.PerspectiveCamera(51), frames: 96, fps: 48, cuts: [0, 48],
	shot(f, i, u) {
		return [f, i, u + 4, 0, 0, 0, ...(!i ? [26, 0.12] : [])];
	},
}));
const [a, b] = lens.createDocument().scenes[0].shotDocument.shots;
assert.deepEqual([a.startFrame, a.endFrame, b.startFrame, b.endFrame], [0, 23, 24, 47]);
assert.equal(a.cameraKeys.at(-1).framing.fovDeg, 26);
assert.equal(b.cameraKeys[0].framing.fovDeg, 51);
assert.ok(Math.abs(b.cameraKeys[0].framing.rollDeg ?? 0) < 1e-9);
assert.equal(b.cameraKeys.at(-1).framing.pos.x, 94);
lens.dispose();
function invalid(opts, pattern) {
	let draft;
	try {
		assert.throws(() => {
			draft = createSource(() => ({ shot: () => [0, 0, 5, 0, 0, 0], ...opts }));
			draft.createDocument();
		}, pattern);
	} finally { draft?.dispose(); }
}
for (const cuts of [[1], [0, 0], [0, -1], [0, 2.5], [0, 240], [0, 50, 49]]) invalid({ cuts }, /Start cuts/);
invalid({ fps: 120, cuts: [0, 1] }, /Start cuts/);
invalid({ cameraFrame() {} }, /not both/);
invalid({ camera: {} }, /perspective/);
invalid({ frames: 30000 }, /28800/);
invalid({ shot: () => [1, 2, 3, 0, 0, NaN] }, /shot at frame 0/);
invalid({ shot: () => [1, 2, 3, 0, 0, 0, 180] }, /field of view/);
console.log("PASS frame-rate conversion, default lens reset across cuts and invalid shot diagnostics");

const js = "let speed=3, scale=2;\r\nlet name='그림';";
assert.equal(replaceSource(js, [["speed=3", "scale=2"], { find: "scale=2", replace: "speed=3" }, ["그림", "$&"]]),
	"let scale=2, speed=3;\r\nlet name='$&';");
assert.throws(() => replaceSource("aaaa", [["aaa", "z"]]), /ambiguous/);
assert.throws(() => replaceSource(js, [["speed=7", "a"], ["let ", "b"]]), /Edit 1: .*Nearby source: .*speed=3.*\nEdit 2: .*ambiguous/);
assert.throws(() => replaceSource("x".repeat(100000) + js, Array(64).fill(["speed=4", "z"])),
	error => error.message.length < 1250 && error.message.includes("speed=3") && !error.message.includes("Edit 4"));
assert.throws(() => replaceSource(js, [["speed=3", "a"], ["speed", "b"]]), /overlaps/);
assert.throws(() => replaceSource(js, [["", "a"]]), /non-empty/);
assert.throws(() => replaceSource(js, [["speed"]]), /find, replace/);
console.log("PASS short edits use original source, reject overlaps and bound the correction context");

const prepare = createEditSession();
const original = { revision: "rev", source: js };
let token;
function remember() {
	const edits = [["speed=3", "speed=7"], ["scale=8", "scale=10"]];
	assert.throws(() => prepare(original, { edits }), error => {
		token = error.message.match(/retry:"([a-f0-9]{12})"/)[1];
		return true;
	});
	edits[0][1] = "speed=9";
	return { retry: token, edits: [["scale=2", "scale=5"]] };
}
const correction = remember();
assert.throws(() => createEditSession()(original, correction), /Expired/);
assert.throws(() => prepare({ ...original, revision: "other" }, correction), /Expired/);
assert.equal(prepare(original, correction).source, js.replace("speed=3", "speed=7").replace("scale=2", "scale=5"));
assert.throws(() => prepare(original, correction), /Expired/);
const conflict = remember();
assert.throws(() => prepare(original, { ...conflict, edits: [["speed", "x"]] }), /overlaps/);
const superseded = remember();
prepare(original, { edits: [["speed", "rate"]] });
assert.throws(() => prepare(original, superseded), /Expired/);
console.log("PASS retry only failed literals in the same session and revision, rechecking the whole batch");
