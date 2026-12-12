// The tools a box project's agent has (box-script.mjs is the language): eval runs a scene script as one step, translated
// into the Studio's own actions (object.sculpt, character.add / set / addWaypoint, shot.create / setRange, frame_shot), so
// the scene and its render are the ones the long tool list makes. Its answer comes in the same call and is delta-first:
// what changed, then only the measured notes (box persons' boxFacts, a sculpt's box check, each shot's framing check),
// nothing more when they are clean. inspect lists the scene as script, tx holds a checkpoint, render draws a picture.
// The engine measures and reports; the script is the model's (root rules 4, 6).
import { scriptActions, round, clone } from "./box-script-actions.mjs";
import { toTypeBox } from "./schema-to-typebox.mjs";
import { runScript, thingBounds, ScriptError } from "./box-script.mjs";
import { BOX_SCRIPT_SPEC } from "./box-script-spec.mjs";

const states = new Map(); // a conversation -> what its scripts declared (names -> scene ids), kept between turns
const emptyState = () => ({ vars: new Map(), macros: new Map(), decls: new Map(), ids: new Map(), notes: new Map(), lastEval: null });
const spans = frames => { const out = []; for (const f of [...frames].sort((a, b) => a - b)) { const run = out.at(-1); if (run && f - run[1] <= 12) run[1] = f; else out.push([f, f]); } return out.map(([a, b]) => (a === b ? `f${a}` : `f${a}-${b}`)).join(","); };

/**
 * createBoxScriptTools({ invoke, resolveImage, transaction, key, frameCount }) -> [eval, inspect, tx, render] as pi AgentTools.
 * invoke(name, args): the turn's Studio tools (studio-tools.mjs internal.invoke); transaction: the turn's mark/rollback
 * (studio-turn-transaction.mjs); key: the conversation, under which the names stay between turns.
 */
