import assert from "node:assert/strict";
import * as T from "three";
import { createSource } from "../src/scene-node/source.js";
import { shotInspector } from "../src/scene-node/shot-inspection.js";
import { createSketchColors } from "../src/scene-node/sketch.js";
import { renderPass } from "../src/render-passes.js";

function disposed(resource) {
	let calls = 0;
	resource.addEventListener("dispose", () => calls++);
	return () => assert.equal(calls, 1);
}

const camera = new T.PerspectiveCamera(45, 1, .1, 400);
camera.position.z = 10;
camera.updateMatrixWorld();
const scene = new T.Scene(), group = new T.Group(), sun = new T.DirectionalLight();
const floor = new T.Mesh(new T.PlaneGeometry(10, 10));
group.name = "Moving";
scene.add(group, sun, floor);
let create, first, second, stone, smoke, plain;
const source = createSource(({ material, contactShadow, shadows }) => {
	plain = material(0x987321, { metalness: .2 });
	stone = material(0xff5511, { grain: .45, roughness: .8 });
	smoke = material(0xd5b79a, { soft: true, opacity: .3 });
	const rock = new T.Mesh(new T.BoxGeometry(), stone);
	const dust = new T.Mesh(new T.SphereGeometry(.25), smoke);
	group.add(rock, dust);
	assert.throws(() => material(0, { grain: -1 }), /grain/);
	assert.throws(() => contactShadow(group, 1, NaN), /radii/);
	assert.throws(() => shadows(new T.PointLight(), group), /DirectionalLight/);
	create = contactShadow;
	first = contactShadow(group, 2, 3);
	second = contactShadow(group, 4, 5, .25);
	second.position.set(80, .01, 0);
	contactShadow(scene);
	shadows(sun, [group], floor);
	const follow = sun.shadow.updateMatrices;
	shadows(sun, group);
	assert.equal(sun.shadow.updateMatrices, follow);
	assert.ok(sun.castShadow && rock.castShadow && rock.receiveShadow);
	assert.ok(!dust.castShadow && !floor.castShadow && floor.receiveShadow);
	const rough = material(0x443322, { grain: .9, grainScale: .25 });
	assert.equal(rough.grainMap, stone.grainMap);
	assert.equal(rough.customProgramCacheKey(), stone.customProgramCacheKey());
	assert.notEqual(rough.customProgramCacheKey(), smoke.customProgramCacheKey());
	return {
		scene, camera, frames: 24, cameraFrame() {},
		frame(f) {
			first.position.x = f;
			first.scale.setScalar(f === 3 ? 0 : 1);
			first.visible = f !== 4;
			first.opacity = f === 1 ? 0 : .75;
			second.visible = f < 2;
		},
	};
});
assert.equal(plain.constructor, T.MeshStandardMaterial);
assert.equal(plain.metalness, .2);
assert.ok(!plain.grainMap && !smoke.grainMap);
assert.ok(smoke.transparent && !smoke.depthWrite && smoke.opacity === .3);
assert.ok(stone.isMeshStandardMaterial && stone.roughness === .8 && stone.grainMap.isData3DTexture);
const copy = stone.clone();
assert.equal(copy.grainMap, stone.grainMap);
assert.equal(copy.grain, stone.grain);
assert.equal(copy.customProgramCacheKey(), stone.customProgramCacheKey());
copy.dispose();

// A numeric edge hint on a solid must not switch off depth writes. The
// draw order of overlapping stones changes as the camera passes them.
const depth = createSource(({ scene, mesh, material, shadows }) => {
	const wall = material(0x575763, { grain: .32, mottle: 0x41414b, soft: .025 });
	const curb = material(0x999183, { soft: .022 });
	const solid = material(0x999183, { soft: true, transparent: false });
	for (const block of [wall, curb, solid]) {
		assert.ok(!block.transparent && block.depthWrite && !block.soft);
	}
	const clone = wall.clone();
	assert.equal(clone.customProgramCacheKey(), wall.customProgramCacheKey());
	assert.ok(!clone.transparent && clone.depthWrite && !clone.soft);
	clone.dispose();
	const dust = material(0xffcc88, { soft: .65, transparent: true, opacity: .25 });
	assert.ok(dust.soft && dust.transparent && !dust.depthWrite && dust.opacity === .25);
	const overlay = material(0xaaaaaa, { grain: .2, depthWrite: false });
	assert.equal(overlay.depthWrite, false);
	const box = mesh(scene, new T.BoxGeometry(), wall);
	const key = new T.DirectionalLight();
	scene.add(key);
	shadows(key, box);
	assert.ok(box.castShadow);
	return { scene, camera };
});
depth.dispose();
console.log("PASS numeric edge hints preserve solid depth while transparent particles still fade");
assert.throws(() => create(scene), /in build/);
console.log("PASS optional shading shares grain, preserves standard material behaviour and configures directional shadows once");

