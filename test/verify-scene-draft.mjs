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
// Three poses a cut tell whether its shot follows something that moves. This one does not, so no other frame is posed.
assert.deepEqual(poses, [0, 43, 71, 72, 129, 167, 168, 211, 239, 0]);
assert.equal(scene.shotDocument.frameCount, 240);
assert.deepEqual(shots.map(s => [s.name, s.startFrame, s.endFrame, s.camera.mode, s.cameraKeys.length]), [
	["샷 1", 0, 71, "rail", 72], ["Push", 72, 167, "rail", 96], ["샷 3", 168, 239, "rail", 72],
]);
for (const [i, shot] of shots.entries()) {
	const seen = f => samples.find(([frame]) => frame === f);
	assert.deepEqual(seen(shot.startFrame), [shot.startFrame, i, 0]);
	assert.deepEqual(seen(shot.endFrame), [shot.endFrame, i, 1]);
	const last = shot.cameraKeys.at(-1).framing;
	assert.equal(last.pos.x, i + 1);
	assert.equal(last.fovDeg, 38);
	assert.ok(Math.abs(last.rollDeg - 18 / Math.PI) < 1e-8);
}
poses.length = 0;
for (const f of [167, 72, 72, 70, 167]) source.seek(f);
assert.deepEqual(poses, [167, 72, 70, 167]);
{
	// A camera may read what frame() just moved: this one follows the car in its second cut only.
	const posed = [];
	const chase = createSource(({ group }) => {
		const car = group("Car");
		return { frames: 96, cuts: [0, 48], frame(f) { posed.push(f); car.position.x = f / 10; },
			shot: (f, cut) => [cut ? car.position.x + 3 : 1, 1, 8, cut ? car.position.x : 0, 1, 0] };
	});
	const [still, follow] = chase.createDocument().scenes[0].shotDocument.shots;
	assert.deepEqual(still.cameraKeys.map(key => key.framing.pos.x), [1, 1]);
	for (const { frame, framing } of follow.cameraKeys) assert.ok(Math.abs(framing.pos.x - (frame / 10 + 3)) < 1e-9);
	assert.equal(follow.cameraKeys.length, 48);
	assert.ok(posed.length < 3 * 2 + 48 + 4, "only the cut that follows is posed frame by frame");
	// Before the first cut is made there is nothing to follow, and a shot can still be made.
	const bare = createSource(({ group }) => { const car = group("Car"); return { frames: 48, cuts: [], frame(f) { car.position.x = f; }, shot: () => [1, 1, 8, 0, 1, 0] }; });
	assert.deepEqual(bare.createDocument().scenes[0].shotDocument.shots, []);
	assert.equal(bare.sampleShot("New", 0, 23).endFrame, 23);
}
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

const dense = 'const rust=mat("#874",.9),teal=mat("#477",.4);box(g,[1,2,3],rust,0,.5,0)';
assert.equal(replaceSource(dense, [["not there", "not there"], ["mat(", "mat("], ['"#477"', '"#588"']]), dense.replace("#477", "#588"),
	"text replaced by itself is no edit, found or not");
assert.equal(replaceSource(dense, [["#477", "#477"]]), dense);
assert.equal(replaceSource(dense, [['"#874",.9),teal', '"#963",.8),teal'], ["teal=mat(", "teal=mat(rust.color||"]]),
	dense.replace('"#874",.9', '"#963",.8').replace("teal=mat(", "teal=mat(rust.color||"), "neighbours may share text neither changes");
assert.throws(() => replaceSource(dense, [[".9),teal", ".8),teal"], ["teal=mat(", "cyan=mat("]]), /overlaps/, "one of them renames it");
assert.throws(() => replaceSource(dense, [["rust,0,.5,0", "rust,0,.6,0"], ["rust,0", "rust,1"]]), /overlaps/, "one holds the other");
assert.equal(replaceSource(dense, [["const rust", "const wood=rust;const rust"], ["wood=rust;", ""]]), dense.replace("const rust", "const const rust"),
	"text only the batch wrote can be corrected in the batch");
