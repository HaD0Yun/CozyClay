import { Box3, BufferAttribute, BufferGeometry, Matrix4, Vector3 } from "three";
import { MeshBVH } from "three-mesh-bvh";

// What a pencil stroke is led by: the things of the scene as they stand in this frame. Floors, rooms and backdrops do not
// lead it, or nothing would ever be beside a thing. They are walls: the line ends up in front of them.
const SET_SIZE = 8; // metres, as in the Top-View: from here on a thing may be a set
const MOST_TRIANGLES = 600000;

const ignored = (node) => node.userData?.pencilIgnore || node.name === "grid-floor";
const seeThrough = (material) => (Array.isArray(material) ? material : [material]).every((m) => !m || m.visible === false || m.depthTest === false || (m.transparent && (!m.depthWrite || m.opacity < 0.5)));

function meshesOf(scene) {
	const found = [];
	(function walk(node, root) {
		if (!node.visible || ignored(node)) return;
		if (node.isMesh && node.geometry?.attributes.position && node.layers.isEnabled(0) && !node.userData.beautyOnly && !seeThrough(node.material)) found.push({ node, root: root ?? node });
		// The topmost named group is the thing, its parts are not things of their own.
		for (const child of node.children) walk(child, root ?? (node.isScene || !node.name ? null : node));
	})(scene, null);
	return found;
}

function boxOf(node) {
	const shape = node.isSkinnedMesh || node.isInstancedMesh ? node : node.geometry;
	if (shape === node || !shape.boundingBox) shape.computeBoundingBox();
	return new Box3().copy(shape.boundingBox).applyMatrix4(node.matrixWorld);
}

/** Sets apart from things: what is flat and wide, what the camera stands in, and what is large and has other things in it. */
function sortShapes(rows, eye) {
	const size = new Vector3(), centre = new Vector3();
	const things = new Map();
	for (const row of rows) things.set(row.root, (things.get(row.root) ?? new Box3()).union(row.box));
	const isSet = ({ box, root, node }) => {
		box.getSize(size);
		const wide = Math.max(size.x, size.z);
		if (wide > SET_SIZE && size.y < wide * 0.02) return true;
		if (box.containsPoint(eye)) return true;
		if (wide <= SET_SIZE) return false;
		for (const [other, around] of things) if (other !== root && other !== node && box.containsPoint(around.getCenter(centre)) && around.getSize(size).length() < box.min.distanceTo(box.max) / 2) return true;
		return false;
	};
	const guides = [], walls = [];
	for (const row of rows) (isSet(row) ? walls : guides).push(row);
	return { guides, walls };
}

function trianglesOf(node) {
	const { index, attributes: { position } } = node.geometry, count = index?.count ?? position.count;
	return Math.floor(count / 3) * (node.isInstancedMesh ? node.count : 1);
}

/** All the triangles of these meshes in world space, as they are bent right now. `rowOf` tells which mesh a triangle is of. */
function treeOf(rows) {
	let total = 0;
	const taken = rows.filter(({ node }) => {
		const triangles = trianglesOf(node);
		if (total + triangles > MOST_TRIANGLES) return false;
		total += triangles;
		return true;
	});
	if (!total) return null;
	const out = new Float32Array(total * 9), matrix = new Matrix4(), at = new Vector3();
	const ends = []; // of the triangles of each
	let k = 0;
	for (const { node } of taken) {
		const { index, attributes: { position } } = node.geometry, count = Math.floor((index?.count ?? position.count) / 3) * 3;
		const corners = new Float32Array(position.count * 3);
		for (let i = 0; i < position.count; i++) node.getVertexPosition(i, at).toArray(corners, i * 3);
		for (let copy = 0; copy < (node.isInstancedMesh ? node.count : 1); copy++) {
			matrix.copy(node.matrixWorld);
			if (node.isInstancedMesh) matrix.multiply(instanceMatrix(node, copy));
			const mirrored = matrix.determinant() < 0; // the outside stays outside
			for (let i = 0; i < count; i++) {
				const corner = mirrored ? i - (i % 3) + 2 - (i % 3) : i;
				at.fromArray(corners, (index ? index.getX(corner) : corner) * 3).applyMatrix4(matrix).toArray(out, k);
				k += 3;
			}
		}
		ends.push(k / 9);
	}
	const geometry = new BufferGeometry().setAttribute("position", new BufferAttribute(out, 3));
	const tree = new MeshBVH(geometry, { indirect: false });
	tree.rowOf = (corner) => taken[ends.findIndex((end) => corner / 3 < end)];
	// A bent body has no parts of its own but its bones: the one that carries this corner most.
	tree.partOf = (corner) => {
		const row = tree.rowOf(corner), { geometry: { index, attributes: { skinIndex, skinWeight } }, skeleton } = row.node;
		if (!row.node.isSkinnedMesh || !skinIndex) return row;
		const own = corner - (ends[taken.indexOf(row) - 1] ?? 0) * 3, i = index ? index.getX(own) : own;
		const most = [0, 1, 2, 3].reduce((best, k) => skinWeight.getComponent(i, k) > skinWeight.getComponent(i, best) ? k : best);
		return { ...row, node: skeleton.bones[skinIndex.getComponent(i, most)] ?? row.node };
	};
	return tree;
}

const held = new Matrix4();
function instanceMatrix(node, i) {
	node.getMatrixAt(i, held);
	return held;
}

/** `{ guides, walls }`, each a tree of triangles or null. */
export function guideShapes(scene, eye) {
	scene.updateMatrixWorld();
	const rows = meshesOf(scene).map((row) => ({ ...row, box: boxOf(row.node) })).filter(({ box }) => !box.isEmpty());
	const { guides, walls } = sortShapes(rows, eye);
	return { guides: treeOf(guides), walls: treeOf(walls) };
}
