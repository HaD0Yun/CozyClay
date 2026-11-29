// How big a scene may be.
//
// "room" is the stage as it has always been: a 480 m floor, props up to
// 100 times their size, a 30 m crane and a 100 m lens. "large" holds an
// exterior at full size (a tower, a riverbank, a long drone move) in one
// scene.
//
// The scale is fixed for the life of the page: tables and clamps read these
// bounds once (studio-elements.js, object-path.js, the action schemas). So
// switching saves the choice and reloads the page. `?world=large` or
// `?world=room` in the URL opens one page at that scale without saving it.
// A project saved at the large scale and opened at the room scale is clamped
// back into the room.

const STORAGE_KEY = "cozyclay.worldScale";

export const WORLD_SCALES = Object.freeze({
	room: Object.freeze({
		position: 240, // largest |x|, |z| and height of a character or object, m
		scale: 100, // largest scale of an object on any axis
		pathHeight: 60, // highest point of an object's travel path, m
		railHeight: 30, // highest camera rail height and aim height, m
		cameraFar: 100, // far clipping plane of the shot, editor and poser cameras, m
		horizon: Object.freeze({ near: 55, far: 95 }), // fog distances an exported frame fades its horizon into, m
		dollySpeed: 40, // top of a rail dolly's speed cap, m/s; a cap at the top is no cap (dolly-spring.js)
	}),
	large: Object.freeze({
		position: 3000, // largest |x|, |z| and height of a character or object, m
		scale: 3000, // largest scale of an object on any axis
		pathHeight: 3000, // highest point of an object's travel path, m
		railHeight: 600, // highest camera rail height and aim height, m
		cameraFar: 6000, // far clipping plane of the shot, editor and poser cameras, m
		horizon: Object.freeze({ near: 3300, far: 5700 }), // fog distances of the exported horizon, m
		dollySpeed: 1000, // top of a rail dolly's speed cap, m/s
	}),
});

function isScale(name) {
	return typeof name === "string" && Object.prototype.hasOwnProperty.call(WORLD_SCALES, name);
}

function chooseScale() {
	try {
		const search = globalThis.location?.search;
		if (typeof search === "string" && search) {
			const fromUrl = new URLSearchParams(search).get("world");
			if (isScale(fromUrl)) return fromUrl;
		}
		const stored = globalThis.localStorage?.getItem(STORAGE_KEY);
		if (isScale(stored)) return stored;
	} catch {
		// blocked storage: nothing chosen
	}
	return null;
}

export const WORLD_SCALE = chooseScale() ?? "room";

export const WORLD = WORLD_SCALES[WORLD_SCALE];

export function setWorldScale(next) {
	if (!isScale(next) || next === WORLD_SCALE) return;
	try {
		globalThis.localStorage.setItem(STORAGE_KEY, next);
	} catch {
		return; // private mode: a reload would land on the old scale
	}
	window.location.reload();
}
