// verify_result checks ["lighting"]: how the shot frame is exposed, measured from
// the pixels the export path renders (the same frame capture_frame and the
// contact sheets show), not from the light settings. The agent reads the
// numbers; it does not have to judge darkness from a thumbnail. The frame and
// the scene it was drawn from are the kernel's (src/kernel/r-light.js).
import { PerspectiveCamera, Vector3, withSessionCamera } from "./kernel/facts-kernel.js";
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { entityWorldBounds } from "./studio-agent-commands.js";
import { focalMmToFov } from "./shot.js";
import { normalizeLighting } from "./stage-lighting.js";
import { isBuiltinHdrId } from "./stage-hdr.js";
import { stageScene } from "./stage-scene-ref.js";
import { stageLightFacts, videoLuma } from "./stage-light-facts.js";
import { canDrawLightingFrame, drawLightingFrame } from "./kernel/r-light.js";

// Rec. 709 weights on the 8-bit sRGB values: luma as a monitor shows it.
const lumaOf = (data, i) => 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
const round = (value, digits) => Number(value.toFixed(digits));
// A clipped pixel has a channel at full scale; a crushed one is black in every channel.
const CLIP = 254, CRUSH = 3;

/** Percentile of a 256-bin luma histogram, as 0..1. */
function percentile(histogram, count, fraction) {
	let seen = 0;
	for (let bin = 0; bin < 256; bin++) if ((seen += histogram[bin]) >= fraction * count) return bin / 255;
	return 1;
}

/** What is behind a subject: the median luma, on the 16..235 scale, of the band AROUND_SHARE of the box's longer side
 * wide around its pixel box (inside the frame); { } when the box fills the frame. */
const AROUND_SHARE = 0.25;
function around({ data, width, height }, { x0, y0, x1, y1 }) {
	const pad = Math.max(1, Math.round(AROUND_SHARE * Math.max(x1 - x0 + 1, y1 - y0 + 1)));
	const histogram = new Uint32Array(256);
	let count = 0;
	for (let y = Math.max(0, y0 - pad); y <= Math.min(height - 1, y1 + pad); y++) for (let x = Math.max(0, x0 - pad); x <= Math.min(width - 1, x1 + pad); x++) {
		if (x >= x0 && x <= x1 && y >= y0 && y <= y1) continue;
		histogram[Math.min(255, Math.round(lumaOf(data, (y * width + x) * 4)))]++;
		count++;
	}
	return count ? { around: videoLuma(percentile(histogram, count, 0.5) * 255) } : {};
}

/**
 * Exposure statistics of one RGBA frame (rows bottom-up, as the GPU reads them
 * back) and of pixel boxes inside it: meanLuma 0..1, clippedPct and crushedPct
 * of the whole frame; per box its meanLuma and contrast (the spread between
 * the 5th and 95th luma percentile, 0..1). A box is { id, x0, y0, x1, y1 } in
 * pixels with y up, or { id } alone when the subject is out of frame.
 */
export function frameLighting({ data, width, height }, boxes = []) {
	let sum = 0, clipped = 0, crushed = 0;
	for (let i = 0; i < width * height * 4; i += 4) {
		sum += lumaOf(data, i);
		const high = Math.max(data[i], data[i + 1], data[i + 2]);
		if (high >= CLIP) clipped++;
		else if (high <= CRUSH) crushed++;
	}
	const pixels = width * height;
	const subjects = boxes.map(({ id, x0, y0, x1, y1 }) => {
		if (x0 === undefined || x1 < x0 || y1 < y0) return { id, meanLuma: null, contrast: null };
		const histogram = new Uint32Array(256);
		let total = 0, count = 0;
		for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
			const luma = lumaOf(data, (y * width + x) * 4);
			histogram[Math.min(255, Math.round(luma))]++;
			total += luma;
			count++;
		}
		return { id, meanLuma: round(total / count / 255, 3), contrast: round(percentile(histogram, count, 0.95) - percentile(histogram, count, 0.05), 3), ...around({ data, width, height }, { x0, y0, x1, y1 }) };
	});
	return { meanLuma: round(sum / pixels / 255, 3), frameLuma: videoLuma(sum / pixels), clippedPct: round((100 * clipped) / pixels, 1), crushedPct: round((100 * crushed) / pixels, 1), subjects };
}

