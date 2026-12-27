#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { shotBlockGeometry } from "../src/motion/timeline-coordinates.js";
import { frameReadout, layoutCameraKeys, shotStripStyle } from "../src/scene-node/camera-keys.js";
import { stripFrames, thumbnailSize } from "../src/scene-node/filmstrip.js";
import { createSource } from "../src/scene-node/source.js";
import { normalizeSceneObject } from "../src/scene-objects.js";
import { WORLD } from "../src/world-scale.js";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

const html = readFileSync(new URL("../scene/index.html", import.meta.url), "utf8");
assert.match(html, /<html[^>]*data-theme="dark"/);
assert.match(html, /<meta name="color-scheme" content="dark"/);
assert.doesNotMatch(html, /data-theme="light"|localStorage/);
assert.match(html, /<title>CozyClay<\/title>/);
console.log("PASS scene uses dark colours before scripts load");

// The node shares Studio's layout, but must override its translucent surfaces.
const palette = readFileSync(new URL("../src/scene-node/accents.css", import.meta.url), "utf8");
const cuts = ["camera-keys", "filmstrip"].map(name => readFileSync(new URL(`../src/scene-node/${name}.css`, import.meta.url), "utf8")).join("\n");
for (const token of ["glass-blur", "panel-shadow", "panel-shadow-inset", "panel-shadow-outer", "capsule-shadow"]) {
	assert.match(palette, new RegExp(`--${token}:\\s*none;`));
}
assert.doesNotMatch(palette + cuts, /(?:background(?:-image)?|--[\w-]+):[^;]*gradient\(/);
console.log("PASS scene panels and camera cuts use flat fills");

// Images represent the span under them. Even at extreme zoom, a strip
// can't include a neighbour's frames or allocate one canvas per frame.
const reveal = { startFrame: 56, endFrame: 163 };
assert.deepEqual(stripFrames(reveal, 54, 30, 16 / 9), [110]);
assert.deepEqual(stripFrames(reveal, 373, 148, 16 / 9), [83, 137]);
assert.deepEqual(stripFrames(reveal, 0, 38, 16 / 9), []);
assert.deepEqual(stripFrames({ startFrame: 19, endFrame: 19 }, 800, 25, 1), [19]);
for (const aspect of [9 / 16, 1, 4 / 3, 16 / 9, 2.39]) {
	for (const height of [24, 44, 130, 296]) {
		const size = thumbnailSize(aspect, height);
		assert.ok(Math.abs(size.width / size.height - aspect) < .01);
		assert.ok(Math.max(size.width, size.height) <= 577);
		for (const width of [44, 300, 1600, 24000]) {
			const samples = stripFrames(reveal, width, height, aspect);
			assert.ok(samples.length && samples.length <= 64);
			assert.ok(samples.every((f, i) => f > (samples[i - 1] ?? 55) && f <= 163));
		}
	}
}
console.log("PASS filmstrips sample inside each cut at bounded resolution");

// Frame ranges are inclusive. The strip meets at cuts without filling
// unassigned frames, or extending past either end of the ruler.
const spans = [[0, 55], [56, 163], [165, 238], [239, 239]].map(([startFrame, endFrame]) => ({ startFrame, endFrame }));
for (const count of [240, 480]) {
	const bars = spans.map((_, index) => shotStripStyle(shotBlockGeometry(spans, index, 240, count), count));
	const left = index => bars[index]["--tl-f-start"] * (count - 1);
	const right = index => bars[index]["--tl-f-end"] * (count - 1);
	assert.equal(left(0), 0);
	assert.ok(Math.abs(right(0) - left(1)) < 1e-8);
	assert.ok(Math.abs(left(2) - right(1) - 1) < 1e-8);
	assert.ok(Math.abs(right(2) - left(3)) < 1e-8);
	assert.ok(right(3) > left(3) && right(3) <= count - 1);
}
console.log("PASS camera strip preserves cuts, real gaps and ruler edges");

// A label must not leave a partial digit from an adjacent tick behind.
assert.equal(frameReadout(97, 240, 829).covers(100), true);
assert.equal(frameReadout(97, 240, 829).covers(80), false);
assert.equal(frameReadout(97, 240, 0), null);
for (const width of [464, 612, 829, 988, 24000]) {
	for (const f of [0, 1, 97, 238, 239]) {
		const { left, width: size } = frameReadout(f, 240, width).style;
		const x = f * width / 239;
		assert.ok(left >= size / 2 && left + size / 2 <= width);
		assert.ok(Math.abs(left - x) <= size / 2);
	}
}
console.log("PASS current frame stays in the ruler and clear of adjacent numbers");

// Dense keys are a visual group, not a change to the shot document.
const frames = [100, 20, 36, 37, 38, 39, 40, 62, 0];
const cut = { startFrame: 0, endFrame: 100, cameraKeys: frames.map(frame => ({ frame })) };
const dense = layoutCameraKeys(cut, 1.7);
assert.equal(dense.filter(marker => marker.grouped).length, 5);
assert.equal(dense.filter(marker => marker.style["--cam-run"]).length, 1);
assert.deepEqual(cut.cameraKeys.map(key => key.frame), frames);
assert.equal(layoutCameraKeys(cut, 16).some(marker => marker.grouped), false);
for (const pitch of [0.47, 1.7, 2, 5, 16]) {
	const markers = layoutCameraKeys(cut, pitch);
	assert.deepEqual(markers.map(m => m.key.frame), [...frames].sort((a, b) => a - b));
	let end = 0;
	for (const { key, style } of markers) {
		const x = parseFloat(style.left), width = parseFloat(style.width);
		const centre = x + parseFloat(style["--cam-offset"]);
		assert.ok(x >= end);
		assert.ok(centre > 0 && centre < cut.endFrame * pitch);
		if (pitch >= 1) assert.ok(width >= 1 && centre >= x && centre < x + width);
		if (key.frame === 38) assert.equal(centre, Math.round(38 * pitch));
		end = x + width;
	}
}
assert.deepEqual(layoutCameraKeys({ startFrame: 0, endFrame: 23 }, 1), []);
assert.equal(layoutCameraKeys({ startFrame: 3, endFrame: 3, cameraKeys: [{ frame: 3 }] }, 3)[0].style.width, "1px");
console.log("PASS camera keys stay ordered and selectable across timeline widths");

function makeScene({ THREE }) {
	const scene = new THREE.Scene();
	const camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 300);
	const root = new THREE.Group();
	root.name = "오브젝트";
	root.position.set(3, 1, 0);
	const mesh = new THREE.Mesh(new THREE.BoxGeometry(2, 1, 1));
	root.add(mesh);
	const background = new THREE.Group();
	background.name = "background";
	background.userData.locked = true;
	scene.add(root, background);
	return {
		scene, camera, id: "demo", fps: 48, frames: 96, poster: 24,
		cuts: [{ name: "First", start: 0, keys: [16] }, { name: "Second", start: 48 }],
		frame(f, viewFrame, cut) {
			root.position.x = 3 + f / 12;
			mesh.visible = f < 48;
			camera.position.set(viewFrame, cut, 12);
		},
	};
}

