// frame_shot's view of the whole shot, read from lenient compiles of its named subjects' installed takes (the kernel's:
// kernel/motion-held.js heldSubjects, cc-motion v3 bound subjects.rs). A take is compiled again for the body it was made
// for (take.scale), so its joints are where the stage draws them; a raw take is its own track.
// over: "shot" fits one camera to every pose of the shot; any other framing that holds the shot still says what it will miss.
import { asOut, heldCamera, heldSubjects } from "../kernel/motion-held.js";
import { characterPlacement } from "../kernel/motion-input.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import { framingWindow, shotRange } from "./shot-target.js";
import { sampleContactSheetFrames } from "../studio-contact-sheet.js";
import { FRAMING_ANGLES, FRAMING_FRACTIONS, FRAMING_LEVELS } from "../studio-agent-commands.js";
import { focalMmToFov } from "../shot.js";
import { fail } from "./shared.js";

const SAMPLES = 24, FPS = 24;

function shotSubjects(ids, raw, ports) {
	const characters = ids.map(id => raw.characters.find(character => character.id === id));
	if (!characters.length || characters.some(character => !character)) return null;
	const motion = ports.storeDomain?.("motion");
	const subjects = characters.map(character => ({
		character: characterPlacement(character, bodyScale(character)),
		take: motion?.motionFor?.(character.id) ?? null,
	}));
	return subjects.some(subject => subject.take) ? subjects : null;
}

/** A moving camera or another pose consumer needs the actual merged frames. */
export function compiledSubjects(ids, raw, ports, requireAll, sampleFrames) {
	const subjects = shotSubjects(ids, raw, ports);
	if (!subjects) return null;
	const data = heldSubjects(subjects, ports.state().objects, raw.frameCount, requireAll, FPS, sampleFrames);
	return data && { characters: data.characters.map(id => raw.characters.find(character => character.id === id)), out: asOut(data) };
}

const DEFAULT_FOCAL_MM = 35;
const lensOf = (raw, focalMm) => ({ tanV: Math.tan(focalMmToFov(focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM, raw.filmback.sensorId, raw.filmback.aspectRatio) / 2), aspect: raw.filmback.aspectRatio });

/** args for owner().frame with over: "shot" resolved to an exact camera, and the report for checks.held. */
export function resolveOverShot(args, { raw, shots, ports }) {
	if (args.over !== "shot") return { args };
	const intent = args.framing?.intent;
	if (!intent) fail("INVALID_ARGUMENT", 'over: "shot" fits a camera to the framing intent; framing.exact already names one.');
	if (args.keyAtFrame !== undefined) fail("INVALID_ARGUMENT", 'over: "shot" holds one camera for the whole shot; keyAtFrame adds a key at one frame.');
	const { range } = framingWindow(args, raw, shots), frames = sampleContactSheetFrames(range, raw.frameCount, SAMPLES);
	const { over: _, ...rest } = args, subjects = shotSubjects(args.subjectIds, raw, ports);
	const lens = lensOf(raw, intent.focalMm), turn = (intent.side === "right" ? -1 : 1) * FRAMING_ANGLES[intent.view];
	const yaw = subjects?.[0].character.rot ?? 0, asked = yaw + turn;
	const answer = subjects && heldCamera(subjects, ports.state().objects, raw.frameCount, frames, {
		...lens, asked, mirror: yaw - turn, fixedLens: intent.focalMm !== undefined,
		fraction: FRAMING_FRACTIONS[intent.size], levelShare: FRAMING_LEVELS[intent.level],
	});
	if (!answer) fail("TARGET_NOT_READY", 'over: "shot" reads every named subject\'s installed take; run motion.compile with install: true for each first, or frame one pose without over.');
	const { result: fit, span } = answer;
	if (!fit) fail("TARGET_NOT_READY", "The subject's take has no compiled frame in this shot.");
	const point = ([x, y, z]) => ({ x, y, z }), focalMm = Math.round((intent.focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM) * fit.lensFactor);
	return { args: { ...rest, over: "shot", framing: { exact: { position: point(fit.eye), lookAt: point(fit.lookAt), focalMm } } },
		held: { span, frames, hidden: fit.hidden, outOfFrame: fit.outOfFrame, askedDeg: asked, chosenDeg: fit.chosen } };
}

/** { checks.held, warning } for a shot that now holds one camera: what it misses over the shot's frames. Nothing to say: {}. */
export function heldReport(plan, shot, { raw, ports, over }) {
	// Preset-only owners may return subject ids without a resolved camera.
	if (!plan.details.framing || (!over && (shot.cameraKeys?.length ?? 0) > 1)) return {};
	const frames = over?.frames ?? sampleContactSheetFrames(shotRange(shot), raw.frameCount, SAMPLES);
	const subjects = over ? null : shotSubjects(plan.details.subjectIds, raw, ports);
	if (!over && !subjects) return {};
	const { framing } = plan.details, cam = { eye: [framing.pos.x, framing.pos.y, framing.pos.z], lookAt: lookOf(framing) };
	const tanV = Math.tan((framing.fovDeg * Math.PI) / 360);
	const checked = subjects && heldCamera(subjects, ports.state().objects, raw.frameCount, frames, { tanV, aspect: raw.filmback.aspectRatio }, cam);
	if (!over && !checked) return {};
	const { hidden, outOfFrame } = over ?? checked.result;
	if (!over && !hidden.length && !outOfFrame.length) return {};
	const missing = hidden.length || outOfFrame.length;
	// the travelling camera is named where it would move: the subjects' middle goes over more than half the width this picture holds at them
	const span = (over ?? checked).span;
	const travels = span && span.extentM > Math.hypot(...cam.eye.map((v, k) => v - span.middle[k])) * tanV * raw.filmback.aspectRatio;
	return { held: { frames, hidden, outOfFrame, ...(over ? { askedDeg: over.askedDeg, chosenDeg: over.chosenDeg } : {}) },
		...(missing ? { warning: { code: "HELD_SHOT", id: shot.id, message: `Held camera misses ${[hidden.length ? `${hidden.length} hidden` : "", outOfFrame.length ? `${outOfFrame.length} out of frame` : ""].filter(Boolean).join(", ")} of ${frames.length} sampled frames (checks.held)${travels ? '; over: "travel" moves with them' : ''}.` } } : {}) };
}

const lookOf = ({ pos, yaw, pitch }) => [pos.x - Math.sin(yaw) * Math.cos(pitch), pos.y + Math.sin(pitch), pos.z - Math.cos(yaw) * Math.cos(pitch)];
