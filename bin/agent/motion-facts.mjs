// What the engine has computed of a motion's compile that the Studio agent needs for its own work, as numbers read from
// the clip and the spec (rule 6): when each id's actions run, where each body is at those frames, and the rows the
// writer's tool told for that compile. Only geometry, frames and the tool's own lines.
//   factsOf({ clip, spec, told, ids })   -> { frames, seconds, actions, bodies, rows? }
//   factsAnswer(job, done, first), stateOf(job)  what the Studio agent is told of them (motion-door.mjs)
// factsOf is the kernel's (cc-kernel told.rs told.factsOf over cc-told agent/motion_facts.rs), one synchronous call of the
// kernel module; what the door tells of the facts stays here.
import { kernelResult, loadKernelWasm } from "../../src/kernel/kernel-wasm.js";
import { fromKernel, toKernel } from "../../src/kernel/lowvis-studio.js";

// loaded with this file; where it does not load, every call throws that reason (no JS answer in its place)
let kernel = null, reason = null;
try { kernel = await loadKernelWasm(); } catch (error) { reason = `the kernel module did not load: ${error?.message ?? error}`; }
const call = request => { if (!kernel) throw new Error(reason); return kernel.call(request); };

/**
 * The facts of one compile: clip (lowvis.clip.v1), spec (the writer's), told (the tool's row lines of that compile), ids
 * ({ <writer id>: <Studio id> } of what the Studio has already). actions: { <id>: "<from>-<to> <verbs>; ..." }, each
 * stretch from an action's frame to the frame before the next one; bodies: { <id>: "f<frame> hips [x, y, z] facing <deg>; ..." }
 * at the frames its actions start and the last frame (at most 8 of them); rows: the told lines (the first 8, then how many more).
 */
export const factsOf = ({ clip, spec, told = [], ids = {} }) => fromKernel(kernelResult(call({ method: "told.factsOf", params: toKernel({ clip, spec, told, ids }) })));

/** Which of the facts `now` differ from the facts `was` told before: { frames?: "<was> to <now>", bodies?: [ids],
 *  actions?: [ids] } (an id either has and the other lacks differs), or { same: true }. */
function factsSince(was, now) {
	const differ = key => [...new Set([...Object.keys(was[key] ?? {}), ...Object.keys(now[key] ?? {})])].filter(id => was[key]?.[id] !== now[key]?.[id]);
	const bodies = differ("bodies"), actions = differ("actions"), frames = was.frames !== now.frames;
	return frames || bodies.length || actions.length ? { ...(frames ? { frames: `${was.frames} to ${now.frames}` } : {}), ...(bodies.length ? { bodies } : {}), ...(actions.length ? { actions } : {}) } : { same: true };
}

/**
 * The facts of a motion's compiles (job.facts: the latest { n, facts }) as the Studio agent is told them (motion-door.mjs).
 * first: while the motion is written, once, those of the latest compile then, without its rows (the writer still works
 * on them). Else, with the result `done` of a motion that compiled: those of its last compile with its rows, and
 * factsSince when facts were told before: the compile they were of and which differ; facts that are the same are not
 * told again (their compile and its rows are). -> the fields of the answer.
 */
export function factsAnswer(job, done = null, first = false) {
	const latest = job.facts, told = job.toldFacts;
	if (!latest || (first ? told : !done?.frames)) return {};
	job.toldFacts = latest;
	const { rows, ...facts } = latest.facts;
	if (first) return { facts: { compile: latest.n, ...facts } };
	if (!told) return { facts: { compile: latest.n, ...latest.facts } };
	const since = factsSince(told.facts, latest.facts);
	return { facts: { compile: latest.n, ...(since.same ? {} : facts), ...(rows ? { rows } : {}) }, factsSince: { compile: told.n, ...since } };
}

/** While a motion is written, its state as another tool's answer tells it when it changed since last told. */
export const stateOf = job => (job.ended ? "the writer has ended; the install waits for the scene, and motion_result answers it" : `being written, not installed: ${job.drafted && !job.told ? "draft made (motion_result answers it), " : ""}${job.facts ? `compile ${job.facts.n} went through` : "no compile yet"}`);