const source = createSource(makeScene);
const doc = source.createDocument();
const [scene] = doc.scenes;
const [root] = scene.objects;
assert.equal(source.poster, 12);
assert.equal(source.world.cameraFar, Math.max(300, WORLD.cameraFar));
assert.equal(createSource(args => ({ ...makeScene(args), camera: undefined })).world, WORLD);
assert.equal(scene.stage.floor, false);
assert.deepEqual(scene.stage.characters, []);
assert.deepEqual(scene.objects.map(o => o.name), ["오브젝트"]);
assert.equal(source.scene.children[0].name, "background");
assert.equal(scene.shotDocument.frameCount, 48);
assert.deepEqual(scene.shotDocument.shots.map(s => [s.startFrame, s.endFrame]), [[0, 23], [24, 47]]);
assert.deepEqual(scene.shotDocument.shots[0].cameraKeys.map(k => k.frame), [0, 8, 23]);
assert.deepEqual(scene.shotDocument.shots[1].cameraKeys[0].framing.pos, { x: 48, y: 1, z: 12 });
assert.equal(source.selectionFor(scene), "camera");
assert.equal(source.applies("unrelated", []), false);
console.log("PASS free-form source, native cuts and frame-rate conversion");

const instances = source.instances;
const binding = instances.bindingFor(root);
const original = instances.instance(binding, root.id);
const unmount = original.mount();
const copy = normalizeSceneObject({ ...root, id: "copy", ...instances.duplicateFields(root, [root]), x: 6 });
assert.equal(copy.name, "오브젝트 2");
assert.equal(root.x, 3);
assert.equal(instances.bindingFor(copy), binding);
assert.equal(normalizeSceneObject({ ...root, sourceRoot: "https://example.invalid" }).sourceRoot, undefined);
const duplicate = instances.instance(binding, copy.id);
const remove = duplicate.mount();
assert.notEqual(duplicate.content, original.content);
const a = original.content.children[0], b = duplicate.content.children[0];
assert.equal(a.position.x, 5);
assert.equal(a.children[0].geometry, b.children[0].geometry);
source.seek(30);
assert.equal(b.position.x, 8);
assert.equal(b.children[0].visible, false);
unmount();
assert.equal(instances.bounds(root.id), undefined);
source.seek(source.poster);
assert.equal(b.position.x, 5);
assert.equal(b.children[0].visible, true);
assert.ok(instances.bounds(copy.id).reach >= 1);
remove();
assert.equal(instances.bounds(copy.id), undefined);
scene.objects = [copy];
const restored = readSceneDocument(serializeSceneDocument(doc));
assert.equal(restored.status, "valid");
const [saved] = restored.document.scenes[0].objects;
assert.equal(saved.x, 6);
assert.equal(createSource(makeScene).instances.bindingFor(saved).record.id, root.id);
console.log("PASS duplicate, seek, focus, removal and restore without the original");

