// The page's stills, live captures and data passes drawn by the kernel's renderer (crate cc-viewport, capture.rs) on the
// export's WebGPU device (src/kernel/bind/export.js), in place of the hidden three.js picture rig's CaptureRig
// (src/stage-capture.jsx). A still is the project document at a frame drawn through the export camera of the frame
// (a shot, or the timeline's) or through a camera the page gives: the shot camera as the viewport's session holds it
// (`sessionShotCamera`), a framing record (`framingCamera`), or a verify view's own eye. Every picture comes back as the
// rig answered it: RGBA bytes (RGBA half floats for the depth ramp "ratio"), rows bottom first.
// QA hook: `globalThis.__cozyclayKernelCapture` (`counts`: draws and probes by pass, `last`: the last record).
import { loadExport, pageDocument, sendOverlays } from "./bind/export.js";

/** The word a capture's record carries (capture.rs `SIGN`). */
export const SIGN = "kernel-capture-cc-gpu";
/** stage-capture.jsx `MCP_CAPTURE_W` / `MCP_CAPTURE_H`: the live frame capture's size. */
export const MCP_CAPTURE_W = 640;
export const MCP_CAPTURE_H = 360;

const counts = { draws: 0, probes: 0, byPass: {}, last: null };
const api = { SIGN, get counts() { return { draws: counts.draws, probes: counts.probes, redrawn: counts.redrawn ?? 0, byPass: { ...counts.byPass } }; }, get last() { return counts.last; } };
globalThis.__cozyclayKernelCapture = api;

/** Whether RGBA bytes hold no pixel with any opacity. */
function emptyPicture(bytes) {
	for (let i = 3; i < bytes.length; i += 4) if (bytes[i]) return false;
	return true;
}

const asText = (document) => (typeof document === "string" ? document : JSON.stringify(document));

/**
 * A project document held for a run of captures: `{ draw(request), probe(request), close() }`. `draw` answers
 * `{ data, width, height, record }` (capture.rs `still_of` names the request), `probe` the characters' assertions.
 * `document`: JSON text or a document; default the page's.
 */
export async function openCapture(document = null) {
	const { module } = await loadExport();
	const handle = module.export_open(asText(document ?? await pageDocument()));
	let open = true;
	const live = () => { if (!open) throw new Error("The capture's document is closed"); };
	return {
		async draw(request) {
			live();
			sendOverlays(module);
			let bytes = await module.capture_draw(handle, JSON.stringify(request));
			let record = JSON.parse(module.capture_last());
			// a colour picture is opaque wherever it is drawn: one with no opaque pixel is a draw of a device the browser
			// lost (seen on Vulkan after a video export ran it out of memory); the device is opened anew, the picture drawn
			// once more, and refused when it is empty again
			if (record.pass === "color" && emptyPicture(bytes)) {
				counts.redrawn = (counts.redrawn ?? 0) + 1;
				module.export_reset();
				await module.export_start();
				bytes = await module.capture_draw(handle, JSON.stringify(request));
				record = JSON.parse(module.capture_last());
				if (emptyPicture(bytes)) throw new Error("The kernel's renderer drew an empty frame");
			}
			counts.draws += 1;
			counts.byPass[record.pass] = (counts.byPass[record.pass] ?? 0) + 1;
			counts.last = record;
			const data = record.bytesPerPixel === 8 ? new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 2) : bytes;
			return { data, width: record.width, height: record.height, record };
		},
		probe(request) {
			live();
			counts.probes += 1;
			return JSON.parse(module.capture_probe(handle, JSON.stringify(request)));
		},
		close() { if (open) { open = false; module.export_close(handle); } },
	};
}

/** `use(held)` with a document held for it (`openCapture`), let go of after. */
export async function withCapture(document, use) {
	const held = await openCapture(document);
	try { return await use(held); } finally { held.close(); }
}

/** One still (`openCapture`'s `draw`) of `document` (default: the page's). */
export const captureStill = (request, document = null) => withCapture(document, (held) => held.draw(request));

/**
 * The shot camera as the viewport's session holds it now (src/kernel/view-shadow.js `camera("shot")`): position,
 * quaternion and lens, the rig's near plane and `far` (WORLD.cameraFar). Null while the session has none.
 */
export function sessionShotCamera(far = 100) {
	const source = globalThis.__cozyclayKernelView?.camera("shot");
	if (!source) return null;
	return { position: source.position.toArray(), quaternion: source.quaternion.toArray(), fov: source.fov, near: 0.1, far };
}

