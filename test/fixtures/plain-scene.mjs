// Test fixture: a drawn scene in the shape the fact modules read (stage-light-facts.js, box-person-probe.js setView),
// built with no three.js: groups, unturned-in-their-own-frame box meshes that answer a ray as three's Mesh.raycast does
// for a BoxGeometry with a front-sided material (only a face the ray enters is met), and lights placed as the kernel
// places a light record (cc-gpu lights.rs object_light_rec: target, shadow camera) with the shadow matrix three's
// LightShadow.updateMatrices makes of it. The page's own scenes come from the kernel (src/kernel/r-light.js); this is
// the tests' stand-in, not product code. Math: src/kernel/facts-kernel.js (three's arithmetic, operation for operation).
import { Euler, Matrix4, PerspectiveCamera, Quaternion, Vector3 } from "../../src/kernel/facts-kernel.js";
import { LIGHT_INTENSITY_SCALE, flickerAt } from "../../src/object-look.js";

const DEG = Math.PI / 180;
const layer0 = () => ({ mask: 1, isEnabled(n) { return (this.mask & (1 << n)) !== 0; }, test(layers) { return (this.mask & layers.mask) !== 0; } });

/** A scene node: place, turn (quaternion) and scale, children, userData; matrixWorld as three's updateMatrixWorld. */
export class Node {
	constructor() {
		this.position = new Vector3();
		this.quaternion = new Quaternion();
		this.scale = new Vector3(1, 1, 1);
		this.matrix = new Matrix4();
		this.matrixWorld = new Matrix4();
		this.children = [];
		this.parent = null;
		this.userData = {};
		this.visible = true;
		this.layers = layer0();
	}
	add(...nodes) { for (const node of nodes) { node.parent = this; this.children.push(node); } return this; }
	/** rotation.set(x, y, z) in radians, order XYZ. */
	turn(x, y, z, order = "XYZ") { this.quaternion.setFromEuler(new Euler(x, y, z, order)); return this; }
	updateMatrixWorld() {
		this.matrix.compose(this.position, this.quaternion, this.scale);
		if (this.parent?.matrixWorld) this.matrixWorld.multiplyMatrices(this.parent.matrixWorld, this.matrix);
		else this.matrixWorld.copy(this.matrix);
		for (const child of this.children) child.updateMatrixWorld?.();
	}
	updateWorldMatrix(updateParents = false, updateChildren = false) {
		if (updateParents) this.parent?.updateWorldMatrix?.(true, false);
		this.matrix.compose(this.position, this.quaternion, this.scale);
		if (this.parent?.matrixWorld) this.matrixWorld.multiplyMatrices(this.parent.matrixWorld, this.matrix);
		else this.matrixWorld.copy(this.matrix);
		if (updateChildren) for (const child of this.children) child.updateWorldMatrix?.(false, true);
	}
	traverse(visit) { visit(this); for (const child of this.children) (child.traverse ? child.traverse(visit) : visit(child)); }
	traverseVisible(visit) {
		if (this.visible === false) return;
		visit(this);
		for (const child of this.children) (child.traverseVisible ? child.traverseVisible(visit) : child.visible !== false && visit(child));
	}
}

/** three's Box3 as far as the fact modules read it: min, max, clone, applyMatrix4 (the box of its 8 moved corners). */
export class Box3 {
	constructor(min = new Vector3(Infinity, Infinity, Infinity), max = new Vector3(-Infinity, -Infinity, -Infinity)) { this.min = min; this.max = max; }
	clone() { return new Box3(this.min.clone(), this.max.clone()); }
	applyMatrix4(m) {
		const corners = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => new Vector3(i & 1 ? this.max.x : this.min.x, i & 2 ? this.max.y : this.min.y, i & 4 ? this.max.z : this.min.z).applyMatrix4(m));
		this.min = new Vector3(Infinity, Infinity, Infinity); this.max = new Vector3(-Infinity, -Infinity, -Infinity);
		for (const c of corners) { this.min.min(c); this.max.max(c); }
		return this;
	}
}