assert.throws(() => replaceSource(dense, [["rust=", "a=1,b=1,rust="], ["=1,", "=2,"]]), /Edit 2: .*ambiguous/);
assert.throws(() => replaceSource(dense, [["#874", "#111"], ["#111", "#222"], ["absent", ""]]), error => /Edit 3/.test(error.message) && error.missed.join() === "2");
assert.throws(() => replaceSource("({cos})=>{" + "x".repeat(200) + dense, [["const rust2=mat(\"#874\",.9)", ""]]), /Nearby source: .*rust=mat/,
	"the hint shows the likeliest place");
assert.throws(() => replaceSource(dense, [["cyl(g,[1,2,3],rust,0,.4,0)", ""]]), /Nearby source: .*box\(g,\[1,2,3\],rust,0,\.5,0\)/);

const kept = createEditSession();
const batch = [["#874", "#111"], [".5,0)", ".5,0,oak)"]];
const failed = kept({ revision: "rev", source: dense }, { edits: batch });
const code = () => /retry:"([a-f0-9]{12})"/.exec(kept.keep("rev", failed.source, new Error("oak is not defined")).message)[1];
const correct = edits => kept({ revision: "rev", source: dense }, { retry: code(), edits }).source;
assert.equal(correct([["oak", "2"]]), failed.source.replace("oak", "2"), "a correction applies to the kept version");
kept({ revision: "rev", source: dense }, { edits: batch });
assert.equal(correct([[".5,0)", ".7,0)"], ["#111", "#222"]]), dense.replace("#874", "#222").replace(".5,0)", ".7,0)"),
	"an edit sent again takes the place of the one that failed");
console.log("PASS edits without effect, shared context, text the batch wrote and a corrected batch are understood, two readings are refused");

const near = (x, y) => assert.ok(Math.abs(x - y) < 1e-6, x + " != " + y);
let camera, orbit, surface;
const target = [3, -4, 7], dims = [6, 2, 5];
const framed = createSource(api => {
	({ orbit, surface } = api);
	camera = new api.THREE.PerspectiveCamera(42, 16 / 9);
	return {
		camera, cuts: [0, 72, 168],
		shot(f, i, u) {
			camera.aspect = [16 / 9, 9 / 16, 1][i];
			return orbit(target, dims, f * .03, (u - .5) * Math.PI, 30 + i, u * .6, camera.aspect);
		},
	};
});
const rails = framed.createDocument().scenes[0].shotDocument.shots;
assert.deepEqual(rails.map(s => s.camera.mode), ["rail", "rail", "rail"]);
for (const f of [0, 71, 72, 82, 112, 167, 168, 223, 239, 38, 112]) {
	framed.seek(f);
	camera.updateMatrixWorld();
	let edge = 0;
	for (let i = 0; i < 8; i++) {
		const xyz = target.map((v, j) => v + dims[j] * (i & (1 << j) ? .5 : -.5));
		const p = camera.position.clone().fromArray(xyz).project(camera);
		assert.ok(Math.abs(p.z) < 1);
		edge = Math.max(edge, Math.abs(p.x), Math.abs(p.y));
	}
	near(edge, .88);
}
near(orbit([0, 0, 0], 4, 0, 0, 90)[2], 2);
near(orbit(camera.position.clone().set(2, 0, 0), 4, Math.PI / 2, 0, 90)[0], 4);
for (const size of [0, -1, [], [0, 0, 0], [2, 3, NaN]]) assert.throws(() => orbit(target, size), /size/);
assert.throws(() => orbit(target, 2, 0, 30), /radians/);
framed.dispose();
console.log("PASS rolled, top-down, portrait and wide shots retain perspective margins at the cut boundaries");

