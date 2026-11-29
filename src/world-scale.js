// How large a scene may be. The usual stage is a room; the large scale holds
// an exterior at full size (a tower, a riverbank, a long drone move). The
// scale is chosen once when this module loads, because many modules read the
// bounds once at their own load, so changing it means reloading the page.
// Node has no window, location or storage, and a locked-down browser can throw
// on reading them, so every read below is guarded.

const STORAGE_KEY = "cozyclay.worldScale";

const bounds = ({ horizon, ...rest }) => Object.freeze({ ...rest, horizon: Object.freeze(horizon) });

export const WORLD_SCALES = Object.freeze({
	room: bounds({
		// Largest |x|, |z| and height of a character or object (m).
		position: 240,
		// Largest per-axis scale of an object.
		scale: 100,
		// Highest point of an object's travel path (m).
		pathHeight: 60,
		// Highest camera rail and aim height (m): as high as anything can stand
		// (position), so a roof the scene holds can be shot from a rail (#1391).
		railHeight: 240,
		// Far clipping plane of the shot, editor and poser cameras (m).
		cameraFar: 100,
		// Fog of an exported frame's horizon; it must close before the far plane.
		horizon: { near: 55, far: 95 },
		// Top of a rail dolly's speed cap (m/s).
		dollySpeed: 40,
	}),
	large: bounds({
		position: 3000,
		scale: 3000,
		pathHeight: 3000,
		railHeight: 3000,
		cameraFar: 6000,
		horizon: { near: 3300, far: 5700 },
		dollySpeed: 1000,
	}),
});

// Inherited names such as "toString" are not scales.
const isScale = (name) => typeof name === "string" && Object.hasOwn(WORLD_SCALES, name);

function guarded(read) {
	try {
		return read();
	} catch {
		return null;
	}
}

function chosenScale() {
	// A query opens one page at a scale without saving the choice.
	const fromQuery = guarded(() => new URLSearchParams(globalThis.location?.search ?? "").get("world"));
	if (isScale(fromQuery)) return fromQuery;
	const saved = guarded(() => globalThis.localStorage?.getItem(STORAGE_KEY));
	if (isScale(saved)) return saved;
	return "room";
}

export const WORLD_SCALE = chosenScale();
export const WORLD = WORLD_SCALES[WORLD_SCALE];

/** Save a new scale and reload, since the bounds were read at load time. */
export function setWorldScale(next) {
	if (!isScale(next) || next === WORLD_SCALE) return;
	try {
		globalThis.localStorage.setItem(STORAGE_KEY, next);
	} catch {
		// Storage refused (private mode): reloading would only land on the old scale.
		return;
	}
	window.location.reload();
}
