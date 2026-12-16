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
