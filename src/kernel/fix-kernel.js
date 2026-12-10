// Send fixes on the kernel (src/shell/FixTools.jsx): what the page's three.js rig gave a fix chip, answered by the
// viewport module (crate cc-viewport, fix_read.rs, over cc-pose's Pose mode on the session's document): the island's
// frame posed without and with the fixes (`fix.read`: capturePose's bones and the rig's bones, the anchor), how far each
// bone turned (`motion.fixDeltas`), and the before | after picture: the page's document drawn at the playhead through
// the view's camera with the character's bones held to each pose (`fix.hold`, capture-kernel.js), the two laid side by
// side with their labels by the kernel (`fix_side_by_side`). The browser's JPEG encoder makes the file, as before.
import { fix_side_by_side as sideBySideRgba } from "./viewport/cc_viewport.js";
import { withCapture } from "./capture-kernel.js";

/** The still's width; its height follows the view camera's aspect. */
const STILL_WIDTH = 640;

function session() {
	const hook = globalThis.__cozyclayKernelView;
	if (!hook?.kernel || !hook.info?.().opened) throw new Error("The scene kernel is not running in this page.");
	return hook;
}

/**
 * fix-send.js `readAt` for both views at `frame` on character `characterId` (Pose mode's rig as it plays there, the
 * take alone and with its fixes), then the anchor of `track` on the rig as the page shows it (fix view `shown`):
 * `{ before, after, anchor }`, each view `{ bones, rig }` or null.
 */
export function readFix({ characterId, frame, track, shown }) {
	const hook = session();
	return hook.kernel.view("fix.read", { view: hook.name, active: characterId, frame, track, shown });
}

/** fix-send.js `deltasOf`: how far each bone the island at `frame` moved turned from the take, in degrees, by bone name. */
export function fixDeltas(rows, frame) {
	return session().kernel.view("motion.fixDeltas", { rows, frame });
}

/** RGBA rows top first as a JPEG data URL (the browser's encoder, quality 0.85, as the page's fix still was). */
function jpeg(rgba, width, height) {
	const canvas = document.createElement("canvas");
	canvas.width = width;
	canvas.height = height;
	const ctx = canvas.getContext("2d"), image = ctx.createImageData(width, height);
	image.data.set(rgba.subarray(0, width * height * 4));
	ctx.putImageData(image, 0, 0);
	return canvas.toDataURL("image/jpeg", 0.85);
}

/** Rows bottom first (a capture) turned top first. */
function flipped(data, width, height) {
	const out = new Uint8Array(width * height * 4);
	for (let row = 0; row < height; row += 1) out.set(data.subarray((height - 1 - row) * width * 4, (height - row) * width * 4), row * width * 4);
	return out;
}

/**
 * The before | after still of a fix: the page's document at the playhead through the view's camera, character
 * `characterId` drawn with the bones of each view (`before`, `after`: fix.read's `rig`), side by side with their
 * labels; one of them alone when the other is missing; null without a perspective view camera.
 */
export async function fixStill({ characterId, before, after }) {
	const hook = session(), kernel = hook.kernel, camera = hook.camera("active"), frame = hook.info().frame;
	if (!camera?.fov || !(camera.aspect > 0)) return null;
	const width = STILL_WIDTH, height = Math.max(1, Math.round(STILL_WIDTH / camera.aspect));
	const request = { frame, camera: { position: camera.position.toArray(), quaternion: camera.quaternion.toArray(), fov: camera.fov, near: camera.near, far: camera.far }, width, height, toon: true };
	const draws = await withCapture(null, async (held) => {
		const out = [];
		for (const rig of [before, after]) {
			if (!rig) { out.push(null); continue; }
			// the capture builds its draw list in the module's first step: the bones are held for that step only, so the
			// page's own view never draws them
			kernel.view("fix.hold", { active: characterId, rig });
			const drawn = held.draw(request);
			try { await Promise.resolve(); } finally { kernel.view("fix.hold", { active: characterId, rig: null }); }
			out.push(await drawn);
		}
		return out;
	});
	const [a, b] = draws;
	if (a && b) {
		const bytes = sideBySideRgba(a.data, a.width, a.height, b.data, b.width, b.height), head = new DataView(bytes.buffer, bytes.byteOffset, 8);
		const w = head.getUint32(0, true), h = head.getUint32(4, true);
		return jpeg(bytes.subarray(8), w, h);
	}
	const one = b ?? a;
	return one ? jpeg(flipped(one.data, one.width, one.height), one.width, one.height) : null;
}
