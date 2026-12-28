import { createShotSubjectSampler } from "../camera-direction.js";
import { followFramingFromCamera } from "../camera-follow.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { subjectsCenter } from "../shot-subjects.js";
import { withMiddles } from "./followed-objects.js";

/** What the camera of a shot goes along with, people and objects alike. */
export function createFollowTargets({ shots, sceneObjects, source, look, shotCamRef, cast, runStudioAction, holdPoint }) {
	const framingOf = (target, row) => followFramingFromCamera(shotCamRef.current.position, look.current.pitch, target,
		target.aimY ?? row.camera.followCam.aimHeight, { x: Math.sin(target.rot * Math.PI / 180), z: Math.cos(target.rot * Math.PI / 180) }, target.aimY === undefined ? undefined : 500);
	/** Who the shot's camera follows. A rail keeps its way and turns to them; any other camera goes along from where it is now. */
	function followTargets(shotId, ids) {
		const row = shots.find(item => item.id === shotId), rail = row.camera.mode === "rail";
		const at = Math.max(row.startFrame, Math.min(row.endFrame, playbackFrame()));
		const setCamera = patch => runStudioAction("shot.setCamera", { shotId, patch });
		const tx = runStudioAction("run.begin", { id: "shot.set" });
		try {
			if (rail && row.camera.aim && ids.length) setCamera({ aim: { ...(row.camera.aim.ids ? row.camera.aim : {}), ids: ids.slice(0, 4), picked: true } });
			else {
				// Nobody left: a rail turns to the spot it had in the middle of its picture, as a new one does.
				if (rail && !ids.length) setCamera({ aim: holdPoint({ ...row, subjectIds: [] }) });
				runStudioAction("shot.set", { id: shotId, set: { subjectIds: ids } });
			}
			if (rail) return;
			const subjects = { ...cast, objects: withMiddles(sceneObjects, new Set(ids), source) };
			const target = ids.length && shotCamRef.current && subjectsCenter(createShotSubjectSampler(subjects)({ ...row, subjectIds: ids }, at));
			setCamera(target ? { mode: "follow", followCam: { ...row.camera.followCam, ...framingOf(target, row) } } : { mode: "keys" });
		} finally { if (tx?.txId) runStudioAction("run.commit", { txId: tx.txId }); }
	}
	return { framingOf, followTargets };
}
