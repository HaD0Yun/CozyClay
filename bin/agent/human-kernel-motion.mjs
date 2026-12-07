// The motion asks of a human project on the native scene kernel (CONTRACT-HUMAN.md 4): each ask an eval left waiting
// is made by the motion writer and the lowvis engine that exist today (motion-run.mjs runMotion, unchanged in what it
// does), with the page's describe answered from the kernel's document and the install's editor actions answered on a
// copy of it (human-kernel-install.mjs); the result goes back as the ask's answer (`fulfil`), whose ops and new state
// the kernel writes in one transaction and whose observation tells the installed bodies' facts. The writer's model,
// prompt, manual and told facts are the base's: only where the scene is read from and where the install lands differ.
// The note the writer gets is the ask's words and two sentences this file makes from the document, with no word of
// its own on any motion (root rules 1, 2): how long the clip is, and which id of the scene each person's script name is.
import { kernelEditor } from "./human-kernel-install.mjs";
import { motionOff } from "./motion-engine.mjs";
import { runMotion } from "./motion-run.mjs";
import { hasMissingLine } from "../../src/lowvis/pi/placed.mjs";

const FPS = 24;
const activeScene = doc => { const all = doc?.scenes?.scenes ?? []; return all.find(s => s.id === doc?.scenes?.activeSceneId) ?? all[0] ?? null; };
/** The fixed sentence a motion's note carries on the clip's length (CONTRACT-HUMAN.md 4.3). */
export const framesSentence = frames => `The clip is ${frames} frames long (${Math.round((frames / FPS) * 10) / 10} s at ${FPS} fps).`;
/** The fixed sentence that joins the script's names of people to the ids the writer's scene lists them under. */
export const namesSentence = pairs => (pairs.length ? `The people this note names, by their ids in the Studio scene below: ${pairs.map(([name, id]) => `${name} = ${id}`).join(", ")}.` : null);
/**
 * The note the writer gets for an ask: its words; the clip's length, the ask's own frames or, when it names none, the
 * timeline's (`timeline`: an ask without frames is for the whole clip, CONTRACT-HUMAN.md 3.4); and `names`
 * ([[script name, writer's id]]) when the script's names of the people are not the ids the writer is told.
 */
export const noteOf = (ask, { timeline = null, names = [] } = {}) => {
	const frames = Number.isInteger(ask.frames) ? ask.frames : Number.isInteger(timeline) ? timeline : null;
	return [ask.words, frames === null ? null : framesSentence(frames), namesSentence(names)].filter(Boolean).join("\n");
};

/**
 * [[script name, writer's id]] of the people the writer is told, where the two differ: the script binds a name to a
 * cast row (the kernel block's names), and the writer's scene lists that row under the id studioScene gives it
 * (src/lowvis/studio/scene.js: the row's id made a word, or the id an installed take's writer gave it).
 */
function peopleNames(document, read, studioScene, env) {
	const off = motionOff(env), bound = new Map((activeScene(document)?.stage?.kernel?.names ?? []).filter(n => n?.kind === "person" && typeof n.id === "string").map(n => [n.id, n.name]));
	if (!bound.size) return [];
	const told = studioScene(read, { turn: !off.includes("turn"), body: !off.includes("body"), kinds: !off.includes("kinds") }).ids.characters;
	return Object.entries(told).map(([writerId, rowId]) => [bound.get(rowId), writerId]).filter(([name, writerId]) => name && name !== writerId);
}

/** What the kernel keeps of runMotion's answer (`fulfil` result, CONTRACT-HUMAN.md 4.5). The report ends with its
 *  Missing line (motion-run.mjs reportOf writes it there; added here where a report has none), and `missing` is not
 *  given beside it: the kernel's answer tells the report and then `missing`, which told the same words twice. */
function resultOf(done) {
	const keep = ["name", "report", "frames", "clipSeconds", "tookSeconds", "compiles", "characterIds", "objectIds", "used", "writer"];
	const out = Object.fromEntries(keep.filter(k => done[k] !== undefined && done[k] !== null).map(k => [k, done[k]]));
	const missing = typeof done.missing === "string" && done.missing.trim() ? done.missing.trim() : null;
	if (missing && !hasMissingLine(out.report)) out.report = [typeof out.report === "string" && out.report.trim() ? out.report : null, `Missing: ${missing}`].filter(Boolean).join("\n");
	return out;
}

