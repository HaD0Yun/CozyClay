import { snapshotPlaybackBones, restorePlaybackBones } from "../motion/rig-snapshot.js";

// PlaybackCharacter (stage-characters.jsx) stands a character on the floor with a group of its own, around the one that
// holds the rig. Moving the inner one as well would add the place twice.
export const placeOf = body => body?.parent ?? null;

export function snapshotExportRig(rig) {
	const place = placeOf(rig.parent);
	return { rig, bones: snapshotPlaybackBones(rig), scale: rig.scale.clone(),
		place: place && { node: place, position: place.position.clone(), quaternion: place.quaternion.clone() } };
}

export function restoreExportRig(snapshot) {
	snapshot.rig.scale.copy(snapshot.scale);
	if (snapshot.place) {
		snapshot.place.node.position.copy(snapshot.place.position);
		snapshot.place.node.quaternion.copy(snapshot.place.quaternion);
		snapshot.place.node.updateMatrixWorld(true);
	}
	restorePlaybackBones(snapshot.rig, snapshot.bones);
}
