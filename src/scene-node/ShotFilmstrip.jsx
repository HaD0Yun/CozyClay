import { memo, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createFilmstripQueue, stripFrames, thumbnailSize } from "./filmstrip.js";

export function useFilmstrip(source) {
	const enabled = Boolean(source);
	const queue = useMemo(() => enabled ? createFilmstripQueue() : null, [enabled]);
	useLayoutEffect(() => queue?.configure(source), [queue, source]);
	return queue;
}

function Tile({ frame, queue, camera, size }) {
	const ref = useRef(null);
	useLayoutEffect(() => queue.mount(ref.current, frame, size), [queue, frame, camera, size]);
	return <canvas ref={ref} />;
}

// Resizing or zooming changes the number of images, never the length of a cut.
export const ShotFilmstrip = memo(function ShotFilmstrip({ shot, aspect, queue }) {
	const ref = useRef(null);
	const [{ frames, size }, setLayout] = useState({ frames: [] });
	const { startFrame, endFrame } = shot;
	const camera = useMemo(() => JSON.stringify([shot.camera, shot.cameraKeys, shot.optics, shot.subjectIds, startFrame, endFrame]), [shot, startFrame, endFrame]);
	useLayoutEffect(() => {
		const observer = new ResizeObserver(([{ contentRect: { width, height } }]) => {
			const next = stripFrames({ startFrame, endFrame }, width, height, aspect);
			const target = thumbnailSize(aspect, height);
			// Opening camera controls can make the strip a few pixels shorter.
			// Keep the larger backing image if the sampled moments still match.
			setLayout(old => old.aspect === aspect && old.size.height >= target.height
				&& old.frames.length === next.length && old.frames.every((v, i) => v === next[i])
				? old : { frames: next, size: target, aspect });
		});
		observer.observe(ref.current);
		return () => observer.disconnect();
	}, [startFrame, endFrame, aspect]);
	return <span className="shot-filmstrip" aria-hidden="true" ref={ref}>
		{/* Keep each canvas painted while a resized strip is resampled. */}
		{frames.map((frame, slot) => <Tile key={slot} frame={frame} queue={queue} camera={camera} size={size} />)}
	</span>;
});