/** Where a ray (origin o, direction d, local) enters the box half-extents h about the origin through a face that looks
 * at it: { t, axis, sign } (sign: the face's outward normal along axis), or null (missed, or started inside or past it). */
function enters(o, d, h) {
	let t0 = -Infinity, t1 = Infinity, axis = -1, sign = 0;
	for (let a = 0; a < 3; a++) {
		if (Math.abs(d[a]) < 1e-12) { if (o[a] < -h[a] || o[a] > h[a]) return null; continue; }
		let lo = (-h[a] - o[a]) / d[a], hi = (h[a] - o[a]) / d[a];
		if (lo > hi) [lo, hi] = [hi, lo];
		if (lo > t0) { t0 = lo; axis = a; sign = d[a] > 0 ? -1 : 1; }
		t1 = Math.min(t1, hi);
	}
	return axis >= 0 && t0 >= 0 && t0 <= t1 ? { t: t0, axis, sign } : null;
}

/** A mesh drawing a box of `size` centred on its own origin, placed at `at` (BoxGeometry + Mesh, front faces only). */
export function boxMesh(size, at = [0, 0, 0]) {
	const mesh = new Node(), h = size.map((v) => v / 2);
	mesh.isMesh = true;
	mesh.castShadow = false;
	mesh.receiveShadow = false;
	mesh.position.set(at[0], at[1], at[2]);
	mesh.geometry = {
		attributes: { position: { count: 24 } }, boundingBox: null,
		computeBoundingBox() { this.boundingBox = new Box3(new Vector3(-h[0], -h[1], -h[2]), new Vector3(h[0], h[1], h[2])); },
	};
	mesh.raycast = function raycast(raycaster, intersects) {
		const inverse = this.matrixWorld.clone().invert(), { origin, direction } = raycaster.ray;
		// Ray.applyMatrix4: the origin moved, the direction as the moved point one step along it, normalised
		const o = origin.clone().applyMatrix4(inverse), d = direction.clone().add(origin).applyMatrix4(inverse).sub(o).normalize();
		const hit = enters([o.x, o.y, o.z], [d.x, d.y, d.z], h);
		if (!hit) return;
		const point = o.clone().addScaledVector(d, hit.t).applyMatrix4(this.matrixWorld), distance = origin.distanceTo(point);
		if (distance < raycaster.near || distance > raycaster.far) return;
		const normal = new Vector3(0, 0, 0);
		normal[["x", "y", "z"][hit.axis]] = hit.sign;
		intersects.push({ distance, point, face: { normal }, object: this });
	};
	return mesh;
}

/** A group (userData marks given) at a place, turned (degrees, XYZ) and scaled. */
export function group(marks = {}, { at = [0, 0, 0], turnDeg = [0, 0, 0], scale = [1, 1, 1] } = {}) {
	const node = new Node();
	Object.assign(node.userData, marks);
	node.position.set(at[0], at[1], at[2]);
	node.turn(turnDeg[0] * DEG, turnDeg[1] * DEG, turnDeg[2] * DEG);
	node.scale.set(scale[0], scale[1], scale[2]);
	return node;
}

const translation = (p) => new Matrix4().set(1, 0, 0, p.x, 0, 1, 0, p.y, 0, 0, 1, p.z, 0, 0, 0, 1);

/** three's Matrix4.makeOrthographic (WebGL clip space). */
function orthographic(left, right, top, bottom, near, far) {
	const w = 1 / (right - left), h = 1 / (top - bottom), p = 1 / (far - near);
	return new Matrix4().set(2 * w, 0, 0, -(right + left) * w, 0, 2 * h, 0, -(top + bottom) * h, 0, 0, -2 * p, -(far + near) * p, 0, 0, 0, 1);
}

