import { PerspectiveCamera } from "three";
import { surfacePointIn } from "./surface-pick.js";
import { createCameraBlock, removeCameraRail, updateCameraBlock } from "../camera-block.js";
import { addShotAtFrame, appendShotGrowingTake, cutAtFrame, duplicateShot, removeShot, reorderShot, resizeShot,
	renameShot, moveCameraKey, removeCameraKey, shotAtFrame } from "../cuts.js";
import { clampRailRange, railFollowForNewGeometry } from "../camera-rail-schedule.js";
import { createShotAuthoringDocument } from "../shot-authoring.js";
import { repairOptics } from "../camera-optics.js";
import { repairReview } from "../shot-review.js";
import { createStableItemId } from "../stable-items.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { keyTakesEdit, shotWithLens } from "../shot-lens.js";
import { fovToFocalMm } from "../shot.js";
import { withOwnMove } from "../shot-split.js";
import { sampleAt } from "../sample-at.js";
import { captureFraming } from "../camera-move.js";
import { ko } from "../locale.js";
import { sameJson } from "../same-json.js";

const empty = createShotAuthoringDocument({ frameCount: 240 });
export const timelineOf = scene => scene.shotDocument ?? empty;

function refit(document) {
	const fitted = createShotAuthoringDocument(document);
	fitted.shots = fitted.shots.map(shot => {
		const range = shot.camera.railFollow;
		if (range?.mode !== "range") return shot;
		const railFollow = { mode: "range", ...clampRailRange(range, shot.endFrame - shot.startFrame + 1) };
		return { ...shot, camera: updateCameraBlock(shot.camera, { railFollow }) };
	});
	return fitted;
}

function drawRail(row, points, aim, focalMm) {
	const block = createCameraBlock(row.camera);
	const railFollow = railFollowForNewGeometry(block.railFollow, row.endFrame - row.startFrame + 1);
	const start = row.startFrame + (railFollow?.startFrame ?? 0);
	const end = row.startFrame + (railFollow?.endFrame ?? row.endFrame - row.startFrame);
	const camera = updateCameraBlock(block, { mode: "rail", railFollow, cameraRail: points, aim: block.aim ?? aim,
		// The keys on its way go, and their lens with them: the rail takes it over.
		...(block.keyedRail || block.focalMm ? {} : { focalMm }),
		dollyTiming: JSON.stringify(block.cameraRail) === JSON.stringify(points) ? block.dollyTiming : null });
	const cameraKeys = block.keyedRail ? row.cameraKeys : row.cameraKeys.filter(key => key.frame < start || key.frame > end);
	return { ...row, camera, cameraKeys };
}

function keyAt(row, key) {
	const old = row.cameraKeys.find(item => item.frame === key.frame);
	return { ...old, id: old?.id ?? createStableItemId("camera-key"), ...key };
}

/** Nobody to follow: the rail holds what the shot had in the middle of its picture. */
export function heldAim(row, { cameraSubjects, cameraReadoutAt, shotCamRef }) {
	if (cameraSubjects.at(row, row.startFrame).length) return null;
	const held = cameraReadoutAt(row.startFrame).camera;
	let camera = shotCamRef.current, scene = camera;
	while (scene.parent) scene = scene.parent;
	if (held) {
		camera = new PerspectiveCamera();
		camera.position.copy(held.pos);
		camera.rotation.set(held.pitch, held.yaw, 0, "YXZ");
		camera.updateMatrixWorld();
	}
	const [x, y, z] = surfacePointIn(scene, camera, { x: 0, y: 0 });
	return { point: { x, y, z } };
}

