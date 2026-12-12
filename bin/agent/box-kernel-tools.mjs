// The four tools of a box project's agent (eval, inspect, tx, render) on the native scene kernel (kernel-process.mjs):
// the kernel holds the document, runs the scene script as one transaction, measures from the document and draws the
// pictures, so no browser page is needed. The words the model reads are the kernel's own (its observation `text`, its
// error message); this file only lays them out the way box-script-tools.mjs lays out the page's answers. A page that
// is open follows the kernel through `changed` (deltaFeed: the kernel's delta of each change). Root rules 4, 6, 7: the
// engine measures and reports, the script is the model's, and nothing is said that the kernel did not answer.
import { thingBounds } from "./box-script.mjs";
import { BOX_KERNEL_SPEC } from "./box-script-spec.mjs";
import { toTypeBox } from "./schema-to-typebox.mjs";

const round = v => Math.round(v * 100) / 100;
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
/** The scene's counts as the base's eval head line writes them; a human project's (its counts have takes) as the kernel's head line does. */
const countsText = c => (c.takes === undefined
	? `${plural(c.objects ?? c.things ?? 0, "thing", "things")} (${plural(c.boxes ?? 0, "box", "boxes")}), ${plural(c.people ?? 0, "person", "people")}, ${plural(c.shots ?? 0, "shot", "shots")}`
	: `${plural(c.objects ?? c.things ?? 0, "thing", "things")} (${plural(c.boxes ?? c.parts ?? 0, "part", "parts")}), ${plural(c.people ?? 0, "person", "people")}, ${plural(c.shots ?? 0, "shot", "shots")}, ${plural(c.takes, "take", "takes")}`);
/** One fact as a line: `<name or id> f<first>-<last> <text>`, a `parts` fact (it has no time) as `<name or id>: <text>` (CONTRACT.md 8). */
const factLine = f => {
	const who = f.name ?? f.subject ?? "";
	if (f.kind === "parts" || !Array.isArray(f.frames)) return `${who}: ${f.text}`;
	const [a, b] = f.frames;
	return `${who} ${a === b ? `f${a}` : `f${a}-${b}`} ${f.text}`;
};
/** Up to `count` frames spread evenly over [start, end] (inclusive), first and last included (src/studio-contact-sheet.js). */
export function spreadFrames(start, end, count = 6) {
	const length = end - start + 1;
	if (length <= 0) return [];
	if (length <= count) return Array.from({ length }, (_, i) => start + i);
	return Array.from({ length: count }, (_, i) => start + Math.round((i * (length - 1)) / (count - 1)));
}
/** The frames the shots of a document own, in order (each shot's startFrame..endFrame, both included). */
const shotFrames = shots => shots.flatMap(s => Array.from({ length: Math.max(0, s.endFrame - s.startFrame + 1) }, (_, i) => s.startFrame + i));
const activeScene = doc => { const all = doc?.scenes?.scenes ?? []; return all.find(s => s.id === doc?.scenes?.activeSceneId) ?? all[0] ?? null; };
/** The picture's aspect as width / height from the stage's shotAspect ("16:9" when it names none). */
const aspectOf = doc => { const m = /^(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)$/.exec(activeScene(doc)?.stage?.shotAspect ?? "16:9"); return m ? Number(m[1]) / Number(m[2]) : 16 / 9; };

/**
 * deltaFeed({ kernel, session, send, sendWhole?, from }) -> tell(): after a change, sends the kernel's delta since the
 * last revision sent (send(delta, revision); `from`: the revision the follower holds at the start). tell.whole() sends
 * the whole document instead (sendWhole(document, revision)), and the deltas go on from that revision. The sends run
 * one after another, so a follower gets every revision once and in order, whoever changed the document (a tool call
 * of the agent, a patch of the page). A delta that could not be read is asked again, from the same revision, at the
 * next change.
 */