const { objects } = source.createDocument().scenes[0];
assert.equal(objects.length, 1);
const [{ id }] = objects;
const binding = source.instances.bindingFor(objects[0]);
const original = source.instances.instance(binding, id), duplicate = source.instances.instance(binding, "copy");
const remove = original.mount(), removeCopy = duplicate.mount();
scene.add(original.content, duplicate.content);
scene.updateMatrixWorld();
const mesh = group.children.find(c => c.isInstancedMesh);
assert.equal(group.children.length, 3);
assert.equal(mesh.count, 2);
assert.ok(mesh.userData.beautyOnly && !mesh.castShadow);
assert.equal(mesh.material, scene.children.find(c => c.isInstancedMesh).material);
assert.equal(new T.Raycaster(new T.Vector3(80, 5, 0), new T.Vector3(0, -1, 0)).intersectObject(mesh).length, 0);
const measure = shotInspector({ source, sceneObjects: objects }, [id]);
assert.deepEqual(measure(scene, camera).objects[0].size, [1, 1, 1]);
assert.deepEqual(source.instances.bounds(id).center.toArray(), [0, 0, 0]);
const twin = source.instances.rootFor("copy").children.at(-1);
assert.equal(twin.instanceMatrix, mesh.instanceMatrix);
const version = mesh.instanceMatrix.version;
source.seek(0);
source.seek(1, true);
assert.equal(mesh.instanceMatrix.version, version);
source.seek(1);
assert.equal(mesh.count, 1);
assert.equal(twin.count, 1);
assert.equal(mesh.geometry.attributes.strength.getX(0), .25);
const matrix = new T.Matrix4();
mesh.getMatrixAt(0, matrix);
assert.equal(matrix.elements[12], 80);
source.seek(2);
mesh.getMatrixAt(0, matrix);
assert.equal(matrix.elements[12], 2);
assert.equal(matrix.elements[0], 2);
assert.equal(matrix.elements[10], 3);
for (const f of [3, 4]) {
	source.seek(f);
	assert.equal(mesh.count, 0);
	assert.ok(!mesh.visible && !twin.visible);
}
source.seek(0);
assert.ok(mesh.visible && twin.visible && twin.count === 2);
console.log("PASS contacts batch by parent, track frame seeks and duplicates, and stay out of picking and bounds");

// A source with no scene frame callback cannot move contact handles after its
// first seek, so static playback leaves the GPU instance buffer untouched.
const staticScene = new T.Scene(), staticGroup = new T.Group();
staticGroup.name = "Static";
staticScene.add(staticGroup);
const staticSource = createSource(({ contactShadow }) => {
	contactShadow(staticGroup);
	return { scene: staticScene, camera };
});
staticSource.seek(0);
const staticMesh = staticGroup.children.find(child => child.isInstancedMesh);
const staticVersion = staticMesh.instanceMatrix.version;
staticSource.seek(1);
assert.equal(staticMesh.instanceMatrix.version, staticVersion, "static contact batch is not re-uploaded");
assert.equal(staticMesh.count, 1, "static contact remains visible");
staticSource.dispose();
console.log("PASS static contact batches sync once");

const sketch = createSketchColors();
sketch.draw({ render() { assert.equal(mesh.material.uniforms.cozySketch.value, true); } }, scene, camera);
assert.equal(mesh.material.uniforms.cozySketch.value, false);
sketch.dispose();
for (const pass of ["normal", "depth"]) {
	renderPass({ render() { assert.ok(!mesh.visible && !twin.visible); } }, scene, camera, pass);
	assert.ok(mesh.visible && twin.visible);
}
sun.shadow.map = new T.WebGLRenderTarget(2, 2);
const checks = [stone.grainMap, stone, plain, mesh, mesh.material, mesh.geometry, sun.shadow.map].map(disposed);
remove();
removeCopy();
scene.remove(original.content, duplicate.content);
source.dispose();
source.dispose();
for (const check of checks) check();
console.log("PASS clean sketch and auxiliary passes, with contact buffers, shared volume and shadow map released once");

