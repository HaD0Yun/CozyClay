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

const point = ([x, y, z]) => ({ x, y, z });
const cameraOf = (fit, focalMm) => ({ position: point(fit.eye), lookAt: point(fit.lookAt), focalMm });

// Start from the composition at the key. Use one set of sampled poses for
// the adjustment and its checks, including for dry-run candidates.
function gestureRoom(args, raw, ports) {
	return (camera, shot) => {
		const subjects = shotSubjects(args.subjectIds, raw, ports);
		if (!subjects) return;
		const frames = sampleContactSheetFrames(shotRange(shot), raw.frameCount, SAMPLES);
		const opts = { ...lensOf(raw, camera.focalMm), gestureRoom: subjects.every(s => s.take) };
		const xyz = ({ x, y, z }) => [x, y, z];
		const cam = { eye: xyz(camera.position), lookAt: xyz(camera.lookAt) };
		const checked = heldCamera(subjects, ports.state().objects, raw.frameCount, frames, opts, cam);
		if (!checked) return;
		const { span, result } = checked;
		const { eye, lookAt, ...checks } = result;
		return { frames, span, ...checks, ...(eye && lookAt && { camera: cameraOf(result, camera.focalMm) }) };
	};
}

function shoulderView(args, raw, shots, range) {
	const { overShoulderOf: id, foregroundSide } = args.framing;
	if (args.subjectIds.length !== 1 || id === args.subjectIds[0] || args.over === "travel") {
		fail("INVALID_ARGUMENT", "overShoulderOf needs one different subject and a held camera.");
	}
	const near = raw.characters.findIndex(c => c.id === id);
	if (near < 0) fail("STALE_TARGET", "The foreground character is no longer here.");
	if (raw.characters[near].hidden) fail("TARGET_NOT_READY", "The foreground character is hidden.");
	const prior = shots.find(s => s.endFrame + 1 === range.startFrame);
	const pos = prior?.cameraKeys?.at(-1)?.framing?.pos;
	const left = foregroundSide ? foregroundSide === "left" : near > raw.characters.findIndex(c => c.id === args.subjectIds[0]);
	return { shoulderSide: left ? 1 : -1, ...(!foregroundSide && pos && (!prior.camera || prior.camera.mode === "keys") ? { previousEye: [pos.x, pos.y, pos.z] } : {}) };
}

/** Resolve a held view to a single ordinary camera key and its sampled checks. */
export function resolveOverShot(args, { raw, shots, ports }) {
	const foreground = args.framing?.overShoulderOf;
	if (!foreground && args.over !== "shot") {
		const medium = args.over === undefined && args.framing?.intent?.size === "medium shot";
		// A key inside a new cut chooses the reference pose for its one camera.
		// Keys on an existing cut are individually authored, even the first one.
		const editKey = medium && args.keyAtFrame !== undefined && framingWindow(args, raw, shots).shot;
		return medium && !editKey ? { args, fitHeldAim: gestureRoom(args, raw, ports) } : { args };
	}
	const intent = args.framing?.intent;
	if (!intent && !foreground) fail("INVALID_ARGUMENT", 'over: "shot" fits a camera to the framing intent; framing.exact already names one.');
	if (args.keyAtFrame !== undefined) fail("INVALID_ARGUMENT", 'over: "shot" holds one camera for the whole shot; keyAtFrame adds a key at one frame.');
	const { range } = framingWindow(args, raw, shots), frames = sampleContactSheetFrames(range, raw.frameCount, SAMPLES);
	const options = foreground ? shoulderView(args, raw, shots, range) : {};
	const subjects = shotSubjects(foreground ? [...args.subjectIds, foreground] : args.subjectIds, raw, ports);
	if (intent) {
		const turn = (intent.side === "right" ? -1 : 1) * FRAMING_ANGLES[intent.view], yaw = subjects?.[0].character.rot ?? 0;
		Object.assign(options, { asked: yaw + turn, mirror: yaw - turn, fixedLens: intent.focalMm !== undefined,
			fraction: FRAMING_FRACTIONS[intent.size], levelShare: FRAMING_LEVELS[intent.level] });
	}
	const baseLens = intent?.focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM;
	const answer = subjects && heldCamera(subjects, ports.state().objects, raw.frameCount, frames, { ...lensOf(raw, baseLens), ...options });
	if (foreground && !answer?.result) fail("TARGET_NOT_READY", "overShoulderOf needs two distinct, upright actors with installed takes. Use framing.exact for a custom view.");
	if (!answer) fail("TARGET_NOT_READY", 'over: "shot" reads every named subject\'s installed take; run motion.compile with install: true for each first, or frame one pose without over.');
	const { result: fit, span } = answer;
	if (!fit) fail("TARGET_NOT_READY", "The subject's take has no compiled frame in this shot.");
	const lens = baseLens * fit.lensFactor;
	const focalMm = foreground ? lens : Math.round(lens);
	return { args: { ...args, over: "shot", framing: { exact: cameraOf(fit, focalMm) } },
		held: { span, frames, hidden: fit.hidden, outOfFrame: fit.outOfFrame, ...(intent && { askedDeg: options.asked }), chosenDeg: fit.chosen } };
}

/** { checks.held, warning } for a shot that now holds one camera: what it misses over the shot's frames. Nothing to say: {}. */
export function heldReport(plan, shot, { raw, ports, over }) {
	// Preset-only owners may return subject ids without a resolved camera.
	if (!plan.details.framing || (!over && (shot.cameraKeys?.length ?? 0) > 1)) return {};
	const fit = plan.details.heldFit;
	if (fit && !fit.hidden.length && !fit.outOfFrame.length && fit.aimY === undefined && fit.shiftM === undefined) return {};
	over ??= fit;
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
	const held = { frames, hidden, outOfFrame };
	if (over?.askedDeg !== undefined) held.askedDeg = over.askedDeg;
	if (over?.chosenDeg !== undefined) held.chosenDeg = over.chosenDeg;
	if (fit?.aimY !== undefined) held.aimY = fit.aimY;
	if (fit?.shiftM !== undefined) held.shiftM = fit.shiftM;
	if (!missing) return { held };
	const message = fit?.bottomOnly && !hidden.length && !travels
		? `Only the bottom edge crops joints in ${outOfFrame.length} of ${frames.length} sampled frames (checks.held). Check the intended medium crop.`
		: `Held camera misses ${[hidden.length ? `${hidden.length} hidden` : "", outOfFrame.length ? `${outOfFrame.length} out of frame` : ""].filter(Boolean).join(", ")} of ${frames.length} sampled frames (checks.held)${travels ? '; over: "travel" moves with them' : ''}.`;
	return { held, warning: { code: "HELD_SHOT", id: shot.id, message } };
}

const lookOf = ({ pos, yaw, pitch }) => [pos.x - Math.sin(yaw) * Math.cos(pitch), pos.y + Math.sin(pitch), pos.z - Math.cos(yaw) * Math.cos(pitch)];
