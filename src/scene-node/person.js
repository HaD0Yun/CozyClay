// Where the joints of a standing body are, as shares of its height: across, up and forward from the joint that holds them.
const SPINE = [["hips", "root", 0, 0.53, 0], ["spine", "hips", 0, 0.05, 0], ["chest", "spine", 0, 0.12, 0], ["neck", "chest", 0, 0.14, 0], ["head", "neck", 0, 0.05, 0]];
const LIMBS = [["UpperArm", "chest", 0.105, 0.115, 0], ["Forearm", "UpperArm", 0, -0.165, 0], ["Hand", "Forearm", 0, -0.145, 0],
	["Thigh", "hips", 0.055, -0.025, 0], ["Shin", "Thigh", 0, -0.24, 0], ["Foot", "Shin", 0, -0.225, 0]];
const SIDES = [["left", 1], ["right", -1]];

/**
 * A body as one group at every joint, standing on the floor, facing +Z with its arms down. The joints are empty: the
 * module hangs its own meshes in them, or grows a surface over them with skin(). It animates by turning them, and the pose
 * tools find the same ones (figure-joints.js). The body is its root group, with every joint on it.
 */
export function personMaker(group, scene) {
	return function person(spec = "Person", parent = scene, x = 0, y = 0, z = 0) {
		const height = spec?.height ?? 1.75;
		if (!Number.isFinite(height) || height <= 0) throw new RangeError("person({ id, name, height }) needs a positive height in metres");
		const joints = { root: group(spec, parent, x, y, z) };
		const add = (name, holder, across, up, forward) => { joints[name] = group(name, joints[holder], across * height, up * height, forward * height); };
		for (const row of SPINE) add(...row);
		for (const [side, sign] of SIDES) for (const [name, holder, across, up, forward] of LIMBS)
			add(side + name, holder === "chest" || holder === "hips" ? holder : side + holder, sign * across, up, forward);
		// Only the joints are listed when a module walks over what it was given.
		const body = joints.root;
		for (const key of Object.keys(body)) Object.defineProperty(body, key, { enumerable: false });
		return Object.defineProperty(Object.assign(body, joints), "joints", { value: joints });
	};
}
