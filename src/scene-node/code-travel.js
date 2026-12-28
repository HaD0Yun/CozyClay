import { useEffect, useState } from "react";

const SAMPLES = 160; // of a whole film: enough for a line on a map
const REACH = 0.3; // metres; what stays within this only sways

/**
 * Where the module's own code takes each object, from its record: { frame, x, y, z } over the whole film. Only running the
 * film tells, so `step(ms)` runs as much of it as fits in that time and puts the frame on screen back. It returns the ways
 * by the object's id, those that go anywhere, once it has seen all of it.
 */
export function createCodeTravel({ bindings, figures, seek, frameCount, shownFrame }) {
	const ways = new Map([...bindings.keys()].map(id => [id, []])), stride = Math.max(1, Math.ceil((frameCount - 1) / SAMPLES));
	let next = 0, found = null;
	function look(frame) {
		try { seek(frame); } catch { return; /* where it is drawn it says so */ }
		for (const [id, { content, rest }] of bindings) {
			const { x, y, z } = content.children[0].position;
			ways.get(id).push({ frame, x: x - rest.position.x, y: y - rest.position.y, z: z - rest.position.z });
		}
	}
	return ms => {
		if (found) return found;
		const until = performance.now() + ms, back = shownFrame(), restore = figures.hold();
		do {
			look(Math.min(next, frameCount - 1));
			next += stride;
		} while (next < frameCount - 1 + stride && performance.now() < until);
		try { seek(back); } catch { /* as above */ }
		restore();
		if (next >= frameCount - 1 + stride) found = new Map([...ways].filter(([, way]) => way.some(at => Math.hypot(at.x - way[0].x, at.z - way[0].z) > REACH)));
		return found;
	};
}

/** The ways of a scene, found bit by bit between frames while nothing plays and somebody looks at the map. */
export function useCodeTravel(source, wanted) {
	const [travel, setTravel] = useState(null); // { source, ways }
	const seen = travel?.source === source;
	useEffect(() => {
		if (!source || !wanted || seen) return undefined;
		let timer = 0;
		const run = () => {
			const ways = source.codeTravel(5);
			if (ways) setTravel({ source, ways });
			else timer = setTimeout(run, 16);
		};
		timer = setTimeout(run, 150);
		return () => clearTimeout(timer);
	}, [source, wanted, seen]);
	return seen ? travel.ways : null;
}