export function deltaFeed({ kernel, session, send, sendWhole = null, from }) {
	let last = from, tail = Promise.resolve();
	const next = step => (tail = tail.then(step).catch(error => { console.warn(`[box-kernel] change not sent: ${error.message}`); }));
	const tell = () => next(async () => {
		const { revision } = await kernel.call("revision", session, {});
		if (revision === last) return;
		const delta = await kernel.call("delta", session, { since: last });
		last = Number.isInteger(delta.to) ? delta.to : revision; // a change that landed between the two calls is in this delta
		send(delta, last);
	});
	tell.whole = () => next(async () => {
		const { revision, document } = await kernel.call("doc", session, {});
		last = revision;
		sendWhole?.(document, revision);
	});
	return tell;
}

/**
 * createBoxKernelTools({ kernel, session, changed?, onEval?, form? }) -> [eval, inspect, tx, render] as pi AgentTools.
 * kernel: startKernel()'s handle; session: the kernel session that holds this project. changed(): called after every
 * tool call that may have changed the document (a deltaFeed's tell). onEval({ revision, ms, ok }): called after every
 * eval the kernel answered (the run's step log). form: "human" words a thing's parts as parts (human-kernel-tools.mjs).
 */
export function createBoxKernelTools({ kernel, session, changed: tell = null, onEval = null, form = "box" }) {
	const call = (method, params) => kernel.call(method, session, params);
	const changed = async () => { try { await tell?.(); } catch (error) { console.warn(`[box-kernel] change not told: ${error.message}`); } };
	const revisionNow = async () => (await call("revision", {})).revision;
	const answer = (text, png = null, details = {}) => ({ content: [{ type: "text", text }, ...(png ? [{ type: "image", mimeType: "image/png", data: png }] : [])], details: { text, ...details } });
	const refusal = error => `${error.code && error.code !== "SCRIPT" ? `${error.code}: ` : ""}${error.message}`;

	async function doc() { return (await call("doc", {})).document; }

	/** A picture: plan (top view), one frame through a shot, or a sheet of up to 8 frames through the shots. */
	async function picture({ view = "plan", shot, frame, frames } = {}) {
		const document = await doc(), scene = activeScene(document), aspect = aspectOf(document), shots = scene?.shotDocument?.shots ?? [];
		const tileW = 480, tileH = Math.round(tileW / aspect), lastFrame = (scene?.shotDocument?.frameCount ?? 360) - 1;
		let picks = view === "sheet" && Array.isArray(frames) && frames.length ? frames.slice(0, 8).map(Math.round) : null;
		// a frame the clip does not have is not drawn as if it had it
		const beyond = (view === "sheet" ? picks ?? [] : Number.isInteger(frame) ? [frame] : []).filter(f => f < 0 || f > lastFrame);
		if (beyond.length) return { text: `render: frame ${beyond.join(", ")} is outside the clip (frames 0-${lastFrame})`, png: null };
		if (view === "plan") {
			// the Studio's plan diagram at the size the Studio's capture_plan_png draws it (App.jsx capturePlanPng)
			const r = await call("render", { view: "plan", ...(Number.isInteger(frame) ? { frame } : {}), width: 1280, height: 720 });
			return { text: `plan (top view)${Number.isInteger(frame) ? ` at frame ${frame}` : ""}`, png: r.png };
		}
		const named = shot ? shots.find(s => s.id === shot || s.name === shot) : null;
		if (shot && !named) return { text: `render: ${shot} is no shot`, png: null };
		// a frame drawn through a named shot's camera outside that shot's own frames: the answer says which frames are the shot's
		const span = at => (named && at.some(f => f < named.startFrame || f > named.endFrame) ? ` (${shot} spans frames ${named.startFrame}-${named.endFrame})` : "");
		if (view === "shot") {
			const at = Number.isInteger(frame) ? frame : named ? named.startFrame : shots[0]?.startFrame;
			if (at === undefined) return { text: "no picture: the scene has no shot to look through (view=plan draws the top view)", png: null };
			const through = named ?? shots.find(s => at >= s.startFrame && at <= s.endFrame);
			if (!through) return { text: `render: no shot owns frame ${at}`, png: null };
			const r = await call("render", { shot: through.id, frame: at, width: 960, height: Math.round(960 / aspect) });
			return { text: `shot ${named ? shot : through.name || through.id} at frame ${at}${span([at])}`, png: r.png };
		}
		if (!picks) {
			const owned = named ? shotFrames([named]) : shotFrames(shots);
			if (!owned.length) return { text: "no picture: the scene has no shot to look through (view=plan draws the top view)", png: null };
			picks = spreadFrames(0, owned.length - 1).map(i => owned[i]);
		}
		const cols = Math.min(picks.length, 4), rows = Math.ceil(picks.length / cols);
		const r = await call("render", { view: "sheet", ...(named ? { shot: named.id } : {}), frames: picks, width: cols * tileW, height: rows * tileH });
		return { text: `contact sheet${named ? ` of ${shot}` : ""} frames ${picks.join(", ")}${span(picks)}`, png: r.png };
	}

	const evalTool = {
		name: "eval", label: "Run scene script",
		description: "Run a scene script (the language in your instructions) as one step. Answers what changed and the measured notes; a failed line undoes the whole step.",
		parameters: toTypeBox({ type: "object", properties: { code: { type: "string" }, look: { type: "string", enum: ["none", "plan", "sheet"], description: "add a picture: plan (top view) or sheet (frames through the scene's shots)" } }, required: ["code"], additionalProperties: false }),
		execute: async (_id, { code, look = "none" }) => {
			const t0 = Date.now(), before = await revisionNow();
			let observation;
			try { observation = await call("eval", { script: code }); }
			catch (error) {
				onEval?.({ ok: false, revision: before, ms: Date.now() - t0, code: error.code ?? null });
				if (error.line !== undefined) return answer(`error line ${error.line}: ${refusal(error)}. Nothing ran.`, null, { ok: false, rolledBack: false, stage: "script", kernel: { revision: before } });
				if (error.code === "KERNEL_GONE" || error.code === "CAPABILITY_MISSING") throw error;
				return answer(`error: ${refusal(error)}. Nothing ran.`, null, { ok: false, rolledBack: false, stage: "kernel", kernel: { revision: before } });
			}
			onEval?.({ ok: true, revision: observation.revision, ms: Date.now() - t0 });
			await changed();
			const pic = look === "plan" || look === "sheet" ? await picture({ view: look }).catch(e => ({ text: `picture failed: ${refusal(e)}`, png: null })) : null;
			const text = [observation.text, pic?.text].filter(Boolean).join("\n");
			return answer(text, pic?.png, { ok: true, kernel: { revision: observation.revision, counts: observation.counts } });
		},
	};

	const inspectTool = {
		name: "inspect", label: "Read the scene",
		description: "Without changing anything: the scene as script (every declared name as last written, with its id), or with name, that one's measured facts.",
		parameters: toTypeBox({ type: "object", properties: { name: { type: "string" } }, required: [], additionalProperties: false }),
		execute: async (_id, { name } = {}) => {
			if (!name) {
				const { script } = await call("inspect", {});
				return answer(script.trim() || "the scene is empty");
			}
			let one;
			try { one = await call("inspect", { name }); }
			catch (error) { if (error.code === "NOT_FOUND") return answer(`${name}: not in the scene`); throw error; }
			const lines = [`${one.source}  # ${one.id}${one.edited ? "  # edited outside the script" : ""}`];
			if (one.kind === "thing") {
				const bound = (activeScene(await doc())?.stage?.kernel?.names ?? []).find(n => n.name === name);
				// a human project's part turned about more than the vertical has three turns: no box bounds of it here (the facts say where it is)
				if (bound?.value?.kind === "thing" && bound.value.blocks.every(k => typeof k.turn === "number")) { const b = thingBounds(bound.value); lines.push(`${name}: x ${round(b.minx)}..${round(b.maxx)}, y ${round(b.miny)}..${round(b.maxy)}, z ${round(b.minz)}..${round(b.maxz)}, ${form === "human" ? plural(bound.value.blocks.length, "part", "parts") : `${bound.value.blocks.length} boxes`}`); }
			}
			// every fact the kernel measures for the name, a person's `clear` one too (as facts(name) in a script answers it)
			const facts = Array.isArray(one.facts) ? one.facts : [];
			if (!Array.isArray(one.facts)) lines.push(`${name}: facts not measured${one.facts?.notMeasured ? ` (${one.facts.notMeasured})` : ""}`);
			else if (!facts.length) lines.push(`${name}: no note measured`);
			for (const f of facts) lines.push(factLine({ ...f, name: f.name ?? name }));
			return answer(lines.join("\n"));
		},
	};

	const txTool = {
		name: "tx", label: "Checkpoint or undo",
		description: "checkpoint: name the scene as it is now; rollback: back to a checkpoint (the newest without name); undo / redo: step back or forward through the scene's changes; branch: start a named line from here; switch: move to another line; list: the lines, checkpoints and undo depth. All of it stays across turns.",
		parameters: toTypeBox({ type: "object", properties: { action: { type: "string", enum: ["checkpoint", "rollback", "undo", "redo", "branch", "switch", "list"] }, name: { type: "string" } }, required: ["action"], additionalProperties: false }),
		execute: async (_id, { action, name }) => {
			let r;
			try { r = await call("tx", { action, ...(name ? { name } : {}) }); }
			catch (error) { if (["NOT_FOUND", "INVALID_ARGUMENT"].includes(error.code)) return answer(`${action}: ${error.message}`, null, { ok: false }); throw error; }
			await changed();
			if (action === "checkpoint") return answer(`checkpoint ${r.name} set at revision ${r.revision} (branch ${r.branch})`, null, { ok: true });
			if (action === "list") return answer([`branch ${r.branch} (branches: ${r.branches.join(", ")})`, r.checkpoints.length ? `checkpoints: ${r.checkpoints.map(c => `${c.name} (revision ${c.revision}, ${c.branch})`).join(", ")}` : "no checkpoint", `undo ${r.undo}, redo ${r.redo}`].join("\n"), null, { ok: true });
			const head = action === "rollback" ? `back at checkpoint ${r.to}` : action === "undo" ? `undone: ${r.undone || "the last change"}` : action === "redo" ? `redone: ${r.redone || "the next change"}` : action === "branch" ? `on the new branch ${r.branch}` : `on branch ${r.branch}`;
			return answer(`${head} | ${countsText(r.counts ?? {})}`, null, { ok: true, kernel: { revision: r.revision, branch: r.branch } });
		},
	};

	const renderTool = {
		name: "render", label: "Draw the scene",
		description: "A picture of the scene: plan (top view), shot (one frame through a shot's camera) or sheet (up to 8 frames of your choice through the shots, or of one shot).",
		parameters: toTypeBox({ type: "object", properties: { view: { type: "string", enum: ["plan", "shot", "sheet"] }, shot: { type: "string" }, frame: { type: "integer" }, frames: { type: "array", items: { type: "integer" }, maxItems: 8 } }, required: [], additionalProperties: false }),
		execute: async (_id, args = {}) => {
			try { const p = await picture(args); return answer(p.text, p.png); }
			catch (error) { if (error.code === "KERNEL_GONE" || error.code === "CAPABILITY_MISSING") throw error; return answer(`render: ${refusal(error)}`); }
		},
	};

	return [evalTool, inspectTool, txTool, renderTool];
}

