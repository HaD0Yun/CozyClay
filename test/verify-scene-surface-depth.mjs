import assert from "node:assert/strict";
import * as T from "three";
import { MAX_DEPTH_RANK } from "../src/coplanar-depth.js";
import { createSource } from "../src/scene-node/source.js";
import { watchSurfaceDepth } from "../src/scene-node/surface-depth.js";
import { createSketchColors } from "../src/scene-node/sketch.js";

const stage = new T.Scene(), camera = new T.PerspectiveCamera();
let calls = 0;
const original = stage.onBeforeRender = function () { assert.equal(this, stage); calls++; };
let wall, accent, sign, spare, ink;
const source = createSource(({ scene, group, mesh, material }) => {
	const frame = group("Frame");
	const detail = group("Detail");
	ink = material(0xe44d45, { grain: .25, polygonOffsetFactor: 2, polygonOffsetUnits: 7 });
	wall = new T.Mesh(new T.BoxGeometry(6, 4, 1), new T.MeshBasicMaterial());
	wall.position.z = -.5;
	frame.add(wall);
	accent = mesh(detail, new T.BoxGeometry(2, 1, .4), ink, 0, 0, -.2);
	sign = mesh(scene, new T.PlaneGeometry(.75, .25), ink);
	spare = mesh(scene, accent.geometry, ink, 12);
	return { shot: () => [0, 1, 4, 0, 0, 0] };
});
const objects = source.createDocument().scenes[0].objects;
stage.add(source.scene);
const mount = (object, id = object.id) => {
	const entry = source.instances.instance(source.instances.bindingFor(object), id);
	const parent = new T.Group();
	parent.add(entry.content);
	stage.add(parent);
	return { parent, detach: entry.mount() };
};
const [first, second] = objects.map(o => mount(o));
const release = watchSurfaceDepth(stage, source);
function prepare() {
	stage.updateMatrixWorld();
	stage.onBeforeRender(null, stage, camera);
}
function draw(node, m = node.material) {
	const snapshot = () => [m.polygonOffset, m.polygonOffsetFactor, m.polygonOffsetUnits];
	const prior = snapshot();
	node.onBeforeRender(null, stage, camera, node.geometry, m);
	const [enabled, factor, units] = snapshot();
	node.onAfterRender(null, stage, camera, node.geometry, m);
	assert.deepEqual(snapshot(), prior);
	if (enabled && !prior[0]) {
		assert.ok(factor < 0 && Math.abs(factor) < 1);
		assert.ok(units < 0);
	}
	return enabled ? units : 0;
}
function check(expected) {
	const offset = ink.polygonOffset;
	prepare();
	assert.deepEqual([wall, accent, sign, spare].map(n => draw(n)), expected);
	assert.equal(accent.material, ink);
	assert.equal(spare.material, ink);
	assert.equal(ink.polygonOffset, offset);
}

check([0, -4, -8, 0]);
const override = new T.MeshNormalMaterial();
stage.overrideMaterial = override;
prepare();
assert.equal(draw(accent, override), 0);
stage.overrideMaterial = null;
const sketch = createSketchColors();
sketch.draw({ render() { prepare(); assert.equal(draw(sign), -8); } }, stage, camera);
sketch.dispose();
assert.equal(sign.material, ink);
console.log("PASS separate source roots, plain meshes, a shared animated material, sketch paint and depth overrides");

