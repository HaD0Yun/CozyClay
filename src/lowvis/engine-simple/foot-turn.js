// A planted foot while the body turns as it walks (gait.js travel, stepper `pivot`): the pelvis turns over a few frames
// along a path that does not turn with it, so a foot that stood still would point far from the way the pelvis faces. A
// planted foot points no further than `pivot` from it: past that the foot turns with the pelvis about its toe tip,
// which stays where it is (the ball it turns on; the foot-slide row measures the nearer of toe tip and sole).
import { clamp, smooth, wrap } from "./math.js";
import { TOE } from "./solve.js";

const dir2 = yaw => [Math.sin(yaw), Math.cos(yaw)];

/** For a move of T frames whose pelvis faces yawAt(t) (rad). A foot is { g: [x, z] under its ankle, yaw }. ->
 *  turned(at, t, most = pivot): the foot whose plant puts it at `at`, on frame t;
 *  stand(stood, last, t): a planted foot on frame t (last: the step that planted it, none for the feet it began on);
 *  step(from, to, t0, t1, closes, sf): a step from `from` (lifting at t0) onto `to` (landing at t1; closes: the move's
 *    last plant of that foot, which stands as the stop wants it): `to` lands no further than pivot from the pelvis (its
 *    yaw is set so; a closing plant lands turned that near and turns onto `to` by the last frame). -> { from: the foot
 *    as it lifts, land: { to: as it lands, sf: its heel-strike roll, closes }, sf: its heel-off roll: the forward
 *    step's (sf, as given), or by how far the step goes the way the foot points as it lifts, if that is more }. The
 *    strike roll is by how far the step goes the way the foot points as it lands; flat where the foot turns at once. */
export function footTurn(yawAt, T, pivot) {
	const turned = (at, t, most = pivot) => {
		const e = wrap(yawAt(t) - at.yaw), x = Math.abs(e) > most ? e - Math.sign(e) * most : 0, [s0, c0] = dir2(at.yaw), [s1, c1] = dir2(at.yaw + x);
		return x ? { g: [at.g[0] + (s0 - s1) * TOE[2], at.g[1] + (c0 - c1) * TOE[2]], yaw: at.yaw + x } : at;
	};
	const closing = (t1, t) => pivot * (1 - smooth((t - t1) / Math.max(1, T - 1 - t1)));
	const stand = (stood, last, t) => turned(stood, t, last?.land?.closes ? closing(last.t1, t) : pivot);
	function step(from, to, t0, t1, closes, sf) {
		const lift = turned(from, t0), e = wrap(yawAt(t1) - to.yaw);
		if (!closes && Math.abs(e) > pivot) to.yaw += e - Math.sign(e) * pivot;
		const land = { to: closes ? turned(to, t1) : to, sf: 0, closes };
		const along = y => { const [ys, yc] = dir2(y); return clamp(((to.g[0] - from.g[0]) * ys + (to.g[1] - from.g[1]) * yc) / 0.5); };
		if (![0, 1, 2].some(i => turned(to, t1 + i, closes ? closing(t1, t1 + i) : pivot) !== to)) land.sf = along(land.to.yaw);
		return { from: lift, land, sf: Math.max(sf, along(lift.yaw)) };
	}
	return { turned, stand, step };
}
