// The frame planner, held fit and travelling camera must work on the same cut,
// even if the playhead is somewhere else. A window is half-open in the tools
// and inclusive in the shot document.
import { createShot, shotAtFrame } from "../kernel/camera-kernel.js";
import { StudioProtocolError } from "../studio-agent-protocol.js";

export const shotRange = shot => ({ startFrame: shot.startFrame, endFrameExclusive: shot.endFrame + 1 });

/** Read the destination without creating an id or changing a shot. */
export function framingWindow({ shotId, range }, state, shots) {
	const byId = shotId && shots.find(s => s.id === shotId);
	if (shotId && !byId) throw new StudioProtocolError("STALE_TARGET", `Shot ${shotId} is not in this scene.`);
	if (range) {
		const { startFrame, endFrameExclusive } = range;
		if (!Number.isSafeInteger(startFrame) || !Number.isSafeInteger(endFrameExclusive) || startFrame < 0 || endFrameExclusive <= startFrame || endFrameExclusive > state.frameCount)
			throw new StudioProtocolError("INVALID_RANGE", `Choose a nonempty frame range inside [0, ${state.frameCount}).`);
		const shot = byId || shots.find(s => s.startFrame < endFrameExclusive && s.endFrame >= startFrame);
		if (shot && (shot.startFrame !== startFrame || shot.endFrame + 1 !== endFrameExclusive))
			throw new StudioProtocolError("INVALID_RANGE", `Shot ${shot.id} covers [${shot.startFrame}, ${shot.endFrame + 1}). Frame it by shotId or choose a free range.`);
		return { shot, range };
	}
	const shot = byId || shotAtFrame(shots, state.frame ?? state.view?.frame ?? 0) || shots.find(s => s.id === state.selectedShotId);
	if (!shot && shots.length) throw new StudioProtocolError("AMBIGUOUS_TARGET", "No shot owns this frame. Name a shotId or a free range.");
	return { shot, range: shot ? shotRange(shot) : { startFrame: 0, endFrameExclusive: state.frameCount } };
}

/** A new cut stays private until framing, validation and any rail planning have succeeded. */
export function frameTarget(args, state) {
	const { shots } = state.shotDocument;
	const { shot: existing, range } = framingWindow(args, state, shots);
	const shot = existing ?? createShot(`Shot ${shots.length + 1}`, range.startFrame, range.endFrameExclusive - 1);
	const existingKey = shot.cameraKeys[0];
	const hold = args.over === "shot" || (args.keyAtFrame === undefined && shot.cameraKeys.length <= 1);
	const frame = hold ? (existingKey?.frame ?? shot.startFrame) : args.keyAtFrame ?? state.frame;
	if (frame < shot.startFrame || frame > shot.endFrame || shot.endFrame >= state.frameCount)
		throw new StudioProtocolError("INVALID_RANGE", "Framing/key frame must be inside the shot range.");
	return { shot, created: !existing, existingKey, hold, frame };
}