/** three's Quaternion.setFromEuler for the order "YXZ" (the shot camera's look: pitch x, yaw y, roll z). */
function yxzQuaternion(x, y, z) {
	const c1 = Math.cos(x / 2), c2 = Math.cos(y / 2), c3 = Math.cos(z / 2), s1 = Math.sin(x / 2), s2 = Math.sin(y / 2), s3 = Math.sin(z / 2);
	return [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3];
}

/** A framing record (camera-move.js `captureFraming`: pos, yaw, pitch, fovDeg, rollDeg) as a capture camera: the shot
 * camera parked on it as App.jsx `captureFramingPng` parks it (rotation order YXZ). */
export function framingCamera(framing, far = 100) {
	return { position: [framing.pos.x, framing.pos.y, framing.pos.z], quaternion: yxzQuaternion(framing.pitch, framing.yaw, ((framing.rollDeg ?? 0) * Math.PI) / 180), fov: framing.fovDeg, near: 0.1, far };
}

/** RGBA rows bottom first (what the rig read back) as a PNG data URL, through a 2D canvas as App.jsx `bufferToPng`. */
export function rowsToPng(buffer, width, height, decorate = null) {
	const canvas = document.createElement("canvas");
	canvas.width = width;
	canvas.height = height;
	const ctx = canvas.getContext("2d");
	const image = ctx.createImageData(width, height);
	for (let row = 0; row < height; row += 1) {
		const from = (height - 1 - row) * width * 4;
		image.data.set(buffer.subarray(from, from + width * 4), row * width * 4);
	}
	ctx.putImageData(image, 0, 0);
	decorate?.(ctx);
	return canvas.toDataURL("image/png");
}

/**
 * stage-capture.jsx `captureMcpFrame` on the kernel: the shot camera's 640 x 360 frame of the page's document at
 * `frame`, refused when black, with the assertions measured on that same draw (capture.rs `probe`: each character's
 * drawn box, where it stands from the camera and the floor, which scene object covers it on a 32-pixel grid of rays).
 * `camera`: the capture camera (`sessionShotCamera`); `characters`, `objects`: the live state's; `readAuthoredState`
 * reads the editor's authored state before and after, as the rig's capture did.
 */
export async function captureMcpFrame({ camera, frame = 0, toon = true, characters, activeCharacterId, objects, readAuthoredState, partColours = null, document = null }) {
	if (!camera) throw new Error("No renderable shot camera is available for capture_frame.");
	const authoredStateBefore = JSON.stringify(readAuthoredState());
	const request = { frame, camera, width: MCP_CAPTURE_W, height: MCP_CAPTURE_H, toon, pass: "color",
		characters: characters.map((character) => ({ id: character.id, hidden: Boolean(character.hidden) })), objects: objects.map((object) => object.id) };
	const { buffer, assertions } = await withCapture(document, async (held) => {
		const drawn = await held.draw(request);
		return { buffer: drawn.data, assertions: held.probe(request) };
	});
	let nonBlackPixels = 0;
	for (let offset = 0; offset < buffer.length; offset += 4) {
		if (buffer[offset] > 5 || buffer[offset + 1] > 5 || buffer[offset + 2] > 5) nonBlackPixels += 1;
	}
	if (nonBlackPixels === 0) throw new Error("capture_frame rejected a black rendered frame.");
	const active = assertions.find((entry) => entry.id === activeCharacterId) ?? assertions[0];
	const authoredStateAfter = JSON.stringify(readAuthoredState());
	const dataUrl = rowsToPng(buffer, MCP_CAPTURE_W, MCP_CAPTURE_H);
	const binary = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
	return {
		width: MCP_CAPTURE_W,
		height: MCP_CAPTURE_H,
		mimeType: "image/png",
		encoding: "base64",
		byteSize: binary.length,
		data: dataUrl.slice(dataUrl.indexOf(",") + 1),
		partColours,
		authoredStateBefore,
		authoredStateAfter,
		assertions: {
			renderable: true,
			blackFrame: false,
			nonBlackPixels,
			behindCameraPlane: active?.behindCameraPlane ?? null,
			fartherAlongCameraForward: active?.fartherAlongCameraForward ?? null,
			distanceToFloor: active?.distanceToFloor ?? null,
			occludedBy: active?.occludedBy ?? null,
			visiblePixelCount: active?.visiblePixelCount ?? 0,
			characters: assertions,
		},
	};
}
