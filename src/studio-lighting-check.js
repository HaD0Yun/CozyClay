// verify_result checks ["lighting"]: how the shot frame is exposed, measured from
// the pixels the export path renders (the same frame capture_frame and the
// contact sheets show), not from the light settings. The agent reads the
// numbers; it does not have to judge darkness from a thumbnail. The frame and
// the scene it was drawn from are the kernel's (src/kernel/r-light.js).
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { entityWorldBounds } from "./studio-agent-commands.js";
import { focalMmToFov } from "./shot.js";
import { normalizeLighting } from "./stage-lighting.js";
import { isBuiltinHdrId } from "./stage-hdr.js";
import { canDrawLightingFrame, drawLightingFrame } from "./kernel/r-light.js";
import { aimOf, boxOf, factCall, withSessionCamera } from "./kernel/facts-call.js";
import { loadViewWasm } from "./kernel/view-wasm.js";
import { light_frame as lightFrame } from "./kernel/viewport/cc_viewport.js";

// The pixel statistics, the pixel boxes and the readability floors are the kernel's (crate cc-viewport light_facts.rs
// frame_lighting; crate cc-measure page_facts.rs pixel_box, under_floor); the light facts are read from the drawn scene
// the kernel holds for the frame (light_facts.rs scene_facts, through src/kernel/r-light.js).
await loadViewWasm().catch(() => null);

/**
 * Exposure statistics of one RGBA frame (rows bottom-up, as the GPU reads them
 * back) and of pixel boxes inside it: meanLuma 0..1, clippedPct and crushedPct
 * of the whole frame; per box its meanLuma and contrast (the spread between
 * the 5th and 95th luma percentile, 0..1) and the median luma around it. A box is
 * { id, x0, y0, x1, y1 } in pixels with y up, or { id } alone when the subject is out of frame.
 */
export const frameLighting = ({ data, width, height }, boxes = []) => JSON.parse(lightFrame(data, width, height, JSON.stringify(boxes)));

/** What is under a readability floor (on the 16..235 scale: the frame's mean under 43, a body's median at black):
 * { floor, frameLuma when the frame's mean is under its floor, subjects [{ id, luma, around }] whose body's median is at
 * its floor or under }, or null. */
export const underFloor = ({ frameLuma, subjects }) => factCall("measure.underFloor", { frameLuma, subjects });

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
	state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-call.js)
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
	const subjects = characters.map((character) => { const bounds = character.hidden ? null : entityWorldBounds(character, state, ports); return { id: character.id, bounds: boxOf(bounds) }; });
	const boxes = factCall("measure.lightingBoxes", { subjects, camera: aimOf(state.camera), fov: focalMmToFov(state.camera.focalMm, state.filmback.sensorId, image.width / image.height), width: image.width, height: image.height });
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

/** The drawn lights against each shown subject (light_facts.rs scene_facts), read from the scene the frame `drawn`
 * { data, width, height, scene: the drawn scene the kernel holds for it } was rendered from; null when the frame comes
 * with no such scene. Each subject goes with the bounds port's posed points and bones. */
function drawnLightFacts(characters, state, ports, drawn) {
	if (typeof drawn?.scene?.facts !== "function" || typeof ports.bounds !== "function") return null;
	const boundsOf = (subject) => { try { return ports.bounds({ entity: subject, frame: state.frame, state }); } catch { return null; } };
	const subjects = characters.filter((character) => !character.hidden).map((subject) => {
		const bounds = boundsOf(subject);
		if (!bounds) return { id: subject.id, bounds: null };
		let posed = bounds.points;
		if (!posed && !subject.renderer) posed = boundsOf(subject)?.points;
		return { id: subject.id, bounds: boxOf(bounds), posed: posed ?? [], points: bounds.points ?? [], bones: bounds.bones ?? [] };
	});
	const keyLight = state.stage?.keyLight, lightIds = state.objects.filter((o) => o.renderer === "light").map((o) => o.id);
	return drawn.scene.facts({ subjects, keyLight: keyLight ? { x: keyLight.x, y: keyLight.y, z: keyLight.z } : null, lightIds });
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
