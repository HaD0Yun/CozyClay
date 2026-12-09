// Box previs: the Studio's view of the drawn set for src/box-person-path.js, rays over the stage's objects as the stage
// draws them (characters and their looks are not objects). The page measures it with the kernel on the scene its
// viewport session draws (kernelSetView: crate cc-measure page.rs through src/kernel/measure-kernel.js);
// installBoxPersonProbe() puts { restHeight, boxPersonFacts } on globalThis.__cozyclayBoxPerson, where the cast
// domain's root-path writers and the agent binding read it (the writers are also run as extracted source, so they take
// no imports). setView(scene, records) reads a three.js scene it is handed (the native tools' reference: cc-lang's and
// cc-measure's corpus tools, the kernel fixtures); the page no longer calls it.
import * as THREE from "./kernel/facts-kernel.js";
import { boxPersonFacts, pinRest, restHeight } from "./box-person-path.js";
import { measureKernel } from "./kernel/measure-kernel.js";

const DOWN = new THREE.Vector3(0, -1, 0), UP = new THREE.Vector3(0, 1, 0), DEG = Math.PI / 180, IDENTITY = new THREE.Matrix4();

/** The world matrix a record puts its object at (props.jsx draws an unrouted, uncarried record there, in world space). */
function recordMatrix(o) {
	return new THREE.Matrix4().compose(new THREE.Vector3(o.x ?? 0, o.y ?? 0, o.z ?? 0),
		new THREE.Quaternion().setFromEuler(new THREE.Euler((o.rotX ?? 0) * DEG, (o.rot ?? 0) * DEG, (o.rotZ ?? 0) * DEG, "XYZ")),
		new THREE.Vector3(o.scaleX ?? 1, o.scaleY ?? 1, o.scaleZ ?? 1));
}

/** A record the stage places per frame (a route, a carrier, or a routed parent): it is measured where it is drawn. */
const placedPerFrame = (o, byId, seen = new Set()) => Boolean(o) && !seen.has(o.id) && (Boolean(o.path?.points?.length) || Boolean(o.attach) || placedPerFrame(byId.get(o.parent), byId, seen.add(o.id)));

/**
 * The drawn set as box-person-path.js reads it: column, along and front. `records` (the objects as they are authored
 * now) correct what the stage has not drawn yet: an edit in this same call moved, turned, scaled, hid or removed an
 * object, and the stage draws it at the next render. An object the stage has not drawn at all yet is not in the view.
 */