const styled = createSource(({ material, THREE, mesh, scene, track, tube }) => {
	const patina = material(0xa87342, { mottle: 0x000000, grainScale: [4, .3, 1], grain: .4 });
	const twin = patina.clone();
	assert.equal(twin.mottle.getHex(), 0);
	assert.notEqual(twin.mottle, patina.mottle);
	assert.deepEqual(twin.grainScale.toArray(), [4, .3, 1]);
	assert.notEqual(twin.grainScale, patina.grainScale);
	assert.equal(twin.grainMap, patina.grainMap);
	assert.notEqual(twin.customProgramCacheKey(), stone.customProgramCacheKey());
	twin.dispose();
	for (const grainScale of [[0, 1, 1], [1, 2], [1, 2, Infinity]]) assert.throws(() => material(0, { grainScale }), /grainScale/);

	const start = [[0, 0, 0], [0, 2, 0]];
	const shape = tube(start, t => 1 - t, 12);
	const buffer = shape.attributes.position, centre = new THREE.Vector3();
	for (let i = 0; i < buffer.count; i++) {
		centre.fromBufferAttribute(buffer, i);
		assert.ok(Math.abs(Math.hypot(centre.x, centre.z) - (1 - centre.y / 2)) < .001);
	}
	shape.computeBoundingBox();
	shape.update([new THREE.Vector3(), new THREE.Vector3(3, 0, 0)], .25);
	assert.equal(buffer, shape.attributes.position);
	assert.ok(Math.abs(shape.boundingBox.max.x - 3) < .001);
	assert.ok(Math.abs(shape.boundingBox.max.y - .25) < .001);
	assert.throws(() => tube([[0, 0, 0]], 1), /points/);
	assert.throws(() => tube(start, -1), /radius/);
	const controls = [[1, 0, 0], new THREE.Vector3(2, 1, 0), [3, 0, 0]];
	const strand = tube(controls, .1, 7), position = strand.attributes.position;
	const initial = position.array.slice(), version = position.version;
	assert.equal(strand.update(), strand);
	strand.update([[1, 0, 0], [2, 1, 0], [3, 0, 0]]);
	assert.equal(position.version, version);
	controls[1].y = 2;
	strand.update(controls);
	assert.notDeepEqual(position.array, initial);
	controls[1].y = 1;
	controls[0][2] = 1;
	strand.update();
	assert.notDeepEqual(position.array, initial);
	controls[0][2] = 0;
	strand.update();
	assert.deepEqual(position.array, initial);
	strand.translate(1, 0, 0);
	strand.update();
	assert.deepEqual(position.array, initial);
	let width = .2;
	const profile = () => width;
	strand.update(controls, profile);
	assert.notDeepEqual(position.array, initial);
	width = .1;
	strand.update(controls, profile);
	assert.deepEqual(position.array, initial);
	assert.throws(() => strand.update([[0, 0, 0], [0, 0, 0]], .1), /nonzero/);
	strand.update();
	assert.deepEqual(position.array, initial);
	mesh(scene, shape, patina);
	const keys = [[2, [0, 1]], [15, [3, 0]], [17, [3, 1]], [120, [4, 5]]];
	for (const [frame, value] of keys) assert.deepEqual(track(frame, keys), value);
	const end = track(155, keys);
	end[0] = 999;
	assert.deepEqual(track(200, keys), [4, 5]);
	assert.deepEqual(track(-10, keys), [0, 1]);
	assert.equal(track(16, keys)[0], 3);
	const path = [[0, 0], [8, 10], [9, 10.5], [90, 0]];
	for (let f = 0; f <= 90; f += .25) assert.ok(track(f, path) >= 0 && track(f, path) <= 10.5);
	assert.throws(() => track(2, [[2, 1], [2, 3]]), /increasing/);
	assert.throws(() => track(0, [[0, [0]], [2, [1, 0]]]), /matching/);
	return { shot: () => [0, 1, 5, 0, 0, 0], frame: f => shape.update([[0, 0, 0], [0, track(f, path) + 1, 0]]) };
});
for (const f of [0, 9, 90, 1, 9, 0]) styled.seek(f);
styled.dispose();
console.log("PASS directional pigment, reusable tapered tubes, nonuniform key timing and exact contact holds");
