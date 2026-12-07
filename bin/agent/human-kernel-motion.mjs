// The motion asks of a human project on the native scene kernel (CONTRACT-HUMAN.md 4): each ask an eval left waiting
// is made by the motion writer and the lowvis engine that exist today (motion-run.mjs runMotion, unchanged in what it
// does), with the page's describe answered from the kernel's document and the install's editor actions answered on a
// copy of it (human-kernel-install.mjs); the result goes back as the ask's answer (`fulfil`), whose ops and new state
// the kernel writes in one transaction and whose observation tells the installed bodies' facts. The writer's model,
// prompt, manual and told facts are the base's: only where the scene is read from and where the install lands differ.
import { kernelEditor } from "./human-kernel-install.mjs";
import { runMotion } from "./motion-run.mjs";

const FPS = 24;
/** The fixed sentence a motion's note carries when its ask names the clip's length (CONTRACT-HUMAN.md 4.3). */
export const framesSentence = frames => `The clip is ${frames} frames long (${Math.round((frames / FPS) * 10) / 10} s at ${FPS} fps).`;
/** The note the writer gets for an ask: its words, and the frames sentence when the ask names a length. */
export const noteOf = ask => (Number.isInteger(ask.frames) ? `${ask.words}\n${framesSentence(ask.frames)}` : ask.words);

/** What the kernel keeps of runMotion's answer (`fulfil` result, CONTRACT-HUMAN.md 4.5). */
function resultOf(done) {
	const keep = ["name", "report", "missing", "frames", "clipSeconds", "tookSeconds", "compiles", "characterIds", "objectIds", "used", "writer"];
	return Object.fromEntries(keep.filter(k => done[k] !== undefined).map(k => [k, done[k]]));
}

/**
 * fulfilAsks({ kernel, session, words, figure, env, writer?, memoryKey?, signal?, deps?, onRun?, onAnswer? })
 *   -> [{ ask, answer (the kernel's fulfil observation) | error }]
 * Runs every ask the session holds as "asked", oldest first, one after another (a later ask's writer reads the scene
 * the earlier install left). words: the user's message of the turn, as typed (the writer quotes it). figure: the look
 * name the Studio would answer in describe. writer: the motion writer's route (motion-writer.mjs writerRoute), or null
 * for the environment's (motion-engine.mjs motionWriter). deps: runMotion's (tests: a hand-written spec in place of the
 * writer). onRun({ ask, ms, installed, name }) after each run; onAnswer({ ask, answer }) after each fulfil.
 * An ask whose motion could not be made is answered not installed with the reason (the writer's notInstalled, or the
 * error it ended on); a stop on request (code "aborted") is thrown and leaves the ask waiting.
 */
export async function fulfilAsks({ kernel, session, words, figure, env = process.env, writer = null, memoryKey = null, signal = null, deps = null, onRun = () => {}, onAnswer = () => {} }) {
	const { asks } = await kernel.call("asks", session, { status: "asked" });
	const answered = [];
	for (const ask of asks) {
		const t0 = Date.now(), { document } = await kernel.call("doc", session, {});
		const editor = await kernelEditor({ document, ask, figure });
		const hub = { command: async (name, args) => { if (name !== "describe") throw Object.assign(new Error(`${name} is not answered from the kernel's document`), { code: "UNSUPPORTED" }); return editor.describe(args); } };
		let done = null, failed = null;
		try {
			done = await runMotion({ words, note: noteOf(ask), memoryKey: memoryKey ?? session, hub, workspaceHandle: null, invoke: editor.invoke, signal, env, writer, deps });
		} catch (error) {
			if (error?.code === "aborted") throw error;
			failed = error;
		}
		try { onRun({ ask, ms: Date.now() - t0, installed: Boolean(done?.installed), name: done?.name ?? null, error: failed ? String(failed.message ?? failed) : null }); } catch { /* a failing view never fails the run */ }
		const result = done?.installed
			? { ...resultOf(done), installed: true }
			: { ...(done ? resultOf(done) : {}), installed: false, notInstalled: done?.notInstalled ?? `${failed?.code ? `${failed.code}: ` : ""}${failed?.message ?? "the motion was not made"}` };
		let answer;
		try { answer = await kernel.call("fulfil", session, { ask: ask.id, ...(done?.installed ? { ops: editor.ops() } : {}), result }); }
		catch (error) {
			// the kernel refused the install's records: the ask stays waiting, so it is answered not installed with the kernel's reason
			if (!done?.installed) throw error;
			answer = await kernel.call("fulfil", session, { ask: ask.id, result: { ...resultOf(done), installed: false, notInstalled: `The motion was made (${done.name}) but the kernel refused its records: ${error.code ? `${error.code}: ` : ""}${error.message}` } });
		}
		try { onAnswer({ ask, answer }); } catch { /* advisory */ }
		answered.push({ ask, answer });
	}
	return answered;
}
