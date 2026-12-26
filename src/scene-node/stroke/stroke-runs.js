// A stroke read off the picture, one line of sight a point: where it lies over a thing (`on`) and where it passes beside one.

/** What one line of sight meets: `hits` in order, `end` at the wall or the ground, and beside a thing how close it comes.
 * `sunk`: it reaches the ground inside a thing, so that nothing of it is behind. */
export function sight(field, ray, ignore = false) {
	const end = field.end(ray), all = ignore ? [] : field.hits(ray), hits = all.filter((hit) => hit.t < end);
	return { ray, hits, end, sunk: all.length > hits.length && !all[hits.length].enters, near: hits.length || ignore ? 0 : field.closest(ray, end) };
}

const SLOPE = 3; // this many times deeper than wide between two points: perhaps two things, one behind the other
const SAME = 0.4;

/** Two neighbours on one thing, or on two of which one covers the other? A look between them tells. From the roof of a car
 * to its bonnet is a leap too, but the hand has not left the car. */
function breaks(field, a, b, between) {
	if (field.thingAt(a.hits[0]) === field.thingAt(b.hits[0])) return false;
	const da = a.hits[0].t, db = b.hits[0].t, jump = Math.abs(da - db);
	if (jump < SLOPE * a.ray.dir.distanceTo(b.ray.dir) * Math.min(da, db)) return false;
	const middle = between(a, b).hits[0]?.t;
	return middle === undefined || Math.abs(middle - (da + db) / 2) > SAME * jump;
}

/** The runs of a stroke: { on, start, end } with `end` included. `after` marks one that a jump in depth cut from the one before.
 * A thing that a single line of sight grazes is left out, or a twig would throw the line about. */
export function runsOf(field, sights, between) {
	const runs = [];
	sights.forEach((at, i) => {
		const on = at.hits.length > 0, last = runs.at(-1);
		if (last?.on === on && !(on && breaks(field, sights[i - 1], at, between))) last.end = i;
		else runs.push({ on, start: i, end: i, after: !!last?.on && on });
	});
	const kept = [];
	for (const run of runs) {
		const last = kept.at(-1);
		if (run.on && run.end === run.start && sights.length > 2) run.on = false;
		if (last && !last.on && !run.on) last.end = run.end;
		else kept.push(run);
	}
	return kept;
}

const AHEAD = Math.PI / 3;
const SLIP = 3; // points: only so far over the edge of a thing the hand did not go round it

/** Tells each run that is `on` a thing which `thing` it is, and whether the hand `winds` round it: it left the thing, turned and
 * came back, or it closed a ring. One that left through a gap and went straight on `goesOn` on the side it was. */
export function wound(field, sights, runs, closed) {
	const heading = (i, k) => sights[i].ray.dir.clone().sub(sights[k].ray.dir), winding = new Set();
	let last = null;
	for (const run of runs) {
		if (!run.on) continue;
		run.thing = field.thingAt(sights[run.start].hits[0]);
		if (closed) winding.add(run.thing);
		if (last?.thing === run.thing && last.end + 1 < run.start) {
			const into = heading(last.end + 1, Math.max(last.start, last.end - 2)), out = heading(Math.min(run.end, run.start + 2), run.start - 1);
			run.goesOn = run.start - last.end < SLIP || into.angleTo(out) < AHEAD;
			if (!run.goesOn) winding.add(run.thing);
		}
		last = run;
	}
	for (const run of runs) run.winds = winding.has(run.thing);
	return runs;
}

const TAIL = 12;

/** How far from the things the line stays, a number a point. What is only drawn over touches. A line that winds round a thing
 * keeps the distance the hand had: beside it how wide the hand went, over it from what it was before to what it is after. */
export function heightsOf(sights, runs, lift) {
	const heights = new Array(sights.length).fill(lift);
	const wide = (run) => {
		// Only what the hand did next to the thing counts for a stroke that comes from afar.
		const from = run.start === 0 ? Math.max(0, run.end - TAIL) : run.start;
		const to = run.end === sights.length - 1 ? Math.min(run.end, from + TAIL) : run.end;
		let most = lift;
		for (let i = from; i <= to; i++) if (Number.isFinite(sights[i].near)) most = Math.max(most, sights[i].near);
		return most;
	};
	runs.forEach((run, r) => {
		if (!run.on) heights.fill(run.height = runs[r - 1]?.winds || runs[r + 1]?.winds ? wide(run) : lift, run.start, run.end + 1);
	});
	for (let r = 0; r < runs.length; r++) {
		if (!runs[r].winds) continue;
		let q = r;
		while (runs[q + 1]?.on) q++;
		const from = runs[r].start - 1, to = runs[q].end + 1, before = runs[r - 1]?.height ?? lift, behind = runs[q + 1]?.height ?? lift;
		for (let i = from + 1; i < to; i++) heights[i] = before + (behind - before) * (i - from) / (to - from);
		r = q;
	}
	return heights;
}
