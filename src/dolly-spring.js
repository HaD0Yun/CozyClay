/**
 * One authored frame of a critically damped spring toward `target`. A stiff
 * response at the frame rate (omega * dt past 0.5) is split into equal
 * substeps, because one semi-implicit step that large overshoots: it lurches
 * several times the asked speed in one frame and then stalls. With omega * dt
 * at or under 0.5 it is the single step it always was. The rail dolly
 * (camera-follow.js) eases its distance correction with it; the rail's own
 * schedule is not sprung, so nothing holds the dolly back from its marks.
 */
export function substeppedSpringStep(pos, vel, target, omega, dt) {
	const steps = Math.max(1, Math.ceil((omega * dt) / 0.5));
	const h = dt / steps;
	for (let i = 0; i < steps; i += 1) {
		vel += (omega * omega * (target - pos) - 2 * omega * vel) * h;
		pos += vel * h;
	}
	return [pos, vel];
}

/**
 * How far along the rail (metres, either way) the dolly's distance correction
 * may be sent while the rail's schedule runs at `scheduleSpeed`: the distance
 * the schedule covers in the time of the two rates that change the
 * correction, the spring's omega and its fade to the rail's two marks (a sine
 * squared over the shot's `seconds`, so PI / seconds). Within that reach the
 * spring's fastest answer (reach * 2 * omega / e) plus the fade's
 * (reach * PI / seconds) is under the schedule's own speed, and the hardest
 * the spring brakes or pushes the dolly (omega squared times twice the reach)
 * is under 2 * omega * scheduleSpeed. So while the schedule runs evenly or
 * eases, the pull slows or hurries the dolly by less than the schedule's own
 * speed: a slow rail past a near subject is not thrown along it, and the
 * faster the rail the further its pull may reach. Where a cut drops the
 * schedule's speed, the spring carries what it had for its response time.
 */
export function pullReach(scheduleSpeed, omega, seconds) {
	return Math.max(0, scheduleSpeed) / (omega + Math.PI / seconds);
}

/**
 * One authored frame of a rail dolly against where it is asked to be (its
 * schedule and its distance correction). A dolly that is there follows it
 * exactly and never goes back. One that stands past it (`ahead` metres a frame
 * ago: a rail that opens nearest its subject waits there for its schedule, or
 * what was asked fell back) does not stand until it is reached and then leave
 * at the asked speed in one frame: while what is asked comes on, the dolly
 * rolls at that speed times exp(-omega * the seconds until it arrives), so
 * its speed rises to the asked one as that closes in; it stands while what is
 * asked stands or falls back, and stops at the rail's `end`. Returns the
 * dolly's place and how far past what is asked it now is.
 */
export function joinedStep(s, ahead, asked, end, omega, dt) {
	const step = asked - (s - ahead);
	const next = !(ahead > 0) ? Math.max(s, asked) : step > 0 ? Math.min(end, Math.max(asked, s + step * Math.exp((-omega * dt * ahead) / step))) : s;
	return [next, next - asked];
}