sign.visible = false;
second.parent.position.z = -.003;
check([0, 0, 0, 0]);
second.parent.position.z = 0;
check([0, -4, 0, 0]);
second.parent.position.x = 4; // edge contact only
check([0, 0, 0, 0]);
second.parent.position.x = 3.99;
check([0, -4, 0, 0]);
second.parent.position.x = 0;
second.parent.rotation.y = .003;
check([0, 0, 0, 0]);
first.parent.rotation.copy(second.parent.rotation);
second.parent.scale.x = -1;
check([0, -4, 0, 0]);
first.parent.visible = false;
check([0, 0, 0, 0]);
first.parent.visible = true;
second.parent.scale.x = 1;
first.parent.rotation.y = second.parent.rotation.y = 0;
check([0, -4, 0, 0]);
const duplicate = mount(objects[1], "duplicate");
prepare();
assert.equal(draw(source.instances.rootFor("duplicate").children[0]), -8);
duplicate.detach();
check([0, -4, 0, 0]);
console.log("PASS changes in visibility, mounting, relative rotation, mirrors, movement and partial overlap");

ink.transparent = true;
check([0, 0, 0, 0]);
ink.transparent = false;
ink.polygonOffset = true;
check([0, 7, 7, 7]);
ink.polygonOffset = false;
ink.depthWrite = false;
check([0, 0, 0, 0]);
ink.depthWrite = true;
check([0, -4, 0, 0]);
const authored = accent.onBeforeRender = () => {};
check([0, 0, 0, 0]);
assert.equal(accent.onBeforeRender, authored);
delete accent.onBeforeRender;
check([0, -4, 0, 0]);
console.log("PASS transparency, depth flags, explicit biases and authored callbacks take priority");

accent.visible = false;
sign.visible = true;
sign.geometry.rotateY(Math.PI);
check([0, 0, 0, 0]);
sign.material.side = T.DoubleSide;
check([0, 0, -4, 0]);
sign.geometry.translate(0, 0, -.002);
check([0, 0, 0, 0]);
sign.geometry.translate(0, 0, .002);
check([0, 0, -4, 0]);
sign.geometry.dispose();
sign.geometry = new T.PlaneGeometry(2, 1, 8, 4).rotateZ(.3);
check([0, 0, -4, 0]);
const vertices = sign.geometry.attributes.position;
vertices.setZ(22, .2);
vertices.needsUpdate = true;
check([0, 0, 0, 0]);
vertices.setZ(22, 0);
vertices.needsUpdate = true;
check([0, 0, -4, 0]);
wall.geometry.dispose();
wall.geometry = new T.BoxGeometry(6, 4, 1, 3, 2, 4);
check([0, 0, -4, 0]);

// Move one contact by several tree branches, then replace its anchor
// without changing the number of visible meshes. Old rankings must clear.
const anchors = Array.from({ length: 32 }, (_, i) => {
	const anchor = new T.Mesh(new T.PlaneGeometry(), ink);
	anchor.position.x = 20 + i * 3;
	return anchor;
});
const tag = new T.Mesh(new T.PlaneGeometry(), ink);
source.scene.add(...anchors, tag);
for (const x of [20, 90, 113, 110, 19]) {
	tag.position.x = x;
	prepare();
	assert.equal(draw(tag), anchors.some(n => n.position.x === x) ? -4 : 0);
}
anchors[0].visible = false;
tag.position.x = 20;
prepare();
assert.equal(draw(tag), 0);
anchors[0].visible = true;
anchors[1].visible = false;
prepare();
assert.equal(draw(tag), -4);
source.scene.remove(...anchors, tag);
prepare();
assert.equal(draw(tag), 0);
for (const n of [...anchors, tag]) n.geometry.dispose();
console.log("PASS animated contacts, equal-size visibility swaps and detached draws release stale ranks");

const papers = Array.from({ length: 9 }, () => new T.Mesh(new T.PlaneGeometry(), ink));
source.scene.add(...papers);
prepare();
assert.equal(draw(papers.at(-1)), -4 * MAX_DEPTH_RANK);
assert.ok(calls > 10);
release();
assert.equal(stage.onBeforeRender, original);
assert.equal(draw(sign), 0);
assert.equal(draw(papers.at(-1)), 0);
first.detach();
second.detach();
source.dispose();
override.dispose();
console.log("PASS winding, edited vertices, bounded stacks and cleanup when the file is replaced");
