// The four tools of a human project's agent on the native scene kernel (CONTRACT-HUMAN.md): inspect, tx and render are
// the box project's (box-kernel-tools.mjs); eval adds what a human project's script needs of the host. Before the eval,
// the parts of shapes other than a plain box are made into the Studio's recipes by the Studio's own functions (`prepare`,
// CONTRACT-HUMAN.md 3.2); after it, each motion ask not made yet (the script's, and any an earlier step left waiting) is
// made by the motion writer and the lowvis engine and answered to the kernel (human-kernel-motion.mjs), so the eval's
// answer ends with each motion's answer: installed or not, the writer's report with its Missing line and the facts the
// kernel measured of the bodies. The eval waits for its motions (section 10.1 settled here): the scene the writer reads
// is the one the eval left, and nothing a model reads says a motion exists before the kernel's answer says it was
// installed (root rule 7).
import { createBoxKernelTools } from "./box-kernel-tools.mjs";
import { HUMAN_KERNEL_SHAPES_SPEC as HUMAN_KERNEL_SPEC } from "./box-script-spec.mjs";
import { fulfilAsks } from "./human-kernel-motion.mjs";
import { BUILD_GUIDE, isSculptNeed, prepareSculpt, sculptVocabulary } from "./human-kernel-shapes.mjs";

const activeScene = doc => { const all = doc?.scenes?.scenes ?? []; return all.find(s => s.id === doc?.scenes?.activeSceneId) ?? all[0] ?? null; };
// the record of a name a script bound to a whole recipe (sculpt / edits), or null
const SCULPT_MARK = "\u0001sculpt";
function sculptRecord(doc, name) {
	const scene = activeScene(doc), bound = (scene?.stage?.kernel?.names ?? []).find(n => n.name === name);
	if (!(bound?.value?.blocks?.length === 1 && bound.value.blocks[0].shape === SCULPT_MARK)) return null;
	return (scene?.objects ?? []).find(o => o.id === bound.id && o.recipe) ?? null;
}
const refusal = error => `${error.code && error.code !== "SCRIPT" ? `${error.code}: ` : ""}${error.message}`;

let recipeFunctions = null;
/** The JS shape switch (COZYCLAY_JS_SHAPES=1): the host makes every recipe with the Studio's JS functions, as before
 *  the kernel made them; off (the default), the kernel makes them with its own shape maker (crate cc-shape). */
export const jsShapesOn = env => env?.COZYCLAY_JS_SHAPES === "1";
/**
 * The answer for each recipe the kernel's `prepare` names. A need the kernel made itself (`made`, asked with
 * `prepare { make: true }`) is its answer as it is. Every other need is made here with the Studio's own functions:
 * normalizeSculptRecipeKeeping (src/sculpt-recipe-partial.js) and sculptStandingBox (src/sculpt-recipe.js), as
 * object.sculpt runs them (src/commands/object-sculpt.js): { recipe, footprint, height, skipped } or { error } with the
 * Studio's sentence. tally ({ kernel, js: { <kind>: n } }), when given, counts who made each need: a need the kernel
 * left to the host counts under the kernel's reason (`host`), one it was not asked to make under "switch".
 */
export async function prepareRecipes(needs, tally = null) {
	const out = {};
	for (const need of needs) {
		if (need.made) { out[need.name] = need.made; if (tally) tally.kernel++; continue; }
		if (tally) { const kind = need.host ?? "switch"; tally.js[kind] = (tally.js[kind] ?? 0) + 1; }
		recipeFunctions ??= Promise.all([import("../../src/sculpt-recipe-partial.js"), import("../../src/sculpt-recipe.js")]).then(([partial, whole]) => ({ keep: partial.normalizeSculptRecipeKeeping, stand: whole.sculptStandingBox }));
		const { keep, stand } = await recipeFunctions;
		// a whole recipe (sculpt / edits): the Studio's object tool's own steps (human-kernel-shapes.mjs)
		if (isSculptNeed(need)) { out[need.name] = await prepareSculpt(need); continue; }
		const r = keep(need.recipe);
		if (!r.ok) {
			const others = (r.skipped ?? []).filter(item => item.error !== r.error).slice(0, 6).map(item => item.error).join(" | ");
			out[need.name] = { error: `Recipe refused at ${r.error}${others ? `${r.allRefused ? " Every part was refused; the others: " : " Also refused: "}${others}` : ""}` };
			continue;
		}
		out[need.name] = { recipe: r.recipe, ...stand(r.recipe), ...(r.skipped?.length ? { skipped: r.skipped.map(item => ({ id: item.id ?? null, error: item.error })) } : {}) };
	}
	return out;
}

