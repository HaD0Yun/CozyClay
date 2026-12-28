import { snapshotPlaybackBones, restorePlaybackBones } from "../motion/rig-snapshot.js";

export function snapshotExportRig(rig) {
	return { rig, bones: snapshotPlaybackBones(rig), scale: rig.scale.clone(),
		parent: rig.parent ? { node: rig.parent, position: rig.parent.position.clone(), quaternion: rig.parent.quaternion.clone() } : null };
}

export function restoreExportRig(snapshot) {
	snapshot.rig.scale.copy(snapshot.scale);
	if (snapshot.parent) {
		snapshot.parent.node.position.copy(snapshot.parent.position);
		snapshot.parent.node.quaternion.copy(snapshot.parent.quaternion);
		snapshot.parent.node.updateMatrixWorld(true);
	}
	restorePlaybackBones(snapshot.rig, snapshot.bones);
}
