import { BackSide, Box3, DoubleSide, FrontSide, LessEqualDepth, Matrix4, Object3D, Vector3 } from "three";
import { rectanglesOverlap } from "../coplanar-depth.js";
import { surfaceIndex } from "./surface-index.js";

// Native meshes have centred geometry and arbitrary parent transforms. Test
// the actual quads in world space, not the editor's empty pivot records.
const EPS = 1e-6;
const p = new Vector3(), q = new Vector3(), u = new Vector3(), v = new Vector3();
// Three's plane is a grid. A box has six such grids, in ±X, ±Y, ±Z order.
// Read the actual vertices so translated, rotated or subdivided geometry
// works too. Do not flatten a bent flag or a deformed landscape.
function localFaces(geometry, position) {
	const { widthSegments, heightSegments, depthSegments } = geometry.parameters;
	const x = Math.floor(widthSegments), y = Math.floor(heightSegments), z = Math.floor(depthSegments);
	const grids = geometry.type === "PlaneGeometry" ? [[x, y]] : [[z, y], [z, y], [x, z], [x, z], [x, y], [x, y]];
	const quads = [], bounds = new Box3();
	let start = 0;
	for (const [w, h] of grids) {
		const end = start + (w + 1) * (h + 1);
		if (!(w > 0 && h > 0 && end <= position.count)) return null;
		const at = i => new Vector3().fromBufferAttribute(position, i);
		const origin = at(start), right = at(start + w), bottom = at(end - w - 1);
		u.subVectors(right, origin);
		v.subVectors(bottom, origin);
		const tolerance = EPS ** 2 * Math.max(1, u.lengthSq(), v.lengthSq());
		for (let j = start; j < end; j++) {
			const t = j - start;
			p.copy(origin).addScaledVector(u, t % (w + 1) / w).addScaledVector(v, Math.floor(t / (w + 1)) / h);
			if (p.distanceToSquared(q.fromBufferAttribute(position, j)) > tolerance) return null;
			bounds.expandByPoint(q);
		}
		quads.push({ origin, right, bottom });
		start = end;
	}
	return start === position.count ? { quads, bounds } : null;
}

function faces({ shape, matrix, side }) {
	const out = [];
	const winding = (matrix.determinant() < 0 ? -1 : 1) * (side === BackSide ? -1 : 1);
	for (const { origin, right, bottom } of shape.quads) {
		p.copy(origin).applyMatrix4(matrix);
		u.copy(right).applyMatrix4(matrix).sub(p);
		v.copy(bottom).applyMatrix4(matrix).sub(p);
		const hu = u.length() / 2, hv = v.length() / 2;
		if (hu < EPS || hv < EPS) continue;
		p.addScaledVector(u, .5).addScaledVector(v, .5);
		u.normalize();
		v.normalize();
		if (Math.abs(u.dot(v)) > EPS) continue;
		const normal = q.crossVectors(v, u).multiplyScalar(winding);
		out.push({ n: normal.toArray(), c: p.toArray(), u: u.toArray(), v: v.toArray(), hu, hv });
	}
	return out;
}

function coincident(a, b) {
	// Outward-facing solids meeting at an edge or a joint cannot compete.
	if (a.solid && b.solid) {
		const left = a.box, right = b.box;
		if (left.max.x - right.min.x <= 3 * EPS || right.max.x - left.min.x <= 3 * EPS ||
			left.max.y - right.min.y <= 3 * EPS || right.max.y - left.min.y <= 3 * EPS ||
			left.max.z - right.min.z <= 3 * EPS || right.max.z - left.min.z <= 3 * EPS) return false;
	}
	a.faces ??= faces(a);
	b.faces ??= faces(b);
	for (const left of a.faces) {
		const normal = p.fromArray(left.n);
		for (const right of b.faces) {
			const alignment = normal.dot(q.fromArray(right.n));
			if (Math.abs(alignment) < 1 - 1e-12) continue;
			if (alignment < 0 && a.side !== DoubleSide && b.side !== DoubleSide) continue;
			const gap = normal.dot(q.fromArray(right.c).sub(u.fromArray(left.c)));
			if (Math.abs(gap) <= EPS && rectanglesOverlap(left, right)) return true;
		}
	}
	return false;
}

