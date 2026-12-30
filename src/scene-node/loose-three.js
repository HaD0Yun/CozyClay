import * as THREE from "three";

// Three.js as a scene body gets it: `new` may be left out. T.Vector3(1, 2, 3) and new T.Vector3(1, 2, 3) are the same.
// A body may ask for T.Color for every pixel it paints, so each name is worked out once.
const made = new Map(), swatches = new Map();

/** new Color("#8a9") and new Color(0x88aa99), read once per colour: a sky painted pixel by pixel reads the same few half a million times. */
function color(Type, args) {
	const [name] = args;
	if (args.length !== 1 || !(typeof name === "number" || typeof name === "string" && name[0] === "#") || !THREE.ColorManagement.enabled) return new Type(...args);
	const known = swatches.get(name);
	if (known) return new Type().copy(known);
	const read = new Type(name);
	if (swatches.size < 4096) swatches.set(name, read.clone());
	return read;
}
const looseColor = new Proxy(THREE.Color, {
	apply: (Type, _this, args) => color(Type, args),
	construct: (Type, args, asked) => asked === looseColor ? color(Type, args) : Reflect.construct(Type, args, asked),
});
made.set("Color", looseColor);
export const looseThree = new Proxy({}, {
	has: (_, key) => key in THREE,
	get(_, key) {
		const known = made.get(key);
		if (known !== undefined) return known;
		const value = THREE[key], isClass = typeof value === "function" && value.prototype && /^class\b/.test(Function.prototype.toString.call(value));
		const given = isClass ? new Proxy(value, { apply: (Type, _this, args) => new Type(...args) }) : value;
		made.set(key, given);
		return given;
	},
});
