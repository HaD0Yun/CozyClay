// The playback scene: the base scene with the subject, follow and camera anchor tracks.
export function playbackSceneWithTrack(base, subjectTrack, followTrack, cameraAnchorTrack) {
	return { ...base, subjectTrack, cameraTrack: followTrack, ...(cameraAnchorTrack ? { cameraAnchorTrack } : {}) };
}