/** The readability floors on the 16..235 scale. frame: a mean under 43, the range of the shots called too dark (32 to 43).
 * Through a camera at eye height 4.3 m from one or two figures on an open stage every look but night reads over it (the
 * stage look 44 to 48; night 31 to 33), and how much sky, ground and set a camera frames moves it (dusk seen from above
 * reads 27.5, the stage look from a low or a far camera 26 to 37). body: the median of a body's own pixels at black as
 * CRUSH has it (18.6), so the floor holds for a body of any colour: under the dusk look a white figure reads 98, a grey
 * one 57 to 79, and under the studio look a figure tinted dark 30. */
const READABLE = Object.freeze({ frame: 43, body: videoLuma(CRUSH) });

/** What is under a floor: { floor, frameLuma when the frame's mean is under its floor, subjects [{ id, luma, around }]
 * whose body's median is at its floor or under }, or null. */
export function underFloor({ frameLuma, subjects }) {
	const dark = subjects.filter((row) => row.luma != null && row.luma <= READABLE.body).map(({ id, luma, around }) => ({ id, luma, ...(around != null ? { around } : {}) }));
	const frame = frameLuma < READABLE.frame;
	return frame || dark.length ? { floor: READABLE, ...(frame ? { frameLuma } : {}), ...(dark.length ? { subjects: dark } : {}) } : null;
}

/** The shot camera at the frame's aspect, as the frame was rendered. */
function shotView({ camera, filmback }, width, height) {
	const aspect = width / height;
	const view = new PerspectiveCamera((focalMmToFov(camera.focalMm, filmback.sensorId, aspect) * 180) / Math.PI, aspect, 0.01, 10000);
	view.position.set(camera.position.x, camera.position.y, camera.position.z);
	view.lookAt(camera.lookAt.x, camera.lookAt.y, camera.lookAt.z);
	view.updateMatrixWorld(true);
	return view;
}

/** A world box projected through the shot camera to a clamped pixel box (y up), or null off screen. */
function pixelBox(bounds, state, width, height) {
	const { camera } = state, view = shotView(state, width, height);
	const forward = new Vector3(camera.lookAt.x - camera.position.x, camera.lookAt.y - camera.position.y, camera.lookAt.z - camera.position.z);
	const corners = [bounds.min.x, bounds.max.x].flatMap((x) => [bounds.min.y, bounds.max.y].flatMap((y) => [bounds.min.z, bounds.max.z].map((z) => new Vector3(x, y, z))))
		.filter((corner) => corner.clone().sub(view.position).dot(forward) > 0).map((corner) => corner.project(view));
	if (!corners.length) return null;
	const px = (ndc, size) => Math.round(((ndc + 1) / 2) * size);
	const box = { x0: px(Math.min(...corners.map((c) => c.x)), width), x1: px(Math.max(...corners.map((c) => c.x)), width) - 1,
		y0: px(Math.min(...corners.map((c) => c.y)), height), y1: px(Math.max(...corners.map((c) => c.y)), height) - 1 };
	const clamped = { x0: Math.max(0, box.x0), x1: Math.min(width - 1, box.x1), y0: Math.max(0, box.y0), y1: Math.min(height - 1, box.y1) };
	return clamped.x1 >= clamped.x0 && clamped.y1 >= clamped.y0 ? clamped : null;
}

/** The shot frame at `state.frame` as the export draws it, `{ data, width, height }` (rows bottom-up), after
 * `inspect({ data, width, height, camera, scene })` has read the scene it was drawn from: `ports.shotFrame(frame,
 * inspect)` when the ports bring one (tests), else the kernel's (src/kernel/r-light.js). */
function shotFrame(state, ports, inspect) {
	return typeof ports.shotFrame === "function" ? ports.shotFrame(state.frame, inspect) : drawLightingFrame(state, inspect);
}

/** The lighting check for verify_result: the shot frame at the playhead, its
 * subjects the target characters (every visible one when no target is a
 * character). Fails as TARGET_NOT_READY when nothing can be rendered. Answers a
 * promise: the kernel's frame is read back from the GPU. */
