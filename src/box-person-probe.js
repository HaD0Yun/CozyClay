// Box previs: the Studio's view of the drawn set for src/box-person-path.js, rays over the stage's objects as the stage
// draws them (characters and their looks are not objects). The page measures it with the kernel on the scene its
// viewport session draws (kernelSetView: crate cc-measure page.rs through src/kernel/measure-kernel.js);
// installBoxPersonProbe() puts { restHeight, pinRest, boxPersonFacts } on globalThis.__cozyclayBoxPerson, where the
// cast domain's root-path writers and the agent binding read it (the writers are also run as extracted source, so they
// take no imports).
import { boxPersonFacts, pinRest, restHeight } from "./box-person-path.js";
import { measureKernel } from "./kernel/measure-kernel.js";

/**
 * The drawn set of the scene the page's viewport session draws (cc-measure page_scene.rs SetView): `set`, the handle the
 * kernel's measures take, and its column, along and front, with `records` (the objects as they are authored now)
 * correcting what the stage has not drawn yet: an edit in this same call moved, turned, scaled, hid or removed an object,
 * and the stage draws it at the next render. null when no session draws the stage.
 */
export function kernelSetView(records = null) {
	const opened = measureKernel("measure.set", records ? { records } : {});
	if (!opened) return null;
	const set = opened.set;
	return {
		set,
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
