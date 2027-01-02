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

// What a scene makes for itself as a page would. The build that runs reads it (scene-page.js).
let notes = null;
/** The scene that is built from now on. Answers the one before, which gets the say back if this one fails. */
export const note = to => { const before = notes; notes = to; return before; };
export const noted = () => notes;
const watched = (Type, make) => {
	const proxy = new Proxy(Type, {
		apply: (_, _this, args) => make(args, Type),
		construct: (_, args, asked) => asked === proxy ? make(args, Type) : Reflect.construct(Type, args, asked),
	});
	return proxy;
};
const listed = name => (args, Type) => {
	const it = new Type(...args);
	if (notes?.making) notes[name].push(it);
	return it;
};
// Time in a film is the frame that is shown, however often and in whatever order frames are drawn.
// A clock keeps to the film of the scene that made it, whatever is built after it.
class FilmClock {
	constructor() { this.film = notes; this.last = 0; this.start(); }
	start() { this.from = this.film?.time ?? 0; this.running = true; }
	stop() { this.running = false; }
	get elapsedTime() { return (this.film?.time ?? 0) - this.from; }
	getElapsedTime() { return this.elapsedTime; }
	getDelta() { const now = this.elapsedTime, since = now - this.last; this.last = now; return since; }
}
class FilmTimer {
	constructor() { this.film = notes; this.scale = 1; this.reset(); }
	reset() { this.now = this.before = 0; return this; }
	update() { this.before = this.now; this.now = (this.film?.time ?? 0) * this.scale; return this; }
	getElapsed() { return this.now; }
	getDelta() { return this.now - this.before; }
	getTimescale() { return this.scale; }
	setTimescale(value) { this.scale = value; return this; }
	connect() {}
	disconnect() {}
	dispose() {}
}
made.set("PerspectiveCamera", watched(THREE.PerspectiveCamera, listed("cameras")));
made.set("OrthographicCamera", watched(THREE.OrthographicCamera, listed("flat")));
made.set("Scene", watched(THREE.Scene, listed("scenes")));
made.set("WebGLRenderer", watched(THREE.WebGLRenderer, () => notes.renderer.fresh()));
// A module from before this had the clock of the wall, and keeps it.
made.set("Clock", watched(FilmClock, args => notes?.habits ? new FilmClock(...args) : new THREE.Clock(...args)));
made.set("Timer", watched(FilmTimer, args => notes?.habits ? new FilmTimer(...args) : new THREE.Timer(...args)));
/** What `import ... from "three"` gives a scene (scene/three-addons.js). The names above are the scene's own there too. */
export const importedThree = { ...THREE, ...Object.fromEntries(["PerspectiveCamera", "OrthographicCamera", "Scene", "WebGLRenderer", "Clock", "Timer"].map(name => [name, made.get(name)])) };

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