/**
 * createHumanKernelTools({ kernel, session, words, figure, env?, writer?, changed?, onEval?, onAnswer?, onRun?, deps? })
 *   -> [eval, inspect, tx, render]
 * words(): the user's message of the turn, as typed (the motion writer quotes it). figure: the look name (figure.js).
 * writer: the motion writer's route (motion-writer.mjs writerRoute), null for the environment's. onEval as in
 * box-kernel-tools.mjs; onAnswer({ method, answer, ms }): each JSON answer of the kernel's eval and fulfil calls (the
 * run's step log); onRun: each motion run (human-kernel-motion.mjs); onShapes({ kernel, js }): after each eval that
 * needed recipes, who made them (prepareRecipes' tally). env: COZYCLAY_JS_SHAPES (jsShapesOn). deps: runMotion's (tests).
 */
export function createHumanKernelTools({ kernel, session, words = () => null, figure, env = process.env, writer = null, changed = null, onEval = null, onAnswer = null, onRun = null, onShapes = null, deps = null }) {
	const jsShapes = jsShapesOn(env);
	const [box, kernelInspect, tx, render] = createBoxKernelTools({ kernel, session, changed, form: "human" });
	// inspect("sculpt"): the Studio's description of its sculpt tool and the build guide, as the Studio's agent reads
	// them with inspect_studio { scope: "actions", ids: ["object.sculpt"] } (human-kernel-shapes.mjs)
	const inspect = {
		...kernelInspect,
		description: `${kernelInspect.description} With name "sculpt": the shapes of sculpt() recipes, repeat, a worked example and the build guide.`,
		execute: async (id, args, ...rest) => {
			if (args?.name === "sculpt") { const text = await sculptVocabulary(); return { content: [{ type: "text", text }], details: { text } }; }
			const result = await kernelInspect.execute(id, args, ...rest);
			// a sculpt is one box in the script: its line names the parts the record holds, not "1 part"
			const record = args?.name ? sculptRecord(await call("doc", {}).then(r => r.document), args.name) : null;
			if (!record) return result;
			const fix = text => text.replace(new RegExp(`^(${args.name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}: x .*), 1 part$`, "m"), `$1, ${record.recipe.parts.length} recipe parts (the box the Studio stores: footprint ${record.footprint.width} × ${record.footprint.depth} m, ${record.height} m tall, times scale ${[record.scaleX, record.scaleY, record.scaleZ].join("×")})`);
			return { ...result, content: result.content.map(c => (c.type === "text" ? { ...c, text: fix(c.text) } : c)), details: { ...result.details, text: fix(result.details.text) } };
		},
	};
	// the build guide comes once, with the answer of the first eval that writes a whole recipe (studio-guides.mjs)
	let guideGiven = false;
	// a thing the kernel reads by its bounding box is said so at every eval while it stands; told once in a run, its
	// line comes again only when it changes (its size or id), so a set of many sculpts does not repeat it each eval
	const boundsTold = new Set();
	const BOUNDS_LINE = /^not measured: object \S+: the kernel measures and draws it as its bounding box /;
	const call = (method, params) => kernel.call(method, session, params);
	const answer = (text, png = null, details = {}) => ({ content: [{ type: "text", text }, ...(png ? [{ type: "image", mimeType: "image/png", data: png }] : [])], details: { text, ...details } });
	const told = (method, value, ms) => { try { onAnswer?.({ method, answer: value, ms }); } catch { /* advisory */ } };
	const tell = async () => { try { await changed?.(); } catch { /* advisory */ } };

	const evalTool = {
		...box,
		description: "Run a scene script (the language in your instructions) as one step, then make every motion ask not made yet. Answers what changed and the measured notes; a failed line undoes the whole step. A motion's answer comes when the writer has made it.",
		execute: async (_id, { code, look = "none" }, signal) => {
			const t0 = Date.now(), before = (await call("revision", {})).revision;
			const failed = error => {
				onEval?.({ ok: false, revision: before, ms: Date.now() - t0, code: error.code ?? null });
				if (error.line !== undefined) return answer(`error line ${error.line}: ${refusal(error)}. Nothing ran.`, null, { ok: false, rolledBack: false, stage: "script", kernel: { revision: before } });
				if (error.code === "KERNEL_GONE" || error.code === "CAPABILITY_MISSING") throw error;
				return answer(`error: ${refusal(error)}. Nothing ran.`, null, { ok: false, rolledBack: false, stage: "kernel", kernel: { revision: before } });
			};
			let observation, sculpted = false;
			try {
				const { recipes: needs } = await call("prepare", { script: code, ...(jsShapes ? {} : { make: true }) });
				sculpted = needs.some(isSculptNeed);
				const tally = { kernel: 0, js: {} };
				const recipes = needs.length ? await prepareRecipes(needs, tally) : null;
				if (needs.length) { try { onShapes?.(tally); } catch { /* advisory */ } }
				observation = await call("eval", { script: code, ...(recipes ? { recipes } : {}) });
			} catch (error) { return failed(error); }
			onEval?.({ ok: true, revision: observation.revision, ms: Date.now() - t0 });
			told("eval", observation, Date.now() - t0);
			await tell();
			// the motions this eval or an earlier one left waiting, made now; the answer of each is the kernel's
			// The script has run by now, so what stops the motions is told after the eval's own answer, never in its place:
			// the asks answered before it keep their answers and the others still wait (the kernel holds them as asked, and
			// the next eval makes them). A stop on request and a kernel that is gone end the call as they end a box eval.
			let motions = [], stopped = null;
			try { motions = await fulfilAsks({ kernel, session, words: words(), figure, env, writer, signal, deps, onRun: run => onRun?.(run), onAnswer: ({ answer: a }) => { told("fulfil", a, null); } }); }
			catch (error) {
				if (error?.code === "aborted" || signal?.aborted || error?.code === "KERNEL_GONE") throw error;
				motions = Array.isArray(error?.answered) ? error.answered : [];
				stopped = `not every motion ask was made: ${refusal(error)}. An ask not answered above still waits, and the next eval makes it.`;
			}
			if (motions.length) await tell();
			const pic = look === "plan" || look === "sheet" ? await render.execute(null, { view: look }).then(r => ({ text: r.details.text, png: r.content.find(c => c.type === "image")?.data ?? null })).catch(e => ({ text: `picture failed: ${refusal(e)}`, png: null })) : null;
			const last = motions.at(-1)?.answer ?? observation;
			// each of the kernel's answers lists what it does not measure; a line the answer of a later motion tells again is told once, there
			const said = [observation.text, ...motions.map(m => m.answer.text)].filter(Boolean).join("\n").split("\n");
			const guide = sculpted && !guideGiven ? `Guide (build): ${BUILD_GUIDE}` : null;
			if (guide) guideGiven = true;
			const kept = said.filter((line, i) => !(line.startsWith("not measured: ") && said.includes(line, i + 1))).filter(line => !(BOUNDS_LINE.test(line) && boundsTold.has(line)));
			for (const line of kept) if (BOUNDS_LINE.test(line)) boundsTold.add(line);
			const text = [...kept, stopped, pic?.text, guide].filter(Boolean).join("\n");
			return answer(text, pic?.png, { ok: true, kernel: { revision: last.revision, counts: last.counts ?? observation.counts }, motions: motions.map(m => ({ ask: m.ask.id, status: m.answer.ask?.status ?? null })), ...(stopped ? { motionsStopped: stopped } : {}) });
		},
	};
	return [evalTool, inspect, tx, render];
}

/** The context a human project's turn on the kernel reads: units, the clip, the scene as the kernel writes it as script. */
export async function humanKernelContext(kernel, session) {
	const [{ document }, { script }] = await Promise.all([kernel.call("doc", session, {}), kernel.call("inspect", session, {})]);
	const scene = activeScene(document);
	const empty = !(scene?.objects ?? []).length && !(scene?.stage?.characters ?? []).length && !(scene?.shotDocument?.shots ?? []).length;
	const body = { form: "human", frames: scene?.shotDocument?.frameCount ?? 360, fps: 24, aspect: scene?.stage?.shotAspect ?? "16:9", scene: empty ? "(empty)" : script.trim() };
	return `<studio-context>\n${JSON.stringify(body).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e")}\n</studio-context>`;
}

export { HUMAN_KERNEL_SPEC };