/** LightShadow.updateMatrices: the shadow camera at the light looking at its target; matrix = bias x projection x view. */
function shadowMatrix(position, target, { ortho = null, fov = 50, near, far }) {
	const camera = new PerspectiveCamera(fov, 1, near, far);
	camera.position.copy(position);
	camera.lookAt(target);
	camera.updateMatrixWorld(true);
	const projection = ortho ? orthographic(ortho[0], ortho[1], ortho[2], ortho[3], near, far) : camera.projectionMatrix;
	const screen = new Matrix4().multiplyMatrices(projection, camera.matrixWorldInverse);
	return new Matrix4().set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(screen);
}

function lightNode(kind, { position, target = null, castShadow, intensity, distance, angle, userData = {}, shadow }) {
	const isDirectionalLight = kind === "directional";
	return {
		isPointLight: kind === "point", isSpotLight: kind === "spot", isDirectionalLight, isLight: true, visible: true, children: [], layers: layer0(),
		userData, matrixWorld: translation(position), updateWorldMatrix() {}, intensity, ...(isDirectionalLight ? {} : { distance }), angle, castShadow,
		target: { matrixWorld: translation(target ?? new Vector3()) },
		shadow: { camera: { near: shadow.near, far: shadow.far }, matrix: target ? shadowMatrix(position, target, shadow) : new Matrix4(), updateMatrices() {} },
	};
}

/** The stage's own key: a shadow-casting directional light at `at` aimed at the origin, its shadow box 14 m about it. */
export function stageKey(at) {
	return lightNode("directional", { position: new Vector3(at.x, at.y, at.z), target: new Vector3(0, 0, 0), castShadow: true, intensity: 1,
		shadow: { ortho: [-14, 14, 14, -14], near: 0.5, far: 60 } });
}

/** A directional light a light record mounts before any place pass has run (scene-lights.jsx makeLight): no record id
 * yet, so the facts do not count it. */
export function unplacedLight(at) {
	return lightNode("directional", { position: new Vector3(at.x, at.y, at.z), target: new Vector3(0, 0, 0), castShadow: true, intensity: 1, userData: { sceneLight: true },
		shadow: { ortho: [-5, 5, 5, -5], near: 0.5, far: 500 } });
}

/**
 * The light of a light record at frame 0 as the kernel draws it (cc-gpu lights.rs object_light_rec, at the record's x, y,
 * z, unturned, level 1): its intensity, range, cone, target (toward a point aim, `aimed` for an id aim, else down its
 * -Y), and its shadow camera (a point light: 0.03 .. its range, or 40 m; a spot: its cone, 0.03 .. its range or 40 m; a
 * directional light: a box 10 m about its aim line, 0.1 m .. 20 m past its aim). `aimed`: the point an id aim resolved
 * to, or null when that id is not on stage.
 */
export function recordLight(record, aimed = null) {
	const l = record.light, kind = l.type, directional = kind === "directional", position = new Vector3(record.x, record.y ?? 0, record.z);
	const gain = flickerAt(record.id, 0, l.flicker);
	let target = null, shadow = { near: 0.03, far: l.range > 0 ? l.range : 40 };
	if (kind !== "point") {
		const point = !l.aim ? null : l.aim.id === undefined ? new Vector3(l.aim.x, l.aim.y, l.aim.z) : aimed;
		const down = new Vector3(0, -1, 0);
		let dir = point ? point.clone().sub(position) : down.clone();
		if (dir.lengthSq() < 1e-10) dir = down.clone();
		const reach = directional && point ? dir.length() : 10;
		dir.normalize();
		target = position.clone().addScaledVector(dir, directional ? reach : 1);
		if (directional) shadow = { ortho: [-10, 10, 10, -10], near: 0.1, far: reach + 20 };
		else shadow = { fov: 2 * l.angle, near: 0.03, far: l.range > 0 ? l.range : 40 };
	}
	return lightNode(kind, {
		position, target, castShadow: l.shadow === true, intensity: l.intensity * (directional ? 1 : LIGHT_INTENSITY_SCALE) * gain,
		distance: l.range, angle: (l.angle ?? 0) * DEG, shadow,
		userData: { sceneLight: true, sceneObjectId: record.id, aimFound: l.aim?.id === undefined || aimed !== null },
	});
}
