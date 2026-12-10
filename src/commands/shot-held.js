// frame_shot's view of the whole shot, read from lenient compiles of its named subjects' installed takes (the kernel's:
// kernel/motion-held.js heldSubjects, cc-motion v3 bound subjects.rs). A take is compiled again for the body it was made
// for (take.scale), so its joints are where the stage draws them; a raw take is its own track.
// over: "shot" fits one camera to every pose of the shot; any other framing that holds the shot still says what it will miss.
import { asOut, fitHeld, heldIssues, heldSubjects } from "../kernel/motion-held.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import { shotAtFrame, travelSpan } from "../kernel/bind/camera.js";
import { sampleContactSheetFrames } from "../studio-contact-sheet.js";
import { FRAMING_ANGLES, FRAMING_FRACTIONS, FRAMING_LEVELS } from "../studio-agent-commands.js";
import { focalMmToFov } from "../shot.js";
import { solidsOf } from "../kernel/solid-kernel.js";
import { fail } from "./shared.js";

const SAMPLES = 24, FPS = 24;

/** { characters, out } of the named subjects' installed takes merged into one compile `out` (kernel/motion-held.js asOut), or null. */
export function compiledSubjects(ids, raw, ports, requireAll) {
	const characters = ids.map(id => raw.characters.find(character => character.id === id));
	if (!characters.length || characters.some(character => !character)) return null;
	const subjects = characters.map(character => {
		const { adaptedRig: _rig, rigImport: _import, ...row } = character;
		return { character: { ...row, bodyScale: bodyScale(character) }, take: ports.storeDomain?.("motion")?.motionFor?.(character.id) ?? null };
	});
	const data = heldSubjects(subjects, ports.state().objects, raw.frameCount, requireAll, FPS);
	return data && { characters: data.characters.map(id => characters.find(character => character.id === id)), out: asOut(data) };
}

const shotFrames = (shot, frameCount) => {
	const start = shot?.startFrame ?? 0, end = shot ? shot.endFrame + 1 : frameCount;
	return sampleContactSheetFrames({ startFrame: start, endFrameExclusive: end }, frameCount, SAMPLES);
};
const DEFAULT_FOCAL_MM = 35;
const lensOf = (raw, focalMm) => ({ tanV: Math.tan(focalMmToFov(focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM, raw.filmback.sensorId, raw.filmback.aspectRatio) / 2), aspect: raw.filmback.aspectRatio });

/** args for owner().frame with over: "shot" resolved to an exact camera, and the report for checks.held. */
export function resolveOverShot(args, { raw, shots, ports }) {
	if (args.over !== "shot") return { args };
	const intent = args.framing?.intent;
	if (!intent) fail("INVALID_ARGUMENT", 'over: "shot" fits a camera to the framing intent; framing.exact already names one.');
	if (args.keyAtFrame !== undefined) fail("INVALID_ARGUMENT", 'over: "shot" holds one camera for the whole shot; keyAtFrame adds a key at one frame.');
	const { over: _, ...rest } = args, compiled = compiledSubjects(args.subjectIds, raw, ports, true), out = compiled?.out;
	if (!out) fail("TARGET_NOT_READY", 'over: "shot" reads every named subject\'s installed take; run motion.compile with install: true for each first, or frame one pose without over.');
	const character = compiled.characters[0];
	const shot = args.shotId ? shots.find(s => s.id === args.shotId) : shotAtFrame(shots, raw.view?.frame ?? 0), frames = shotFrames(shot, raw.frameCount);
	const lens = lensOf(raw, intent.focalMm), turn = (intent.side === "right" ? -1 : 1) * FRAMING_ANGLES[intent.view], asked = (character.rot ?? 0) + turn;
	const fit = fitHeld(out, frames, { asked, mirror: (character.rot ?? 0) - turn, fixedLens: intent.focalMm !== undefined, ...lens, solids: solidsOf(ports.state().objects), fraction: FRAMING_FRACTIONS[intent.size], levelShare: FRAMING_LEVELS[intent.level] });
	if (!fit) fail("TARGET_NOT_READY", "The subject's take has no compiled frame in this shot.");
	const point = ([x, y, z]) => ({ x, y, z }), focalMm = Math.round((intent.focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM) * fit.lensFactor);
	return { args: { ...rest, over: "shot", framing: { exact: { position: point(fit.eye), lookAt: point(fit.lookAt), focalMm } } },
		held: { out, frames, hidden: fit.hidden, outOfFrame: fit.outOfFrame, askedDeg: asked, chosenDeg: fit.chosen } };
}

/** { checks.held, warning } for a shot that now holds one camera: what it misses over the shot's frames. Nothing to say: {}. */
export function heldReport(plan, shot, { raw, ports, over }) {
	if (!over && (shot.cameraKeys?.length ?? 0) > 1) return {};
	const out = over ? null : compiledSubjects(plan.details.subjectIds, raw, ports, false)?.out;
	if (!out && !over) return {};
	const { framing } = plan.details, cam = { eye: [framing.pos.x, framing.pos.y, framing.pos.z], lookAt: lookOf(framing) };
	const frames = over?.frames ?? shotFrames(shot, raw.frameCount), { hidden, outOfFrame } = over ?? heldIssues(out, cam, frames, { tanV: Math.tan((framing.fovDeg * Math.PI) / 360), aspect: raw.filmback.aspectRatio, solids: solidsOf(ports.state().objects) });
	if (!over && !hidden.length && !outOfFrame.length) return {};
	const missing = hidden.length || outOfFrame.length;
	// the travelling camera is named where it would move: the subjects' middle goes over more than half the width this picture holds at them
	const span = missing ? travelSpan(over?.out ?? out, frames) : null, tanV = Math.tan((framing.fovDeg * Math.PI) / 360);
	const travels = span && span.extentM > Math.hypot(...cam.eye.map((v, k) => v - span.middle[k])) * tanV * raw.filmback.aspectRatio;
	return { held: { frames, hidden, outOfFrame, ...(over ? { askedDeg: over.askedDeg, chosenDeg: over.chosenDeg } : {}) },
		...(missing ? { warning: { code: "HELD_SHOT", id: shot.id, message: `Held camera misses ${[hidden.length ? `${hidden.length} hidden` : "", outOfFrame.length ? `${outOfFrame.length} out of frame` : ""].filter(Boolean).join(", ")} of ${frames.length} sampled frames (checks.held)${travels ? '; over: "travel" moves with them' : ''}.` } } : {}) };
}

const lookOf = ({ pos, yaw, pitch }) => [pos.x - Math.sin(yaw) * Math.cos(pitch), pos.y + Math.sin(pitch), pos.z - Math.cos(yaw) * Math.cos(pitch)];