/** The context a box turn on the kernel reads: units, the clip, the scene as the kernel writes it as script. */
export async function boxKernelContext(kernel, session) {
	const [{ document }, { script }] = await Promise.all([kernel.call("doc", session, {}), kernel.call("inspect", session, {})]);
	const scene = activeScene(document);
	// a box person no script name binds: the first person() declared takes it (the kernel's eval, CONTRACT.md 18.4), as on the base
	const empty = !(scene?.objects ?? []).length && !(scene?.stage?.characters ?? []).length && !(scene?.shotDocument?.shots ?? []).length; // as the base writes an empty scene
	const bound = new Set((scene?.stage?.kernel?.names ?? []).map(n => n.id)), unnamed = (scene?.stage?.characters ?? []).filter(c => c?.model === "proxy-figure" && !bound.has(c.id));
	const body = { form: "box", frames: scene?.shotDocument?.frameCount ?? 360, fps: 24, aspect: scene?.stage?.shotAspect ?? "16:9", scene: empty ? "(empty)" : script.trim(), ...(unnamed.length ? { unnamedPeople: `${unnamed.length} person in the stage no script named yet: the first person() you declare takes it` } : {}) };
	return `<studio-context>\n${JSON.stringify(body).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e")}\n</studio-context>`;
}

export { BOX_KERNEL_SPEC };
