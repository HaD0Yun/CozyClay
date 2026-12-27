// Whether a cut's shot() reads what frame() moves, such as a car the camera follows. Such a cut needs every frame
// posed before its camera is sampled. Any other keeps the camera-only sampling that never animates the scene.
export function shotReadsPose({ camera, cuts, sample }, count, seek, time) {
	const known = [];
	function probe(i) {
		if (!cuts[i]) return false; // cuts: [] has no camera of its own yet
		const start = cuts[i].from, end = (cuts[i + 1]?.from ?? count) - 1;
		if (start === end) return true;
		// Uneven steps, so a move that repeats itself does not look still.
		const frames = [...new Set([start, start + Math.round((end - start) * 0.6), end])];
		const seen = frames.map(pose => {
			seek(pose);
			return frames.map(frame => {
				sample(frame, time(frame), i);
				return [...camera.position, ...camera.quaternion, camera.fov].join();
			}).join();
		});
		return new Set(seen).size > 1;
	}
	return i => known[i] ??= probe(i);
}
