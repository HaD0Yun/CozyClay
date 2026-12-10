// The panels' route, speed-curve, rail and pin math, answered by the kernel: the viewport module's `route.*`,
// `timing.*`, `rail.*` and `waypoint.*` methods (crate cc-viewport, page_math.rs, over cc-view's ports of
// object-path.js, speed-envelope.js, camera-follow.js and motion/waypoints.js), one synchronous JSON call each. Each
// export keeps the name, arguments and answer of the JS function it replaced. The module is loaded when this file is
// first imported (the same instance the viewport uses; Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";
import { ko } from "../locale.js";
import { WORLD } from "../world-scale.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's page math did not load: ${error?.message ?? error}`;
}

function math(method, params = {}) {
	if (!kernel) throw new Error(reason ?? "the kernel's page math did not load");
	return kernel.view(method, params);
}

const constants = kernel ? math("pageMath.constants") : {};
/** A route mark's largest lean (bank / pitch), degrees. */
export const MAX_PATH_LEAN = constants.MAX_PATH_LEAN;
/** A cut may not land nearer than this (normalized time) to another pin. */
export const CUT_MIN_GAP = constants.CUT_MIN_GAP;

// object-path.js: a route's points are clamped to the page's world scale, as the JS read it
const world = { position: WORLD.position, pathHeight: WORLD.pathHeight };
const route = (method, params) => math(method, { ...params, world });

/** A stored or drawn route, normalized; null for anything that cannot describe travel. */
export const createObjectPath = (value) => route("route.create", { path: value ?? null });
/** The same route moved bodily by `delta` ({ x, y, z }); null when it is not a route. */
export const translateObjectPath = (path, delta) => route("route.translate", { path: path ?? null, delta: delta ?? {} });
/** The interior marks, normalized: `{ t, bank, pitch }` ascending by `t`. */
export const pathMarks = (path) => route("route.marks", { path: path ?? null });
/** Every mark as an arc fraction, ends included. */
export const pathMarkFractions = (path) => route("route.markFractions", { path: path ?? null });
/** The marks with one more dot at arc fraction `t` and the editor index it takes, or null. */
export const insertPathMark = (path, t) => route("route.insertMark", { path: path ?? null, t });
/** Arc length along the travelled curve, plus the total: { cumulative, length }. */
export const pathMetrics = (path) => route("route.metrics", { path: path ?? null });
/** The point at arc fraction `t` of the travelled curve, or null. */
export const pathPointAtFraction = (path, t) => route("route.pointAt", { path: path ?? null, t });
/** The arc fraction 0..1 the route has the object at on `frame` of the take ({ frameCount, fps }), or null. */
export const pathProgressAt = (path, frame, take = {}) => route("route.progressAt", { path: path ?? null, frame, frameCount: take.frameCount, fps: take.fps });
/** Where an object stands at `frame` ({ x, y, z, rot, bank, pitch }), or null when it has no usable route. */
export const objectTransformAt = (object, frame, take = {}) => route("route.transformAt", { object: object ?? null, frame, frameCount: take.frameCount, fps: take.fps });

// speed-envelope.js

/** One segment, constant speed. */
export const flatTiming = () => math("timing.flat");
/** True when this timing changes nothing and may be stored as null. */
export const timingIsFlat = (timing) => math("timing.isFlat", { timing: timing ?? null });
/** Whatever arrives as a legal timing, or null. */
export const createTiming = (value) => math("timing.create", { value: value ?? null });
/** The envelope with a drag at `at` to `targetValue`, its area kept. */
export const envelopeDrag = (envelope, at, targetValue, radius) => math("timing.drag", { envelope, at, value: targetValue, radius });
/** A pin at time `u` where the motion already is; the timing it was given where none can go. */
export const insertCut = (timing, u) => math("timing.insertCut", { timing: timing ?? null, u }) ?? timing;
/** The two rooms around cut `index` merged; the timing it was given where there is no such cut. */
export const removeCut = (timing, index) => math("timing.removeCut", { timing: timing ?? null, index }) ?? timing;

// camera-follow.js

/** The dense rail through drawn control points ({ x, z }): { points, cumLen, length }, or null. */
export const buildRail = (controlPoints, { spacing } = {}) => math("rail.build", { points: controlPoints ?? [], spacing });
/** The point ({ x, z }) on the rail at arc position `s` (clamped). */
export const railPoint = (rail, s) => math("rail.point", { rail, s });
/** The crane profile's height at arc progress 0..1; NaN without a crane. */
export const craneHeightAt = (craneHeight, progress) => math("rail.craneHeight", { crane: craneHeight ?? null, progress }) ?? NaN;
/** The handful of stroke points that carry its shape (the very point objects given). */
export function simplifyStroke(points, epsilon = 0.12) {
	if (!points) return [];
	return math("rail.simplify", { points, epsilon }).map((index) => points[index]);
}
/** The follow settings a hand-placed camera shows: { distance, height, pitchOffsetDeg, orbitOffsetDeg }. */
export const followFramingFromCamera = (position, pitch, subject, aimHeight, travelDir = null) =>
	math("rail.followFraming", { position, pitch, subject, aimHeight, travelDir });

