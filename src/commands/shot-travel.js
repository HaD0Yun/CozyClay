// frame_shot over: "travel": the camera travels with the named subjects through the shot on a rail the Studio lays from their
// installed takes (camera-travel.js), aimed at them, at the asked size, view, side and level. Subjects whose middle stays inside
// half the width a held frame of that size holds get the held fit (over: "shot") instead, and the answer says so. The answer
// measures the camera track the Studio plays (camera-direction.js), frame by frame, and names what the rail replaced.
import { buildRail } from "../camera-follow.js";
import { castAimPoint } from "../camera-direction.js";
import { planTravel, travelChecks, travelTrack } from "../camera-travel.js";
import { createCameraBlock, updateCameraBlock } from "../camera-block.js";
import { railFollowForNewGeometry } from "../camera-rail-schedule.js";
import { shotAtFrame } from "../kernel/bind/camera.js";
import { FRAMING_ANGLES, FRAMING_FRACTIONS, FRAMING_LEVELS } from "../studio-agent-commands.js";
import { focalMmToFov } from "../shot.js";
import { solidsOf } from "../solid-shape.js";
import { TIMELINE_FPS } from "../timeline-defaults.js";
import { WORLD } from "../world-scale.js";
import { compiledSubjects } from "./shot-held.js";
import { fail, shotLabel } from "./shared.js";

const DEG = Math.PI / 180, DEFAULT_FOCAL_MM = 35;
const span = list => (list.length ? (list.length === 1 ? `${list[0]}` : `${list[0]}-${list.at(-1)}`) : "");