export function createBoxScriptTools({ invoke, resolveImage, transaction, key, frameCount = 360 }) {
	if (!states.has(key)) states.set(key, emptyState());
	const state = () => states.get(key);
	let checkpoint = null; // { state, held: true } while a tx checkpoint is open in this turn
	let lastEval = null; // { before (state), receipts, marked } of this turn's last applied eval

	const { apply, sceneRows } = scriptActions(invoke, frameCount);
	// ---------- the measured notes ----------
	async function personFacts(st, names) {
		const ids = names.map(n => st.ids.get(n)).filter(Boolean);
		if (!ids.length) return new Map();
		const r = await invoke("inspect_studio", { scope: "entities", ids, fields: ["id", "boxFacts"] });
		const byId = new Map((r?.entities ?? []).map(e => [e.id, e.boxFacts ?? []]));
		return new Map(names.filter(n => st.ids.get(n)).map(n => [n, byId.get(st.ids.get(n)) ?? []]));
	}
	const factLine = (name, f) => `${name} ${String(f.text ?? f.kind ?? "").replace(/^frames? /, "f")}`;
	async function shotFacts(st, name) {
		const d = st.decls.get(name), id = st.ids.get(name);
		if (!d || !id) return null;
		const subjectIds = (d.value.subjects ?? [...st.decls].filter(([, x]) => x.value.kind === "person").map(([n]) => n)).filter(n => st.decls.get(n)?.value.kind === "person").map(n => st.ids.get(n)).filter(Boolean);
		if (!subjectIds.length) return `${name}: no person to frame`;
		const r = await invoke("verify_result", { targets: subjectIds, checks: ["framing"], range: { startFrame: d.value.start, endFrameExclusive: Math.min(d.value.end, frameCount) } });
		const fr = r?.checks?.framing;
		if (!fr) return null;
		const nameOfId = new Map([...st.ids].map(([n, i]) => [i, n]));
		const bySubject = new Map();
		for (const issue of fr.issueFrames ?? []) for (const sub of issue.subjects?.length ? issue.subjects : [{ id: null, codes: issue.codes }]) for (const code of sub.codes ?? []) {
			const k = `${nameOfId.get(sub.id) ?? sub.id ?? "frame"} ${code.toLowerCase().replace(/_/g, " ")}`;
			if (!bySubject.has(k)) bySubject.set(k, []); bySubject.get(k).push(issue.frame);
		}
		const issues = [...bySubject].map(([k, frames]) => `${k} ${spans(frames)}`);
		return { size: fr.derivedSize ?? null, issues };
	}

	// notes now vs the notes the last answer gave: new or changed ones are shown, the ones that stand are counted
	async function observe(st, focus) {
		const out = [];
		const people = [...st.decls].filter(([, d]) => d.value.kind === "person").map(([n]) => n);
		const facts = await personFacts(st, people);
		const nowNotes = new Map();
		for (const [name, list] of facts) for (const f of list) if (f.kind !== "clear") nowNotes.set(`p:${name}:${f.text}`, factLine(name, f));
		for (const [name, d] of st.decls) if (d.value.kind === "shot" && (focus.shots.includes(name) || st.notes.has(`s:${name}`) || [...st.notes.keys()].some(k => k.startsWith(`s:${name}:`)) || focus.people)) {
			const f = await shotFacts(st, name).catch(e => `${name}: framing not measured (${e.code ?? e.message})`);
			if (typeof f === "string") nowNotes.set(`s:${name}`, f);
			else if (f) {
				for (const issue of f.issues) nowNotes.set(`s:${name}:${issue}`, `${name} [${d.value.start},${d.value.end}) ${issue}`);
				if (focus.shots.includes(name) && f.size) out.push(`${name} [${d.value.start},${d.value.end}) reads as ${f.size}`);
			}
		} else for (const [k, v] of st.notes) if (k.startsWith(`s:${name}:`)) nowNotes.set(k, v);
		const fresh = [...nowNotes].filter(([k]) => !st.notes.has(k)).map(([, v]) => v);
		const standing = [...nowNotes.keys()].filter(k => st.notes.has(k)).length;
		const gone = [...st.notes.keys()].filter(k => !nowNotes.has(k)).length;
		st.notes = nowNotes;
		return { lines: [...out, ...fresh], standing, gone };
	}

	const counts = st => {
		const things = [...st.decls.values()].filter(d => d.value.kind === "thing");
		return `${things.length} things (${things.reduce((n, d) => n + d.value.blocks.length, 0)} boxes), ${[...st.decls.values()].filter(d => d.value.kind === "person").length} people, ${[...st.decls.values()].filter(d => d.value.kind === "shot").length} shots`;
	};

	async function picture(st, { view = "plan", shot, frames } = {}) {
		const people = [...st.decls].filter(([, d]) => d.value.kind === "person").map(([n]) => st.ids.get(n)).filter(Boolean);
		const things = [...st.decls].filter(([, d]) => d.value.kind === "thing").map(([n]) => st.ids.get(n)).filter(Boolean);
		const targets = people.length ? people : things;
		if (!targets.length) return { text: "nothing to draw yet", image: null };
		let args;
		if (view === "plan") args = { targets, checks: ["placement"], visual: "plan" };
		else {
			const d = shot ? st.decls.get(shot) : null;
			if (shot && (!d || d.value.kind !== "shot")) return { text: `render: ${shot} is no shot`, image: null };
			args = { targets: people.length ? people : targets, checks: ["framing"], visual: "contact_sheet", range: d ? { startFrame: d.value.start, endFrameExclusive: Math.min(d.value.end, frameCount) } : "whole_clip", ...(Array.isArray(frames) && frames.length ? { frames: frames.slice(0, 8).map(Math.round) } : {}) };
		}
		const r = await invoke("verify_result", args);
		const ref = (r?.visualRefs ?? []).find(v => v?.imageId || v?.id);
		const image = ref ? await resolveImage(ref.imageId || ref.id, { receiptId: r.receiptId, revision: r.revision }) : null;
		const picks = ref?.picks ? ` frames ${ref.picks.join(", ")}` : Array.isArray(r?.checks?.framing?.sampledFrames) && view !== "plan" ? ` frames ${r.checks.framing.sampledFrames.join(", ")}` : "";
		return { text: `${view === "plan" ? "plan (top view)" : `contact sheet${shot ? ` of ${shot}` : ""}`}${picks}`, image: image?.dataUrl ?? null };
	}

	async function undoReceipts(receipts) {
		for (const r of [...receipts].reverse()) if (r?.receiptId) await invoke("undo_edit", { receiptId: r.receiptId });
	}

	const answer = (text, image, details = {}) => {
		const m = /^data:([^;,]+);base64,(.*)$/.exec(image ?? "");
		return { content: [{ type: "text", text }, ...(m ? [{ type: "image", mimeType: m[1], data: m[2] }] : [])], details: { text, ...details } };
	};

	const evalTool = {
		name: "eval", label: "Run scene script",
		description: "Run a scene script (the language in your instructions) as one step. Answers what changed and the measured notes; a failed line undoes the whole step.",
		parameters: toTypeBox({ type: "object", properties: { code: { type: "string" }, look: { type: "string", enum: ["none", "plan", "sheet"], description: "add a picture: plan (top view) or sheet (contact sheet of the whole clip)" } }, required: ["code"], additionalProperties: false }),
		execute: async (_id, { code, look = "none" }) => {
			const t0 = Date.now(), prev = state();
			let result;
			try { result = runScript(code, prev); }
			catch (error) {
				if (error instanceof ScriptError) return answer(`error line ${error.line}: ${error.message}. Nothing ran.`, null, { ok: false, rolledBack: false, stage: "script" });
				throw error;
			}
			const receipts = [], done = { added: [], changed: [], removed: [], same: [], reframed: [], notes: [] };
			const marked = !checkpoint && Boolean(await transaction?.mark?.().catch(() => null));
			let next;
			try {
				const rows = await sceneRows();
				next = await apply(result, prev, rows, receipts, done);
			} catch (error) {
				let back = "undone";
				try { if (marked) await transaction.rollback(); else await undoReceipts(receipts); } catch (undoError) { back = `NOT fully undone (${undoError.code ?? ""} ${undoError.message})`; }
				const where = error.at?.line ? `line ${error.at.line}${error.at.name ? ` (${error.at.name})` : ""}` : "eval";
				return answer(`error ${where}: ${error.code ? `${error.code}: ` : ""}${String(error.message ?? error).split("\n")[0]}. The whole step is ${back}; the scene is as before this eval.`, null, { ok: false, rolledBack: back === "undone", stage: "studio", calls: receipts.length });
			}
			states.set(key, next);
			lastEval = { before: prev, receipts, marked };
			const focus = { shots: [...done.added, ...done.changed, ...done.reframed].filter(n => next.decls.get(n)?.value.kind === "shot"), people: done.added.length + done.changed.length + done.removed.length > 0 };
			const obs = await observe(next, focus).catch(e => ({ lines: [`notes not measured: ${e.code ?? ""} ${e.message}`], standing: 0, gone: 0 }));
			const delta = [...done.added.map(n => `+${n}`), ...done.changed.map(n => `~${n}`), ...done.removed.map(n => `-${n}`), ...done.reframed.map(n => `reframed ${n}`)].join(" ");
			const queries = [];
			for (const q of result.queries) {
				if (q.kind === "gap") queries.push(q.text);
				else for (const name of q.names) queries.push(...await factsOf(next, name));
			}
			const head = `ok ${((Date.now() - t0) / 1000).toFixed(1)}s: ${delta || "no change"}${done.same.length ? ` (${done.same.length} unchanged)` : ""} | ${counts(next)}`;
			const tail = [obs.standing ? `${obs.standing} earlier note${obs.standing === 1 ? "" : "s"} still stand${obs.standing === 1 ? "s" : ""}` : "", obs.gone ? `${obs.gone} earlier note${obs.gone === 1 ? "" : "s"} gone` : ""].filter(Boolean).join("; ");
			const pic = look === "plan" || look === "sheet" ? await picture(next, { view: look === "plan" ? "plan" : "sheet" }).catch(e => ({ text: `picture failed: ${e.message}`, image: null })) : null;
			const text = [head, ...done.notes, ...obs.lines, ...queries, tail, pic?.text].filter(Boolean).join("\n");
			return answer(text, pic?.image, { ok: true, calls: receipts.length });
		},
	};

	async function factsOf(st, name) {
		const d = st.decls.get(name);
		if (!d) return [`${name}: not in the scene`];
		if (d.value.kind === "person") { const f = (await personFacts(st, [name])).get(name) ?? []; return f.length ? f.map(x => factLine(name, x)) : [`${name}: no facts measured`]; }
		if (d.value.kind === "thing") { const b = thingBounds(d.value.kind === "thing" ? d.value : null); return [`${name}: x ${round(b.minx)}..${round(b.maxx)}, y ${round(b.miny)}..${round(b.maxy)}, z ${round(b.minz)}..${round(b.maxz)}, ${d.value.blocks.length} boxes, id ${st.ids.get(name)}`]; }
		const f = await shotFacts(st, name);
		return typeof f === "string" ? [f] : [`${name} [${d.value.start},${d.value.end}) reads as ${f?.size ?? "?"}${f?.issues?.length ? `; ${f.issues.join("; ")}` : "; every subject in frame"}`];
	}

	const inspectTool = {
		name: "inspect", label: "Read the scene",
		description: "Without changing anything: the scene as script (every declared name as last written, with its Studio id), or with name, that one's measured facts.",
		parameters: toTypeBox({ type: "object", properties: { name: { type: "string" } }, required: [], additionalProperties: false }),
		execute: async (_id, { name } = {}) => {
			const st = state();
			if (name) return answer((await factsOf(st, name)).join("\n"));
			const rows = await sceneRows();
			const known = new Set(st.ids.values());
			const listing = [...st.decls].map(([n, d]) => `${d.source}  # ${st.ids.get(n) ?? "not in the Studio"}`);
			const vars = [...st.vars].map(([n, v]) => `${n} = ${JSON.stringify(v)}`);
			const other = rows.filter(r => (r.kind === "character" || r.kind === "object") && !known.has(r.id)).map(r => `# not from a script: ${r.kind} ${r.id}${r.name ? ` "${r.name}"` : ""}${r.position ? ` at (${round(r.position.x ?? 0)}, ${round(r.position.z ?? 0)})` : ""}`);
			return answer([...vars, ...listing, ...other].join("\n") || "the scene is empty");
		},
	};

	const txTool = {
		name: "tx", label: "Checkpoint or undo",
		description: "checkpoint: remember the scene now; rollback: back to the checkpoint; undo: undo the last eval of this turn.",
		parameters: toTypeBox({ type: "object", properties: { action: { type: "string", enum: ["checkpoint", "rollback", "undo"] } }, required: ["action"], additionalProperties: false }),
		execute: async (_id, { action }) => {
			if (action === "checkpoint") {
				if (!transaction?.mark) return answer("checkpoint is not available in this turn");
				await transaction.mark();
				checkpoint = { state: clone(state()) }; lastEval = null;
				return answer("checkpoint set");
			}
			if (action === "rollback") {
				if (!checkpoint) return answer("no checkpoint in this turn: tx checkpoint first");
				await transaction.rollback();
				states.set(key, checkpoint.state); checkpoint = null; lastEval = null;
				return answer(`back at the checkpoint | ${counts(state())}`);
			}
			if (!lastEval) return answer("no eval of this turn to undo (or it was undone already)");
			if (lastEval.marked) await transaction.rollback(); else await undoReceipts(lastEval.receipts);
			states.set(key, lastEval.before); lastEval = null;
			return answer(`last eval undone | ${counts(state())}`);
		},
	};

	const renderTool = {
		name: "render", label: "Draw the scene",
		description: "A picture of the scene: plan (top view) or sheet (contact sheet of the clip, or of one shot; up to 8 frames of your choice).",
		parameters: toTypeBox({ type: "object", properties: { view: { type: "string", enum: ["plan", "sheet"] }, shot: { type: "string" }, frames: { type: "array", items: { type: "integer" }, maxItems: 8 } }, required: [], additionalProperties: false }),
		execute: async (_id, args = {}) => { const p = await picture(state(), args); return answer(p.text, p.image); },
	};

	return [evalTool, inspectTool, txTool, renderTool];
}

/** The context a box turn reads in place of the Studio context: units, the clip, the scene as script. */
export function boxScriptContext(context, key) {
	const st = states.get(key);
	const scene = st ? [...st.decls].map(([, d]) => d.source).join("\n") : "";
	const unnamed = (context?.entities ?? []).filter(e => e?.kind === "character" && !(st && [...st.ids.values()].includes(e.id))).map(e => e.id);
	const body = { form: "box", frames: context?.scene?.frameCount ?? 360, fps: context?.units?.fps ?? 24, aspect: context?.scene?.aspect ?? "16:9", scene: scene || "(empty)", ...(unnamed.length ? { unnamedPeople: `${unnamed.length} person in the stage no script named yet: the first person() you declare takes it` } : {}) };
	return `<studio-context>\n${JSON.stringify(body).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e")}\n</studio-context>`;
}

export { BOX_SCRIPT_SPEC };