export function shotActions(editor, view) {
	/** Cut in two, each half with its own part of the camera's move. A view flown by hand opens the second one as it is. */
	const split = (rows, id) => {
		const source = rows.find(row => row.id === id), held = manualCameraOverrideRef?.current;
		const play = (cameraKeys, frame) => sampleAt(view.playbackScene, { ...source, cameraKeys }, frame).camera;
		return cutAtFrame(rows, id, playbackFrame(), captureCurrentFraming()).map(half => rows.includes(half) || held && half.id !== id
			? half : withOwnMove(half, source, { play, track: view.followTrack }));
	};
	const { captureCurrentFraming, filmback, setFovDeg, setTlFrame, manualCameraOverrideRef, source } = view;
	const read = () => timelineOf(editor.scene());
	const write = update => {
		editor.edit(scene => {
			const before = timelineOf(scene);
			const next = update(before);
			return before === next ? scene : { ...scene, shotDocument: next };
		});
	};
	const change = (update, fit = false) => write(doc => {
		const shots = update(doc.shots, doc.frameCount);
		if (shots === doc.shots) return doc;
		const next = { ...doc, shots };
		return fit ? refit(next) : next;
	});
	// A step that found no room says so to an agent. The user has it from the disabled button, and a drag passes over it in silence.
	const fitted = (refusedEn, update, fit) => {
		const before = read().shots;
		change(update, fit);
		return read().shots === before ? { refusedEn } : undefined;
	};
	const occupied = "The shot is there already, or another shot is in those frames";
	const failure = (code, message) => Object.assign(new Error(message), { code });
	const patch = (id, fn) => change(rows => {
		const next = rows.map(row => {
			if (row.id !== id) return row;
			const updated = fn(row);
			return updated === row || sameJson(updated, row) ? row : updated;
		});
		return next.some((row, index) => row !== rows[index]) ? next : rows;
	});
	return {
		// Without a range: a default shot at the playhead. Where the module's camera is on show, the shot keeps its move; a view
		// flown by hand, or another shot's, is held still.
		"shot.create"({ range } = {}) {
			const { shots, frameCount } = read(), framing = captureCurrentFraming(), start = range ? range.startFrame : playbackFrame();
			const length = range && range.endFrameExclusive - start;
			if (range && !(Number.isInteger(start) && Number.isInteger(length) && start >= 0 && length > 0 && start + length <= frameCount
				&& shots.every(shot => shot.endFrame < start || shot.startFrame >= start + length))) {
				throw failure("SHOT_RANGE_OCCUPIED", ko("A new shot needs free frames inside the timeline", "새 샷은 타임라인 안의 빈 구간에만 만들 수 있어요", "新镜头需要时间轴内的空闲帧"));
			}
			const next = addShotAtFrame(shots, start, frameCount, framing, length ?? undefined);
			const added = next !== shots ? { shots: next } : appendShotGrowingTake(shots, frameCount, framing, 28800);
			if (!added) throw failure("TIMELINE_FULL", ko("Timeline is full", "타임라인이 가득 찼어요", "时间轴已满"));
			let made = added.shots.find(shot => !shots.some(old => old.id === shot.id));
			if (source?.camera?.isPerspectiveCamera && !manualCameraOverrideRef.current && (range || !shotAtFrame(shots, start))) {
				const { cameraKeys, camera } = source.sampleShot(made.name, made.startFrame, made.endFrame);
				const still = cameraKeys.every(key => sameJson(key.framing, cameraKeys[0].framing));
				const own = { ...made, camera, cameraKeys: still ? cameraKeys.slice(0, 1) : cameraKeys };
				added.shots = added.shots.map(shot => shot === made ? own : shot);
				made = own;
			}
			write(doc => ({ ...doc, ...added }));
			if (added.frameCount) setTlFrame(made.startFrame);
			return { affectedIds: [made.id] };
		},
		"shot.split": ({ shotId }) => fitted("Move the playhead inside the shot, past its first frame", rows => {
			const { startFrame, endFrame } = rows.find(row => row.id === shotId) ?? {}, at = playbackFrame();
			return at > startFrame && at <= endFrame ? split(rows, shotId) : rows;
		}, true),
		"shot.duplicate": ({ shotId }) => fitted("No free interval fits this shot", (rows, count) => duplicateShot(rows, shotId, count)),
		"shot.remove": ({ shotId }) => change(rows => removeShot(rows, shotId)),
		// Dragged on the timeline a shot changes places with those it is taken past; an agent names free frames.
		"shot.reorder": ({ shotId, startFrame, passing }) => fitted(occupied, (rows, count) => reorderShot(rows, shotId, startFrame, count, passing)),
		"shot.rename": ({ shotId, name }) => change(rows => rows.find(row => row.id === shotId)?.name === name.trim() ? rows : renameShot(rows, shotId, name)),
		"shot.setRange": ({ shotId, range }) => fitted(occupied, (rows, count) => {
			const edges = [["start", range.startFrame], ["end", range.endFrameExclusive - 1]];
			if (range.startFrame > rows.find(row => row.id === shotId)?.endFrame) edges.reverse();
			return edges.reduce((list, [edge, frame]) => resizeShot(list, shotId, edge, frame, count), rows);
		}, true),
		"shot.set": ({ id, set }) => patch(id, row => ({ ...row, ...set })),
		"shot.setCamera": ({ shotId, patch: fields }) => patch(shotId, row => ({ ...row, camera: updateCameraBlock(row.camera, fields) })),
		"shot.setCameraRail": ({ shotId, points, aim = null }) => patch(shotId, row => drawRail(row, points, aim ?? heldAim(row, view),
			view.cameraReadoutAt(row.startFrame).camera?.focalMm ?? null)),
		"shot.clearCameraRail": ({ shotId }) => patch(shotId, row => {
			const camera = removeCameraRail(row.camera);
			if (camera.mode !== "follow" || view.cameraSubjects.at(row, row.startFrame).length) return { ...row, camera };
			// Nobody to follow: the camera stays where the rail had it.
			const at = Math.max(row.startFrame, Math.min(row.endFrame, playbackFrame())), { camera: shown } = view.cameraReadoutAt(at);
			const framing = shown ? captureFraming(shown) : captureCurrentFraming();
			return { ...row, camera: updateCameraBlock(camera, { mode: "keys" }), cameraKeys: row.cameraKeys.length ? row.cameraKeys : [keyAt(row, { frame: row.startFrame, framing })] };
		}),
		"shot.setOptics": ({ shotId, optics }) => patch(shotId, row => ({ ...row, optics: repairOptics(optics) })),
		"shot.setReview": ({ shotId, review }) => patch(shotId, row => ({ ...row, review: repairReview(review, row) })),
		"shot.recordKeys": ({ shotId, keys }) => patch(shotId, row => ({ ...row, camera: updateCameraBlock(row.camera, { mode: "keys" }),
			cameraKeys: keys.map(key => keyAt(row, key)) })),
		"shot.addKey": ({ shotId, frame }) => patch(shotId, row => {
			if (frame < row.startFrame || frame > row.endFrame) return row;
			const key = keyAt(row, { frame, framing: captureCurrentFraming() });
			return { ...row, cameraKeys: [...row.cameraKeys.filter(k => k.frame !== frame), key].sort((a, b) => a.frame - b.frame) };
		}),
		// A hand framing is every key of a shot that stands still, or the key under the playhead (keyTakesEdit). Between the keys of a move
		// it is held until the next scrub: the + in the key strip records it there.
		"shot.setFraming": ({ shotId }) => patch(shotId, row => {
			const keys = row.cameraKeys, frame = playbackFrame(), framing = captureCurrentFraming();
			if (keys.length > 1 && !keyTakesEdit(keys, frame, key => key.framing) && keys.every(key => sameJson(key.framing, keys[0].framing))) {
				return sameJson(keys[0].framing, framing) ? row : { ...row, cameraKeys: keys.map(key => ({ ...key, framing })) };
			}
			const at = keys.some(key => key.frame === frame) ? frame : keys.length > 1 ? null : keys[0]?.frame ?? row.startFrame;
			const old = keys.find(key => key.frame === at);
			if (at === null) editor.notify(ko("This frame is between two camera keys. Press + in the key strip to keep the view.", "카메라 키 사이의 프레임이에요. 이 구도를 남기려면 키 줄의 +를 누르세요.", "此帧位于两个摄影机关键帧之间。按关键帧行中的 + 保留此画面。"));
			if (at === null || old && sameJson(old.framing, framing)) return row;
			return { ...row, cameraKeys: [...keys.filter(key => key !== old), keyAt(row, { frame: at, framing })].sort((a, b) => a.frame - b.frame) };
		}),
		"shot.moveKey": ({ shotId, keyId, frame }) => patch(shotId, row => ({ ...row,
			cameraKeys: moveCameraKey(row.cameraKeys, keyId, Math.max(row.startFrame, Math.min(row.endFrame, frame))) })),
		"shot.removeKey": ({ shotId, keyId }) => patch(shotId, row => ({ ...row, cameraKeys: removeCameraKey(row.cameraKeys, keyId) })),
		"shot.setTimeline"({ frameCount }) {
			if (frameCount === read().frameCount) return { refusedEn: `Timeline is already ${frameCount} frames.` };
			const shots = read().shots, kept = shots.filter(shot => shot.startFrame < frameCount), lost = shots.length - kept.length;
			write(doc => refit({ ...doc, frameCount, shots: kept }));
			if (lost) editor.notify(ko(`${lost} shot(s) past the new end removed. Undo brings them back.`, `새 길이 밖의 샷 ${lost}개를 지웠어요. 실행 취소하면 돌아옵니다.`, `已移除超出新长度的 ${lost} 个镜头，撤销即可恢复。`));
			if (playbackFrame() >= frameCount) setTlFrame(frameCount - 1);
		},
		"shot.setLens"({ fovDeg }) {
			const frame = playbackFrame(), subject = shotAtFrame(read().shots, frame);
			const focal = fovToFocalMm(fovDeg * Math.PI / 180, filmback.sensorId, filmback.aspectRatio);
			if (subject) patch(subject.id, shot => shotWithLens(shot, frame, fovDeg, focal));
			setFovDeg(fovDeg);
			// no shot here: the lens is held like a flown framing, for the shot that is added from it
			if (!subject) manualCameraOverrideRef.current = true;
		},
	};
}