// motion/waypoints.js

/** The messages of a pin's verdict in the page's words; the kernel gives each one's kind and its numbers. */
const NOTE = {
	gap: (v) => ko(`Pins need at least ${v.minFrames} frames (${v.seconds} s) between them — scrub past frame ${v.frame}`, `핀 사이에는 최소 ${v.minFrames}프레임(${v.seconds}초)이 필요해요 — ${v.frame}프레임 뒤로 옮기세요`, `图钉之间至少需要 ${v.minFrames} 帧（${v.seconds} 秒）— 请拖到第 ${v.frame} 帧之后`),
	fast: (v) => ko(`${v.speed} m/s is faster than anyone moves (max ${v.max}) — pin at frame ${v.frame} or later, or click closer`, `${v.speed} m/s는 사람이 움직일 수 없는 속도예요 (최대 ${v.max}) — ${v.frame}프레임 이후에 핀을 두거나 더 가까이 클릭하세요`, `${v.speed} m/s 超出了人能移动的速度（最大 ${v.max}）— 请在第 ${v.frame} 帧或之后放置图钉，或点击更近的位置`),
	slow: (v) => ko(`${v.speed} m/s is below a sustainable walk (min ${v.min}) — pin at about frame ${v.frame} instead, or click at least ${v.distance} m away`, `${v.speed} m/s는 자연스럽게 걷기엔 너무 느려요 (최소 ${v.min}) — 대신 ${v.frame}프레임쯤에 핀을 두거나 ${v.distance} m 이상 떨어진 곳을 클릭하세요`, `${v.speed} m/s 低于可持续的步行速度（最小 ${v.min}）— 请改在约第 ${v.frame} 帧放置图钉，或点击至少 ${v.distance} 米外的位置`),
	ratio: (v) => ko(`${v.ratio}x speed change from the previous leg — expect a visible gait shift`, `이전 구간보다 속도가 ${v.ratio}배 달라요 — 걸음걸이가 눈에 띄게 바뀔 수 있어요`, `与上一段相比速度变化 ${v.ratio} 倍 — 步态会有明显变化`),
	turn: (v) => ko(`A ${v.degrees}° turn in ${v.seconds} s is sharper than a walking arc — give it more frames or distance`, `${v.seconds}초 안에 ${v.degrees}° 회전은 걸으며 돌기엔 너무 급해요 — 프레임이나 거리를 늘리세요`, `${v.seconds} 秒内转 ${v.degrees}° 比步行弧线更急 — 请增加帧数或距离`),
};

/**
 * Judge the segment a candidate pin ({ frame, x, z }) would create after `last`: { ok, error?, warnings: [] }.
 * `prev` is the pin before `last`; `slowLegs` makes a leg slower than a walk legal (a capsule figure).
 */
export function judgeNextWaypoint(last, candidate, fps, prev = null, { slowLegs = false } = {}) {
	const verdict = math("waypoint.judge", { last, candidate, fps, prev, slowLegs });
	return {
		ok: verdict.ok,
		...(verdict.error ? { error: NOTE[verdict.error.kind](verdict.error) } : {}),
		warnings: verdict.warnings.map((note) => NOTE[note.kind](note)),
	};
}

// route-sketch.js: Annotate's route sketch (the viewport module's `sketch.*` methods, cc-viewport shots.rs over
// route_sketch.rs)

/** What the agent context carries: a route's most points (route_sketch.rs ROUTE_MAX_POINTS). */
export const ROUTE_MAX_POINTS = 64;
/**
 * The chip's route: the stroke with its first point on the character's feet, consecutive duplicates dropped, at most
 * ROUTE_MAX_POINTS points rounded to a centimetre: { points, lengthM }. Null when the stroke is too short to be a route.
 */
export const routeFromStroke = (stroke, start) => math("sketch.route", { stroke, start });
/** "Apply as walk": the root waypoints ({ frame, x, z }) that walk `points` at a constant 1.4 m/s; empty when too short. */
export const walkWaypoints = (points, { fps, maxPins }) => math("sketch.walk", { points, fps, maxPins });
/** A drawn stroke cut to at most `max` points (Douglas-Peucker on the floor plane, starting at `epsilon` metres): the
 * very point objects given, so each kept point keeps its height. */
export function simplifySketchStroke(points, max = ROUTE_MAX_POINTS, epsilon = 0.05) {
	return math("sketch.simplify", { points, max, epsilon }).map((index) => points[index]);
}