export function setView(scene, records = null) {
	if (!scene) return null;
	scene.updateMatrixWorld?.();
	const byId = records ? new Map(records.map(o => [o.id, o])) : null, corrections = new Map(), entries = [], groups = new Map();
	const correction = group => {
		if (corrections.has(group)) return corrections.get(group);
		const record = byId?.get(group.userData.sceneObjectId);
		let value = IDENTITY;
		if (byId && (!record || record.hidden)) value = null;
		else if (record && !placedPerFrame(record, byId)) value = (group.parent?.matrixWorld ?? IDENTITY).clone().multiply(recordMatrix(record)).multiply(group.matrixWorld.clone().invert());
		corrections.set(group, value);
		return value;
	};
	scene.traverseVisible?.(node => {
		if (!node.isMesh || node.isInstancedMesh || !node.layers.isEnabled(0) || !node.geometry?.attributes?.position) return;
		let group = null;
		for (let at = node; at; at = at.parent) { if (at.userData?.ghost) return; if (!group && at.userData?.sceneObjectId) group = at; }
		if (!group) return;
		const toWorld = correction(group);
		if (!toWorld) return;
		if (!node.geometry.boundingBox) node.geometry.computeBoundingBox();
		const box = node.geometry.boundingBox.clone().applyMatrix4(node.matrixWorld).applyMatrix4(toWorld);
		entries.push({ mesh: node, id: group.userData.sceneObjectId, toWorld, fromWorld: toWorld.clone().invert(), box });
		groups.set(group.userData.sceneObjectId, { group, toWorld });
	});
	const raycaster = new THREE.Raycaster();
	// every crossing of one ray with one mesh, in world space: the point and whether the face there looks up
	const cast = (entry, origin, direction) => {
		raycaster.set(origin.clone().applyMatrix4(entry.fromWorld), direction.clone().transformDirection(entry.fromWorld));
		raycaster.far = Infinity;
		return raycaster.intersectObject(entry.mesh, false).map(hit => ({ point: hit.point.applyMatrix4(entry.toWorld),
			normal: hit.face ? hit.face.normal.clone().transformDirection(entry.mesh.matrixWorld).transformDirection(entry.toWorld) : null }));
	};
	const column = (x, z) => {
		const out = [];
		for (const entry of entries) {
			const { min, max } = entry.box;
			if (x < min.x - 1e-4 || x > max.x + 1e-4 || z < min.z - 1e-4 || z > max.z + 1e-4) continue;
			// from above, the faces that look up; from below, the faces that look down; a solid lies between a pair
			const faces = [...cast(entry, new THREE.Vector3(x, max.y + 1, z), DOWN), ...cast(entry, new THREE.Vector3(x, min.y - 1, z), UP)]
				.filter(hit => hit.normal && Math.abs(hit.normal.y) > 1e-3).map(hit => ({ y: hit.point.y, up: hit.normal.y > 0 })).sort((a, b) => a.y - b.y)
				.filter((face, i, all) => i === 0 || face.up !== all[i - 1].up || Math.abs(face.y - all[i - 1].y) > 1e-5);
			let enter = null;
			for (const face of faces) {
				if (!face.up) { enter ??= face.y; continue; }
				out.push({ id: entry.id, bottom: enter ?? face.y, top: face.y });
				enter = null;
			}
		}
		return out;
	};
	const along = (origin, direction, far) => {
		const from = new THREE.Vector3(origin.x, origin.y, origin.z), dir = new THREE.Vector3(direction.x, 0, direction.z).normalize(), to = from.clone().addScaledVector(dir, far);
		const lo = from.clone().min(to), hi = from.clone().max(to), hits = [];
		for (const entry of entries) {
			const { min, max } = entry.box;
			if (hi.x < min.x || lo.x > max.x || hi.z < min.z || lo.z > max.z || origin.y < min.y || origin.y > max.y) continue;
			for (const hit of cast(entry, from, dir)) { const distance = hit.point.distanceTo(from); if (distance <= far) hits.push({ id: entry.id, distance }); }
		}
		return hits.sort((a, b) => a.distance - b.distance);
	};
	// an object's front is its local +z, wherever it is drawn now
	const front = id => {
		const drawn = groups.get(id);
		const world = drawn ? drawn.toWorld.clone().multiply(drawn.group.matrixWorld) : byId?.get(id) ? recordMatrix(byId.get(id)) : null;
		if (!world) return null;
		const e = world.elements;
		return Math.hypot(e[8], e[10]) < 1e-6 ? null : Math.atan2(e[8], e[10]) / DEG;
	};
	return { column, along, front };
}

/**
 * setView over the scene the page's viewport session draws (the kernel's port of setView above): the same column,
 * along and front, with `records` correcting what the stage has not drawn yet. null when no session draws the stage.
 */
export function kernelSetView(records = null) {
	const opened = measureKernel("measure.set", records ? { records } : {});
	if (!opened) return null;
	const set = opened.set;
	return {
		column: (x, z) => measureKernel("measure.column", { set, x, z }) ?? [],
		along: (origin, direction, far) => measureKernel("measure.along", { set, origin: { x: origin.x, y: origin.y, z: origin.z }, direction: { x: direction.x, z: direction.z }, far }) ?? [],
		front: id => measureKernel("measure.front", { set, id }),
	};
}

export function installBoxPersonProbe() {
	const probe = {
		// a sitting or lying figure's rest over (x, z) facing heading, when it is given no height (cast.js, cast-form-look.js)
		restHeight: (posture, x, z, heading = 0, scale = 1) => restHeight({ posture, x, z, heading, scale, set: kernelSetView() }),
		// the height a new pin of a box person rests at (cast.js addCharacterWaypoint): its own y when given, else what
		// carries its body there, facing the heading it has at the pin as root-path.js draws it (a pin without one faces the
		// way it arrived); `before` are the pins ahead of it in frame order, `start` its own spot at frame 0
		pinRest: args => pinRest(probe.restHeight, args),
		// every box person's whole path against the set as authored now (studio-app-binding.js)
		boxPersonFacts: ({ characters, objects, frameCount }) => boxPersonFacts({ characters, objects, frameCount, set: kernelSetView(objects) }),
	};
	globalThis.__cozyclayBoxPerson = probe;
	return probe;
}
