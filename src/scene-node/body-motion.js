import { useEffect, useState } from "react";

const TURN = 1e-6, MOVE = 1e-4; // less than this from one frame to the next is standing still
const REST = 6; // a shorter rest than this does not end a movement

/** [false, true, true, …], one per frame, as the stretches { start, end } that move. */
export function movingStretches(moves) {
	const found = [];
	moves.forEach((moving, frame) => {
		if (!moving) return;
		const last = found.at(-1);
		if (last && frame - last.end <= REST) last.end = frame;
		else found.push({ start: frame - 1, end: frame });
	});
	// One jump to another place, as at a cut, is not a movement.
	return found.filter(({ start, end }) => end - start > 1);
}

// Being put on the stage between two looks gives a body more groups above it. That is not a movement.
const differs = (a, b) => a.length === b.length && a.some((node, index) => node.position.distanceToSquared(b[index].position) > MOVE * MOVE
	|| 1 - Math.abs(node.quaternion.dot(b[index].quaternion)) > TURN);

/** The stretches with one more among them; those that touch become one. */
export function withStretch(stretches, extra) {
	const joined = [];
	for (const { start, end } of [...stretches, ...extra ? [extra] : []].sort((a, b) => a.start - b.start)) {
		const before = joined.at(-1);
		if (before && start <= before.end + 1) before.end = Math.max(before.end, end);
		else joined.push({ start, end });
	}
	return joined;
}

/**
 * When the module's own code moves each body. Only running the film tells, so `step(ms)` runs as much of it as fits in
 * that time and puts the frame on screen back; it returns the stretches of every body by id once it has seen all of it.
 * `moves(id)` runs on until it has seen that body move, or everything.
 */
export function createBodyMotion({ figures, seek, frameCount, shownFrame }) {
	const moves = new Map(figures.list.map(({ id }) => [id, []]));
	let next = 0, before = null, found = figures.list.length ? null : new Map();
	function step(ms) {
		if (found) return found;
		const until = performance.now() + ms, back = shownFrame(), restore = figures.hold();
		do {
			try { seek(next); } catch { /* where it is drawn it says so */ }
			const now = figures.codePose();
			for (const [id, pose] of now) moves.get(id).push(before !== null && differs(pose, before.get(id)));
			before = now;
			next++;
		} while (next < frameCount && performance.now() < until);
		try { seek(back); } catch { /* as above */ }
		restore();
		if (next === frameCount) found = new Map([...moves].map(([id, own]) => [id, movingStretches(own)]));
		return found;
	}
	return { step, moves: id => { while (!movingStretches(moves.get(id)).length) if (step(20)) return found.get(id).length > 0; return true; } };
}

/** The stretches of the bodies in this scene, found bit by bit between frames while nothing plays. */
export function useBodyMotion(source, playing) {
	const [motion, setMotion] = useState(new Map());
	useEffect(() => {
		if (!source || playing) return undefined;
		let timer = 0;
		const run = () => {
			const found = source.bodyMotion.step(5);
			if (found) setMotion(found);
			else timer = setTimeout(run, 16);
		};
		timer = setTimeout(run, 100);
		return () => clearTimeout(timer);
	}, [source, playing]);
	return motion;
}