const reason = error => `${error?.code ? `${error.code}: ` : ""}${error?.message ?? "the motion was not made"}`;

/**
 * fulfilAsks({ kernel, session, words, figure, env, writer?, memoryKey?, signal?, deps?, onRun?, onAnswer? })
 *   -> [{ ask, answer (the kernel's fulfil observation) }]
 * Runs every ask the session holds as "asked", oldest first, one after another (a later ask's writer reads the scene
 * the earlier install left). words: the user's message of the turn, as typed (the writer quotes it). figure: the look
 * name the Studio would answer in describe. writer: the motion writer's route (motion-writer.mjs writerRoute), or null
 * for the environment's (motion-engine.mjs motionWriter). deps: runMotion's (tests: a hand-written spec in place of the
 * writer). onRun({ ask, ms, installed, name }) after each run; onAnswer({ ask, answer }) after each fulfil.
 * An ask whose motion could not be made is answered not installed with the reason (the writer's notInstalled, the
 * error it ended on, or the install action that was refused); a stop on request (code "aborted") is thrown and leaves
 * the ask waiting. Anything else that throws (the kernel, the Studio's record modules) is thrown with `answered`: the
 * asks answered before it; the others still wait.
 */
export async function fulfilAsks({ kernel, session, words, figure, env = process.env, writer = null, memoryKey = null, signal = null, deps = null, onRun = () => {}, onAnswer = () => {} }) {
	const { asks } = await kernel.call("asks", session, { status: "asked" });
	const answered = [];
	try {
		const studioScene = asks.length ? deps?.studioScene ?? (await import("../../src/lowvis/studio/scene.js")).studioScene : null;
		for (const ask of asks) {
			const t0 = Date.now(), { document } = await kernel.call("doc", session, {});
			const editor = await kernelEditor({ document, ask, figure });
			const hub = { command: async (name, args) => { if (name !== "describe") throw Object.assign(new Error(`${name} is not answered from the kernel's document`), { code: "UNSUPPORTED" }); return editor.describe(args); } };
			// the install action the editor refused, if any: the reason an install that stopped is answered with
			let refusal = null;
			const invoke = async (action, args) => { try { return await editor.invoke(action, args); } catch (error) { refusal = { action, error }; throw error; } };
			const note = noteOf(ask, { timeline: activeScene(document)?.shotDocument?.frameCount ?? 360, names: peopleNames(document, editor.describe({}), studioScene, env) });
			let done = null, failed = null;
			try {
				done = await runMotion({ words, note, memoryKey: memoryKey ?? session, hub, workspaceHandle: null, invoke, signal, env, writer, deps });
			} catch (error) {
				if (error?.code === "aborted") throw error;
				failed = error;
			}
			try { onRun({ ask, ms: Date.now() - t0, installed: Boolean(done?.installed), name: done?.name ?? null, error: failed ? String(failed.message ?? failed) : null }); } catch { /* a failing view never fails the run */ }
			// a motion made whose install an editor action refused: said with that action and its reason. runMotion's own
			// sentence for it names the Studio and a later call that installs the kept motion, neither of which this path has.
			const why = done?.notInstalled ?? (failed?.code === "studio" && refusal ? `the motion was made, but its install was refused at ${refusal.action}: ${reason(refusal.error)}` : reason(failed));
			const result = done?.installed
				? { ...resultOf(done), installed: true }
				: { ...(done ? resultOf(done) : {}), installed: false, notInstalled: why };
			let answer;
			try { answer = await kernel.call("fulfil", session, { ask: ask.id, ...(done?.installed ? { ops: editor.ops() } : {}), result }); }
			catch (error) {
				// the kernel refused the install's records: the ask stays waiting, so it is answered not installed with the kernel's reason
				if (!done?.installed) throw error;
				answer = await kernel.call("fulfil", session, { ask: ask.id, result: { ...resultOf(done), installed: false, notInstalled: `the motion was made (${done.name}), but the kernel refused its records: ${reason(error)}` } });
			}
			try { onAnswer({ ask, answer }); } catch { /* advisory */ }
			answered.push({ ask, answer });
		}
	} catch (error) {
		throw Object.assign(error instanceof Error ? error : new Error(String(error)), { answered });
	}
	return answered;
}