/** The travel framing's answer, or the held one (held(args)) when the subjects do not travel. ctx: { raw, ports, owner, setRail, patchShot, held }. */
export function travelFrame(args, { raw, ports, owner, setRail, patchShot, held }) {
	const intent = args.framing?.intent;
	if (!intent) fail("INVALID_ARGUMENT", 'over: "travel" lays a rail for the framing intent; framing.exact already names one camera.');
	if (args.keyAtFrame !== undefined) fail("INVALID_ARGUMENT", 'over: "travel" lays one rail for the whole shot; keyAtFrame adds a key at one frame.');
	const pick = () => (args.shotId ? owner().read().find(row => row.id === args.shotId) : shotAtFrame(owner().read(), raw.view?.frame ?? 0));
	if (args.shotId && !pick()) fail("STALE_TARGET", `Shot ${args.shotId} is not in this scene.`);
	const out = compiledSubjects(args.subjectIds, raw, ports, true)?.out;
	if (!out) fail("TARGET_NOT_READY", 'over: "travel" reads every named subject\'s installed take; install one for each first, or frame one pose without over.');
	// no shot holds the playhead: the held framing makes one first, as frame_shot does, and the rail goes on it
	const made = pick() ? null : owner().frame({ subjectIds: args.subjectIds, framing: args.framing }).details.shotId, shots = owner().read();
	const shot = pick() ?? shots.find(row => row.id === made) ?? (shots.length === 1 ? shots[0] : null);
	if (!shot) fail("TARGET_NOT_READY", "No shot holds the playhead; name shotId, or add a shot with shot.create.");
	const railFollow = railFollowForNewGeometry(shot.camera?.railFollow, shot.endFrame - shot.startFrame + 1);
	const [first, last] = railFollow?.mode === "range" ? [shot.startFrame + railFollow.startFrame, shot.startFrame + railFollow.endFrame] : [shot.startFrame, shot.endFrame];
	const frames = Array.from({ length: last - first + 1 }, (_, k) => first + k), aspect = raw.filmback.aspectRatio, solids = solidsOf(ports.state().objects);
	// the rail's lens: the intent's or the scene's, in whole millimetres, and the plan is made for that lens
	const focalMm = Math.round(intent.focalMm ?? raw.camera?.focalMm ?? DEFAULT_FOCAL_MM), fov = focalMmToFov(focalMm, raw.filmback.sensorId, aspect), aim = args.subjectIds.slice(0, 4);
	const cast = { characters: raw.characters, objects: raw.objects, shots: owner().read(), frameCount: raw.frameCount, fps: TIMELINE_FPS,
		clipOf: character => raw.targets?.get(character.id)?.motion ?? character.sessionMotion ?? null };
	// the rail aims at the middle of the subjects' aim points (a character's chest), so the distance holds them about that point
	const aimAt = frame => { const at = aim.map(id => castAimPoint(id, frame, cast)), mean = axis => at.reduce((sum, point) => sum + point[axis], 0) / at.length; return at.every(Boolean) ? { x: mean("x"), y: mean("y"), z: mean("z") } : undefined; };
	const plan = planTravel(out, frames, { tanV: Math.tan(fov / 2), aspect, fraction: FRAMING_FRACTIONS[intent.size], levelShare: FRAMING_LEVELS[intent.level],
		turnDeg: (intent.side === "right" ? -1 : 1) * FRAMING_ANGLES[intent.view], fps: TIMELINE_FPS, solids, limit: WORLD.position, maxHeight: WORLD.railHeight, aimAt });
	if (!plan) fail("TARGET_NOT_READY", "The subjects' takes have no compiled frame in this shot.");
	if (!plan.travels) {
		const answer = held({ ...args, shotId: shot.id, over: "shot" });
		return { ...answer, warnings: [{ code: "NOT_TRAVELLING", id: shot.id, message: `Subjects' middle stays within ${plan.extentM.toFixed(1)} m, under half the width of a held ${intent.size} (${plan.holdsM.toFixed(1)} m): held, no rail.` }, ...answer.warnings] };
	}
	const before = createCameraBlock(shot.camera), keysBefore = shot.cameraKeys.length;
	setRail({ shotId: shot.id, points: plan.points, height: plan.height, aim, focalMm });
	// the rail is turned to its subjects alone: an angle set by hand and a recorded aim go with the rail they were made on
	patchShot(shot.id, row => ({ ...row, camera: updateCameraBlock(row.camera, { dollyTiming: plan.dollyTiming, head: null, aimTake: null }) }));
	// what the Studio plays: its camera track over the shot, measured on the subjects' joints
	const laid = owner().read().find(row => row.id === shot.id);
	cast.shots = owner().read();
	const cams = travelTrack({ shot: laid, frameCount: raw.frameCount, fps: TIMELINE_FPS, aimAt: (id, frame) => castAimPoint(id, frame, cast), filmback: raw.filmback, fovDeg: fov / DEG });
	const { middle, hiddenFrames, sampled, ...checks } = travelChecks(out, cams, { aspect, solids }), metres = buildRail(createCameraBlock(laid.camera).cameraRail)?.length ?? 0, seconds = (last - first) / TIMELINE_FPS;
	const speed = seconds > 0 ? metres / seconds : 0, shown = `${checks.inPicture}/${checks.frames} frames with every joint in the picture`, removed = made ? 0 : keysBefore - laid.cameraKeys.length;
	const replaced = [removed ? `${removed} camera key${removed === 1 ? "" : "s"} removed` : "", before.cameraRail ? "the earlier rail replaced" : "", before.head ? "its hand turn removed" : "", before.aimTake ? "its recorded aim removed" : ""].filter(Boolean);
	const warnings = [
		...(plan.nearerM > 0.05 ? [{ code: "TRAVEL_WALLS", id: shot.id, message: `Walls: camera up to ${plan.nearerM.toFixed(1)} m nearer at frames ${span(plan.nearerFrames)}, subjects larger there.` }] : []),
		...(plan.clamped ? [{ code: "TRAVEL_BOUNDS", id: shot.id, message: "Part of the rail is kept inside the world's bounds; the camera is nearer there." }] : []),
		...(checks.inPicture < checks.frames ? [{ code: "TRAVEL_CLIPPED", id: shot.id, message: `Out of the picture at ${checks.frames - checks.inPicture} of ${checks.frames} frames, from frame ${checks.clipped[0]} (checks.travel).` }] : []),
		...(checks.screenFraction[1] < 0.8 * FRAMING_FRACTIONS[intent.size] ? [{ code: "TRAVEL_SIZE", id: shot.id, message: `Whole bodies kept in the picture: ${checks.screenFraction[1]} of its height at most, asked ${FRAMING_FRACTIONS[intent.size]} (${intent.size}).` }] : []),
		...(hiddenFrames ? [{ code: "TRAVEL_HIDDEN", id: shot.id, message: `Hidden by the set at ${hiddenFrames} of ${sampled} sampled frames, from frame ${checks.hidden[0]}; another view or side may clear it.` }] : []),
	];
	return { affectedIds: [shot.id], summary: `Framed ${shotLabel(laid)} on a rail with ${args.subjectIds.join(", ")}: ${metres.toFixed(1)} m over ${seconds.toFixed(1)} s (${speed.toFixed(2)} m/s), ${checks.derivedSize}, ${shown}${replaced.length ? `; ${replaced.join(", ")}` : ""}.`.slice(0, 240),
		checks: { derivedSize: checks.derivedSize, screenFraction: middle, clipped: checks.clipped.length > 0, behindCamera: checks.behindCamera.length > 0, occluded: checks.hidden.length > 0,
			travel: { ...checks, railM: +metres.toFixed(2), speedMps: +speed.toFixed(2), distanceM: +plan.distanceM.toFixed(2), points: plan.points.length } }, warnings };
}
