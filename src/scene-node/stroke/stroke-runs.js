// A stroke read off the picture, one line of sight a point: where it lies over a thing (`on`) and where it passes beside one.

/** What one line of sight meets: `hits` in order, `end` at the wall or the ground, and beside a thing how close it comes. */
export function sight(field, ray, ignore = false) {
	const end = field.end(ray), hits = ignore ? [] : field.hits(ray).filter((hit) => hit.t < end);
	return { ray, hits, end, near: hits.length || ignore ? 0 : field.closest(ray, end) };
}

const SLOPE = 3; // this many times deeper than wide between two points: perhaps two things, one behind the other
const SAME = 0.4;

/** Two neighbours on one slope, or on two things of which one covers the other? A look between them tells. */
function breaks(a, b, between) {
	const da = a.hits[0].t, db = b.hits[0].t, jump = Math.abs(da - db);
	if (jump < SLOPE * a.ray.dir.distanceTo(b.ray.dir) * Math.min(da, db)) return false;
	const middle = between(a, b).hits[0]?.t;
	return middle === undefined || Math.abs(middle - (da + db) / 2) > SAME * jump;
}

/** The runs of a stroke: { on, start, end } with `end` included. `after` marks one that a jump in depth cut from the one before.
 * A thing that a single line of sight grazes is left out, or a twig would throw the line about. */
export function runsOf(sights, between) {
	const runs = [];
	sights.forEach((at, i) => {
		const on = at.hits.length > 0, last = runs.at(-1);
		if (last?.on === on && !(on && breaks(sights[i - 1], at, between))) last.end = i;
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

const TAIL = 12;

/** How far from the things the line stays, a number a point. Beside a thing it is how wide the hand went round it; over it,
 * from what it was before to what it is after. A stroke that starts or ends on a thing touches it there. */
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
	for (const run of runs) if (!run.on) heights.fill(run.height = wide(run), run.start, run.end + 1);
	for (let r = 0; r < runs.length; r++) {
		if (!runs[r].on) continue;
		let q = r;
		while (runs[q + 1]?.on) q++;
		const from = runs[r].start - 1, to = runs[q].end + 1, before = runs[r - 1]?.height ?? lift, behind = runs[q + 1]?.height ?? lift;
		for (let i = from + 1; i < to; i++) heights[i] = before + (behind - before) * (i - from) / (to - from);
		r = q;
	}
	return heights;
}