assert.throws(() => createSource(args => ({ ...makeScene(args), fps: 0 })), /frame rate/);
const again = more => createSource(args => {
	const source = makeScene(args), first = source.scene.children[0], copy = first.clone();
	first.userData.cozyId ??= "first";
	copy.userData.cozyId = first.userData.cozyId;
	source.scene.add(Object.assign(copy, more));
	return source;
}).identities.roots;
const repeated = again({});
assert.equal(repeated.at(-1).name, repeated[0].name + " 2");
assert.equal(new Set(repeated.map(row => row.id)).size, repeated.length);
assert.throws(() => again({ name: "Another" }), /Duplicate Three.js root ID/);
console.log("PASS invalid or ambiguous sources are refused");

// Simulate a save from the release that seeded Korean names, then switch
// languages without resetting the edited document or translating user text.
function localized(args) {
	const { label } = args;
	const seed = makeScene(args);
	seed.title = label("Harbor", "항구", "港口");
	seed.scene.children[0].userData.label = label("Ship", "배", "船");
	seed.cuts[0].name = label("Arrival", "도착", "抵达");
	seed.cuts[1].name = label("Departure", "출항", "离港");
	return seed;
}
const korean = createSource(localized, "ko");
const legacy = readSceneDocument(serializeSceneDocument(korean.createDocument())).document;
const project = { name: "항구", castStyle: "hybrid" };
const first = legacy.scenes[0];
const ship = first.objects[0];
ship.x = 14;
first.objects.push({ ...ship, id: "copy", ...korean.instances.duplicateFields(ship, [ship]) });
first.objects.push({ id: "unbound", renderer: "box", name: "배" });
first.shotDocument.shots[1].name = "내가 쓴 제목";
const keys = structuredClone(first.shotDocument.shots[0].cameraKeys);
const english = createSource(localized, "en");
english.localizeDefaults(legacy, project);
assert.deepEqual(project, { name: "Harbor", castStyle: "hybrid" });
assert.equal(first.name, "Harbor");
assert.deepEqual(first.objects.map(o => o.name), ["Ship", "Ship 2", "배"]);
assert.deepEqual(first.shotDocument.shots.map(s => s.name), ["Arrival", "내가 쓴 제목"]);
assert.deepEqual(first.shotDocument.shots[0].cameraKeys, keys);
assert.equal(ship.x, 14);
project.name = "내 프로젝트";
first.name = "내 장면";
ship.name = "도착";
createSource(localized, "zh").localizeDefaults(legacy, project);
assert.equal(project.name, "내 프로젝트");
assert.equal(first.name, "내 장면");
assert.deepEqual(first.objects.map(o => o.name), ["도착", "船 2", "배"]);
assert.deepEqual(first.shotDocument.shots.map(s => s.name), ["抵达", "내가 쓴 제목"]);
first.id = "unrelated";
project.name = "Harbor";
korean.localizeDefaults(legacy, project);
assert.equal(project.name, "Harbor");
assert.equal(first.objects[1].name, "船 2");
console.log("PASS language follows the source defaults and preserves user edits");