const wave = surface(16, 3, (u, v) => [u, v, 0]);
const { position, normal } = wave.attributes;
assert.equal(position.count, 68);
wave.computeBoundingSphere();
wave.computeBoundingBox();
const turn = 2 * Math.PI;
wave.update((u, v) => [Math.sin(turn * u), v, 4 + Math.cos(turn * u)]);
assert.equal(wave.attributes.position, position);
near(wave.boundingBox.max.z, 5);
near(wave.boundingSphere.center.z, 4);
for (let i = 0; i < position.count; i += 17) {
	for (const get of ["getX", "getY", "getZ"]) near(normal[get](i), normal[get](i + 16));
	assert.ok(normal.getZ(i) > .98);
}
wave.update();
near(wave.boundingBox.max.z, 0);
assert.throws(() => wave.update(() => [0, Infinity, 0]), /finite/);
assert.throws(() => surface(100000, 50000, () => []), /vertices/);
wave.dispose();
console.log("PASS surface reuses vertex buffers and refreshes normals, seams and cached bounds");

let releases = 0;
const lit = ({ scene, studio }) => {
	const texture = studio();
	texture.addEventListener("dispose", () => releases++);
	assert.equal(studio(2, .6), texture);
	assert.equal(scene.environment, texture);
	assert.equal(scene.environmentIntensity, 2);
	assert.equal(scene.environmentRotation.y, .6);
	assert.equal(scene.background, null);
	return { shot: () => [0, 0, 4, 0, 0, 0] };
};
const first = createSource(lit), next = createSource(lit);
assert.notEqual(first.scene.environment.image.data, next.scene.environment.image.data);
first.scene.environment = null;
first.dispose();
first.dispose();
assert.equal(releases, 1);
assert.throws(() => createSource(api => { lit(api); api.studio(-1); }), /intensity/);
assert.equal(releases, 2);
next.dispose();
assert.equal(releases, 3);
console.log("PASS revision-local softbox maps survive replacement and dispose once even when a build fails");

let skyDisposed = 0;
const fitted = createSource(({ THREE: T, sky, scene, span, group, mesh }) => {
	const noon = sky(0x999999, 0x0000ff, 0xff4400);
	assert.equal(scene.background, noon);
	const { data, width } = noon.image;
	assert.ok(data[0] > data[2] && data.at(-2) > data.at(-4));
	assert.deepEqual(data.slice(0, 4), data.slice((width - 1) * 4, width * 4));
	noon.addEventListener("dispose", () => skyDisposed++);
	sky(0xfedcba, 0x56789a).addEventListener("dispose", () => skyDisposed++);
	assert.equal(skyDisposed, 1);
	const parent = group("Anchor", scene, 1, 2, 3);
	assert.deepEqual(parent.position.toArray(), [1, 2, 3]);
	const part = mesh(parent, new T.BoxGeometry(1, 3, 1).translate(0, .5, 0), new T.MeshBasicMaterial(), 3, 2, 1, .4, 3, .1);
	assert.deepEqual(part.scale.toArray(), [.4, 3, .1]);
	const a = new T.Vector3(2, 0, 0), b = new T.Vector3();
	for (const end of [[3, 4, 8], [2, -7, 0], [2, 0, 0], [3, 4, 8]]) {
		assert.equal(span(part, a, end), part);
		part.updateMatrix();
		near(new T.Vector3(0, -1, 0).applyMatrix4(part.matrix).distanceTo(a), 0);
		near(new T.Vector3(0, 2, 0).applyMatrix4(part.matrix).distanceTo(b.fromArray(end)), 0);
		assert.equal(part.scale.x, .4);
		assert.equal(part.scale.z, .1);
	}
	assert.deepEqual(a.toArray(), [2, 0, 0]);
	assert.throws(() => span(part, a, [NaN, 1, 2]), /finite/);
	assert.throws(() => span(parent, a, b), /mesh/);
	scene.background = null;
	return { shot: () => [0, 0, 8, 0, 0, 0] };
});
fitted.dispose();
assert.equal(skyDisposed, 2);
console.log("PASS native placements preserve both contacts, sky backgrounds release on replacement and close");