export async function lightingChecks(ids, state, ports) {
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-kernel.js)
	if (typeof ports.shotFrame !== "function" && !canDrawLightingFrame()) throw new StudioProtocolError("CAPABILITY_MISSING", "This editor cannot render the shot frame.");
	if (!state.camera || !(state.camera.focalMm > 0)) throw new StudioProtocolError("TARGET_NOT_READY", "The shot camera must be available.");
	const named = state.characters.filter((character) => ids.includes(character.id));
	const characters = named.length ? named : state.characters.filter((character) => !character.hidden);
	// The light facts are read while the scene still stands as the frame drew it (the port's inspect), so a light's aim
	// and level and every body's pose are that frame's even when the editor shows another one (playback, a hidden tab).
	let image, lights;
	const read = (drawn) => { try { lights = drawnLightFacts(characters, state, ports, drawn); } catch (error) { lights = { error: String(error?.message ?? error).slice(0, 120) }; } };
	try { image = await shotFrame(state, ports, read); }
	catch (error) { throw new StudioProtocolError("TARGET_NOT_READY", `The shot frame could not be rendered: ${error.message}`); }
	// a port that does not inspect: read right after the frame
	if (lights === undefined) read(image);
	const boxes = characters.map((character) => {
		const bounds = entityWorldBounds(character, state, ports);
		return { id: character.id, ...(bounds && !character.hidden ? pixelBox(bounds, state, image.width, image.height) : {}) };
	});
	// What lit the frame beyond the lights: the look, its environment light and its occlusion pass.
	// An HDR environment is named with whether its map had loaded for this frame (until then the look's sky lit it).
	const { preset, envLight, ao, hdr, hdrRotation, hdrIntensity, hdrBackground } = normalizeLighting(state.stage?.lighting);
	const measured = frameLighting(image, boxes);
	if (lights?.subjects) measured.subjects = measured.subjects.map((row) => ({ ...row, ...lights.subjects[row.id] }));
	const under = underFloor(measured);
	return { coverage: "rendered-shot-frame", frame: state.frame, ...measured, ...(under ? { underFloor: under } : {}),
		...(lights?.notDrawn ? { lightsNotDrawn: lights.notDrawn } : {}), ...(lights?.aimNotFound ? { aimNotFound: lights.aimNotFound } : {}), ...(lights?.error ? { lightsError: lights.error } : {}),
		// hdrLoaded: whether the drawn frame lights with that map (the kernel draws the built-in maps, cc-gpu pmrem.rs)
		look: { preset, envLight, ao, ...(hdr ? { hdr, hdrLoaded: isBuiltinHdrId(hdr), hdrRotation, hdrIntensity, hdrBackground } : {}) } };
}

/** The camera a frame was drawn through, as the capture made it (stage-capture.jsx): a copy of the shot camera at the
 * frame's aspect, unless a view offset already fixes it. */
function drawnView(camera, width, height) {
	const view = camera.clone();
	if (!view.view?.enabled) view.aspect = width / height;
	view.updateProjectionMatrix();
	view.updateMatrixWorld(true);
	return view;
}

/** The drawn lights against each shown subject (stage-light-facts.js), read from the scene the frame `drawn`
 * { data, width, height, camera: the camera the frame was drawn through, scene: the drawn scene, when the port hands
 * them (the kernel's, src/kernel/r-light.js) } was rendered from, else from the published stage scene; null when
 * there is neither. */
function drawnLightFacts(characters, state, ports, drawn) {
	const scene = drawn.scene ?? stageScene();
	if (!scene || typeof ports.bounds !== "function") return null;
	const boundsOf = (subject) => { try { return ports.bounds({ entity: subject, frame: state.frame, state }); } catch { return null; } };
	const subjects = characters.filter((character) => !character.hidden).map((subject) => ({ subject, bounds: boundsOf(subject) }));
	const { width, height } = drawn, camera = drawn.camera ? drawnView(drawn.camera, width, height) : shotView(state, width, height);
	return stageLightFacts(scene, { subjects, keyLight: state.stage?.keyLight, view: { camera, width, height }, image: drawn, state, ports });
}

/** Puts the lighting check on a verify_result answer, or its reason in unsupportedReasons. Answers a promise; the
 * answer's keys keep the places they had when the check was synchronous (lighting where it was put first). */
export async function verifyLighting(result, ids, state, ports) {
	result.checks = { ...result.checks, lighting: undefined };
	result.unsupportedReasons.lighting = undefined;
	try {
		result.checks.lighting = await lightingChecks(ids, state, ports);
		delete result.unsupportedReasons.lighting;
	} catch (error) {
		delete result.checks.lighting;
		if (!(error instanceof StudioProtocolError)) { delete result.unsupportedReasons.lighting; throw error; }
		result.unsupportedReasons.lighting = error.message;
	}
}
