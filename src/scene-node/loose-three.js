import * as THREE from "three";

// Three.js as a scene body gets it: `new` may be left out. T.Vector3(1, 2, 3) and new T.Vector3(1, 2, 3) are the same.
const made = new Map();
export const looseThree = new Proxy({}, {
	has: (_, key) => key in THREE,
	get(_, key) {
		const value = THREE[key];
		if (typeof value !== "function" || !value.prototype || !/^class\b/.test(Function.prototype.toString.call(value))) return value;
		if (!made.has(key)) made.set(key, new Proxy(value, { apply: (Type, _this, args) => new Type(...args) }));
		return made.get(key);
	},
});