// One material may also paint unrelated parts, change colour in frame(),
// or be replaced by a sketch swatch. Offset just this draw, then restore it.
function lift(node, rank) {
	let current, factor, units;
	function before(renderer, scene, camera, geometry, material) {
		if (scene.overrideMaterial || material.polygonOffset || material !== node.material) return;
		current = material;
		factor = material.polygonOffsetFactor;
		units = material.polygonOffsetUnits;
		material.polygonOffset = true;
		// Constant units cover quantization. At grazing angles two triangles
		// can interpolate differently, so allow 1/16 of a pixel of slope per
		// layer, well below the full pixel that can expose hidden surfaces.
		material.polygonOffsetFactor = -rank / 16;
		material.polygonOffsetUnits = -4 * rank;
	}
	function after() {
		if (!current) return;
		current.polygonOffset = false;
		current.polygonOffsetFactor = factor;
		current.polygonOffsetUnits = units;
		current = null;
	}
	node.onBeforeRender = before;
	node.onAfterRender = after;
	function restore() {
		after();
		if (node.onBeforeRender === before) delete node.onBeforeRender;
		if (node.onAfterRender === after) delete node.onAfterRender;
	}
	return { before, after, restore };
}

function eligible(node, item) {
	if (!node.isMesh || node.isInstancedMesh || node.isSkinnedMesh || node.morphTargetInfluences || node.renderOrder) return false;
	const { geometry, material: m } = node;
	if (geometry.type !== "BoxGeometry" && geometry.type !== "PlaneGeometry") return false;
	if (!geometry.parameters || !geometry.attributes.position || !geometry.index || geometry.drawRange.start ||
		geometry.drawRange.count < geometry.index.count) return false;
	if (node.onBeforeRender !== (item?.bias?.before ?? Object3D.prototype.onBeforeRender) ||
		node.onAfterRender !== (item?.bias?.after ?? Object3D.prototype.onAfterRender)) return false;
	return m?.visible && m.colorWrite && !m.transparent && !m.transmission && !m.isShaderMaterial && !m.wireframe &&
		m.depthWrite && m.depthTest && m.depthFunc === LessEqualDepth && !m.polygonOffset && !m.displacementMap;
}

// Three updates matrixWorld before the scene callback. Both live views and
// offscreen captures pass here, including after an editor move or duplicate.
export function watchSurfaceDepth(scene, source) {
	const entries = new Map(), shapes = new WeakMap(), original = scene.onBeforeRender;
	const index = surfaceIndex(coincident, lift);
	let pass = 0, dirty = false;
	function visit(node) {
		let item = entries.get(node);
		if (!eligible(node, item)) return;
		const geometry = node.geometry, position = geometry.attributes.position;
		let local = shapes.get(geometry);
		if (local?.position !== position || local.version !== position.version) {
			local = { position, version: position.version, shape: localFaces(geometry, position) };
			shapes.set(geometry, local);
		}
		if (!local.shape) return;
		if (!item) {
			item = { node, matrix: new Matrix4(), box: new Box3(), rank: 0 };
			entries.set(node, item);
		}
		item.pass = pass;
		if (item.shape === local.shape && item.side === node.material.side && item.matrix.equals(node.matrixWorld)) return;
		item.shape = local.shape;
		item.side = node.material.side;
		item.solid = node.geometry.type === "BoxGeometry" && item.side === FrontSide;
		item.matrix.copy(node.matrixWorld);
		item.box.copy(local.shape.bounds).applyMatrix4(item.matrix).expandByScalar(EPS);
		item.faces = null;
		index.move(item);
		dirty = true;
	}
	function update(...args) {
		original.apply(this, args);
		if (scene.overrideMaterial) return;
		pass++;
		source.scene.traverseVisible(visit);
		source.instances.traverseVisible(visit);
		for (const item of entries.values()) {
			if (item.pass === pass) continue;
			index.remove(item);
			entries.delete(item.node);
			dirty = true;
		}
		if (dirty) index.sync(entries);
		dirty = false;
	}
	scene.onBeforeRender = update;
	return () => {
		if (scene.onBeforeRender === update) scene.onBeforeRender = original;
		for (const item of entries.values()) item.bias?.restore();
		entries.clear();
	};
}
