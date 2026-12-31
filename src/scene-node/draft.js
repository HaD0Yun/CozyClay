import { BoxGeometry, CylinderGeometry, Group, Mesh, PerspectiveCamera, Scene, SphereGeometry, Vector3 } from "three";
import { personMaker } from "./person.js";
import { skinner } from "./skin.js";
import { orbit, span, surface, track, tube } from "./composition.js";
import { noise } from "./noise.js";
import { ZH } from "../locale-zh.js";

// These helpers only construct ordinary Three.js objects. Each revision gets
// its own random stream so a second preview cannot change the first one.
export function draftTools(material) {
	const scene = new Scene();
	let seed = 1;
	function rand() {
		seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
		return seed / 4294967296;
	}
	function group(name = "", parent = scene, x = 0, y = 0, z = 0) {
		const object = new Group();
		if (name && typeof name === "object") {
			if (name.id !== undefined || !name.name) {
				if (typeof name.id !== "string" || !name.id.trim()) throw new TypeError("group({ id, name }) needs a stable string id");
				object.userData.cozyId = name.id;
			}
			object.name = name.name ?? name.id;
		} else object.name = name;
		object.position.set(x, y, z);
		(parent ?? scene).add(object);
		return object;
	}
	const mat = (color, roughness = 0.75, metalness = 0, more = {}) => material(color, { roughness, metalness, ...more });
	// A colour stands for a plain material of it.
	const plain = new Map();
	function surfaceOf(paint) {
		if (typeof paint !== "string" && typeof paint !== "number") return paint;
		if (!plain.has(paint)) plain.set(paint, mat(paint));
		return plain.get(paint);
	}
	function mesh(parent, geometry, paint, x = 0, y = 0, z = 0, sx = 1, sy = sx, sz = sx) {
		if (geometry !== undefined && !geometry?.isBufferGeometry) {
			const swap = paint?.isBufferGeometry ? " Geometry and material are reversed." : "";
			throw new TypeError("mesh(parent, geometry, material): argument 2 must be a BufferGeometry." + swap);
		}
		const object = new Mesh(geometry, surfaceOf(paint));
		object.scale.set(sx, sy, sz);
		object.position.set(x, y, z);
		(parent ?? scene).add(object);
		return object;
	}
	const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x));
	return { scene, rand, group, person: personMaker(group, scene), skin: skinner(surfaceOf), mesh, orbit, span, surface, track, tube, noise,
		box: (parent, size, ...rest) => mesh(parent, new BoxGeometry(...size), ...rest),
		cyl: (parent, [top, bottom = top, height = 1, sides = 48], ...rest) => mesh(parent, new CylinderGeometry(top, bottom, height, sides), ...rest),
		ball: (parent, radius, ...rest) => mesh(parent, new SphereGeometry(radius, 40, 28), ...rest),
		mat, V: (x = 0, y = 0, z = 0) => new Vector3(x, y, z), clamp, mix: (a, b, t) => a + (b - a) * t,
		smooth: (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); } };
}

/** Where the film cuts, from the frame numbers or entries a module gives. No list is one cut, an empty one none. */
export function cutsOf(source, frames, toFrame, label) {
	const count = toFrame(frames);
	if (source.cuts != null && !Array.isArray(source.cuts)) throw new TypeError("cuts must be an array");
	if (Array.isArray(source.cuts) && source.cuts.length === 0) return [];
	const input = source.cuts?.length ? source.cuts : [0];
	const cuts = [];
	for (const item of input) {
		const start = typeof item === "number" ? item : item?.start;
		const i = cuts.length, n = i + 1;
		if (!Number.isInteger(start) || start < 0 || start >= frames || toFrame(start) >= count ||
			(i ? toFrame(start) <= cuts[i - 1].from : start !== 0)) {
			throw new RangeError("Start cuts at 0 and use increasing frame numbers inside the film");
		}
		cuts.push({ start, from: toFrame(start), name: item.name ?? label("Shot " + n, "샷 " + n, ZH.Shot + " " + n) });
	}
	return cuts;
}

// A shot describes a view at an absolute frame. Sample only the camera
// when creating editable rails, even for dense animation on the subject.
export function draftShots(source, frames, toFrame, label) {
	if (typeof source.shot !== "function" || source.cameraFrame) {
		throw new TypeError("Use shot(f, index, progress) or cameraFrame, not both");
	}
	const camera = source.camera ?? new PerspectiveCamera(40, 16 / 9, .02, 400);
	if (!camera.isPerspectiveCamera) throw new TypeError("shot needs a perspective camera");
	const defaultFov = camera.fov, count = toFrame(frames);
	if (count < 1 || count > 28800) throw new RangeError("shot needs 1 to 28800 frames on the editor timeline");
	const cuts = cutsOf(source, frames, toFrame, label);
	if (!cuts.length) return { camera, cuts, sample: () => {} };
	function sample(frame, f, i) {
		const start = cuts[i].from, end = (cuts[i + 1]?.from ?? count) - 1;
		const pose = source.shot(f, i, Math.max(0, Math.min(1, (frame - start) / Math.max(1, end - start))));
		if (!Array.isArray(pose) || pose.length < 6 || pose.length > 8 || !Array.from(pose).every(Number.isFinite)) {
			throw new TypeError("shot at frame " + f + " must return [x,y,z,targetX,targetY,targetZ,fov?,roll?]");
		}
		const [x, y, z, tx, ty, tz, fov = defaultFov, roll = 0] = pose;
		if (fov <= 0 || fov >= 180) throw new RangeError("shot at frame " + f + " in cut " + i + " needs six coordinates, then a vertical field of view in degrees between 0 and 180, then optional roll in radians");
		camera.position.set(x, y, z);
		camera.lookAt(tx, ty, tz);
		if (roll) camera.rotateZ(roll);
		if (camera.fov !== fov) {
			camera.fov = fov;
			camera.updateProjectionMatrix();
		}
	}
	return { camera, cuts, sample };
}
