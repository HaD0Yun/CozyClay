// The one tool of the lowvis authoring harness. Every call compiles the scene and spec with engine-simple,
// validates and checks the clip, and renders contact sheets; the caller asks for none of that.
//   const motion = createCompileTool({ name });   const result = motion.call({ scene?, spec?, look? });
// result: { status: "ok" | "rejected", text, images: [{ data (base64 png), mimeType }], error?, buildMs, renderMs,
//           scene, spec, shown: [{ frames, view, focus }] (one per sheet but the spike rows), rows, files,
//           unchanged: { same, changed, by, against } | null (span.mjs: the frames byte-equal to the compile before),
//           sinceKept: { same, changed, by } | null (a run from a kept motion: against that motion compiled), unlisted,
//           parts (the manual's parts this answer told, manual-parts.mjs), and with ok: measureMs (past the build), drawMs,
//           tellMs (rows and text), encodeMs, hushed (hush.mjs: what it did not repeat), baseline? ({ ms, at } of the kept motion) }
// A call may send only what changed; the last scene and spec are kept. A thrown engine error comes back as text.
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { CLIP_FPS, serializeClip, validateClip } from "../clip.js";
import { JOINTS, TIPS } from "../rig17.js";
import { checkClip } from "../engine-simple/checks.js";
import { buildClip, expandRepeats, isLine, lineLines, splitLines } from "../engine-simple/engine.js"; import { legLines } from "../engine-simple/legs-told.js";
import { airLines, bodyText, checkValue, measure } from "./measure.mjs";
import { spikes, stateTable, travelLines } from "./answer-parts.mjs";
import { checkLines, streakOf, toldRows } from "./told.mjs";
import { features } from "./prompt.mjs";
import { problems } from "./scene-problems.mjs";
import { partLines, partsUsed } from "./manual-parts.mjs";
import { createHush } from "./hush.mjs";
import { BALANCE_TEXT, balanceRows } from "./balance.mjs";
import { besideRest } from "./low-rows.mjs";
import { insideText } from "./inside.mjs";
import { applyEdit } from "./edit.mjs";
import { shapeLines, toldOf, withShapes } from "./shapes.mjs";
import { resolveParts, withFigure } from "../engine-simple/parts.js";
import { figureOf, lookBody } from "../studio/figure.js";
import { VIEWS, drawSheet, encodePng, stackSheets } from "./render.mjs";
import { runFiles } from "../../../bin/agent/motion-files.mjs";
import { clipDiff, resentLines, spanText } from "./span.mjs";
import { resolveFloor } from "../engine-simple/floor-place.js";
import { placedText, reportTaken } from "./placed.mjs";

const MAX_LOOK = 12, SHEET = 8, SMALL_FIGURE = 105; // px: under this the default sheet gets a close row
const MOVERS = new Set(["carry", "hold", "release", "place"]);
const NO_ASSIST = "the body does not bend or lower itself toward a hand target: a target out of arm's reach stays out of reach until the spec lowers or leans the body";
const isObject = v => v !== null && typeof v === "object" && !Array.isArray(v);
const fromText = v => { if (typeof v !== "string") return v; try { return JSON.parse(v); } catch { return v; } };
const num = (v, d = 2) => (Math.abs(v) < 0.5 * 10 ** -d ? 0 : v).toFixed(d);

/** The scene with moves: true on every prop the spec moves (the engine stores one frame of a prop without it). */
function withMovers(scene, spec) {
	const moved = new Set();
	for (const [key, acts] of Object.entries(spec)) {
		if (!Array.isArray(acts)) continue;
		if (scene.props?.some(p => p.id === key) && acts.some(a => a?.[1] !== "hide" && a?.[1] !== "show")) moved.add(key); // hide / show move nothing
		for (const a of acts) if (MOVERS.has(a[1]) && typeof a[2]?.prop === "string") moved.add(a[2].prop);
	}
	const set = (scene.props ?? []).filter(p => moved.has(p.id) && !p.moves && !isLine(p)).map(p => p.id);
	return { def: { ...scene, props: (scene.props ?? []).map(p => set.includes(p.id) ? { ...p, moves: true } : p) }, set };
}

/** The scene as the engine builds its bodies. on (feature body): a scale or tint the scene leaves out is the one the
 *  character already has (known: { <id>: { scale?, tint? } }), else, for a new character, scale 1 and no tint. Off:
 *  neither is read. */
const withBodies = (scene, known, on) => ({ ...scene, characters: scene.characters.map(({ scale, tint, ...c }) => {
	const s = on ? scale ?? known[c.id]?.scale ?? 1 : 1, t = on ? tint ?? known[c.id]?.tint : null;
	return { ...c, ...(s === 1 ? {} : { scale: s }), ...(t ? { tint: t } : {}) };
}) });
/** The scene in the engine's own sizes: a character's scale times the body of the look (figure.js lookBody), a share of
 *  the rig's own body; the scene itself when that body is the rig's. */
const inWorld = (def, body) => (body === 1 ? def : { ...def, characters: def.characters.map(c => ({ ...c, scale: (c.scale ?? 1) * body })) });
/** The bodies line: every character that has a scale or a tint, as the engine built and drew it; "" when none has. */
const bodiesText = (def, body = 1) => { const list = def.characters.filter(c => c.scale || c.tint).map(c => `${c.id}: scale ${c.scale ?? 1} = ${num(TIPS.Head[1] * (c.scale ?? 1) * body)} m tall${c.tint ? `, tint ${c.tint}` : ""}`); return list.length ? `bodies (as built and drawn): ${list.join("; ")}` : ""; };

/** Builds and validates. Returns { clip, aux, parsed, valid, buildMs } or { error, where }. */
function compile(spec, def, name) {
	try {
		const t0 = performance.now(), { clip, aux } = buildClip(structuredClone({ ...spec, demo: name }), def), buildMs = Math.round((performance.now() - t0) * 10) / 10;
		const parsed = JSON.parse(serializeClip(clip)), valid = validateClip(parsed);
		return valid.ok ? { clip, aux, parsed, valid, buildMs } : { error: `the clip is not valid: ${valid.errors.join("; ")}` };
	} catch (error) {
		const at = /\(?([^()\s]*\/src\/lowvis\/[^()\s]+:\d+):\d+\)?/.exec(String(error?.stack ?? ""))?.[1]?.split("/src/lowvis/")[1];
		return { error: String(error?.message ?? error), where: at ? `src/lowvis/${at}` : undefined };
	}
}

/** The likely cause of an engine error: the action without which the spec compiles, or, when no single action is
 *  the cause, the first action in frame order whose arrival breaks the build. */
function offender(spec, def, name) {
	const all = Object.entries(spec).flatMap(([key, acts]) => Array.isArray(acts) ? acts.map((a, i) => ({ key, i, a })) : []);
	const show = e => `${e.key}[${e.i}] = ${JSON.stringify(e.a)}`, only = list => { const s = { ...spec }; for (const key of new Set(all.map(e => e.key))) s[key] = list.filter(e => e.key === key).map(e => e.a); return s; };
	const single = all.filter(e => !compile(only(all.filter(o => o !== e)), def, name).error).slice(0, 3);
	if (single.length) return `offending action (the spec compiles without it): ${single.map(show).join(" | ")}`;
	const order = all.slice().sort((x, y) => x.a[0] - y.a[0]);
	let lo = 0, hi = order.length; // the first lo actions compile, the first hi do not
	if (compile(only([]), def, name).error) return "offending action: none; the scene alone does not compile";
	while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (compile(only(order.slice(0, mid)), def, name).error) hi = mid; else lo = mid; }
	return `first offending action in frame order (the actions before it compile; later ones may fail the same way): ${show(order[hi - 1])}`;
}

/** Up to `max` frames at the action boundaries of the spec: first and last frame always, the closest pairs thinned, wide gaps filled.
 *  from, to: only the boundaries of those frames, those two always (the stretch a change altered, span.mjs). */
export function boundaryFrames(spec, F, max = SHEET, from = 0, to = F - 1) {
	const set = new Set([from, to]);
	for (const acts of Object.values(spec)) if (Array.isArray(acts)) for (const a of acts) if (Number.isInteger(a?.[0]) && a[0] >= from && a[0] <= to) set.add(a[0]);
	const frames = [...set].sort((a, b) => a - b);
	while (frames.length > max) { let k = 1; for (let i = 2; i < frames.length - 1; i++) if (frames[i + 1] - frames[i - 1] < frames[k + 1] - frames[k - 1]) k = i; frames.splice(k, 1); }
	while (frames.length < max && frames.length > 1) { // a stretch of one frame is that frame
		let k = 0;
		for (let i = 1; i < frames.length - 1; i++) if (frames[i + 1] - frames[i] > frames[k + 1] - frames[k]) k = i;
		if (frames[k + 1] - frames[k] < 12) break;
		frames.splice(k + 1, 0, Math.round((frames[k] + frames[k + 1]) / 2));
	}
	return frames;
}

/** A lean variant tells the model only the ASKED rows (every row is still measured and kept for the run record); a
 *  variant with edit takes motion({ edit }). off: the feature flags switched off (prompt.mjs features).
 *  bodies: { <character id>: { scale?, tint? } }: what a character has before this motion (withBodies). figure: the look the Studio
 *  draws characters in, given at launch (src/lowvis/studio/figure.js); the inside rows measure its solids (inside.mjs; else the block look's),
 *  and a character of scale 1 is its body (lookBody): the engine builds, measures and draws each body that large.
 *  kept: { scene?, spec } of an earlier motion the tool starts from, as if they had been sent (nothing is compiled until a call;
 *  without its scene the first call must send one); state.kept stays true while the spec descends from it by edits alone
 *  (no whole spec sent), and each result carries it.
 *  shapes: { <prop id>: { h, parts } | null } from a Studio (shapes.mjs; null: drawn as its box), set on those props at each compile and the only parts
 *  a prop then has (a scene's own are not read; with no shapes, null, they are); setShapes(shapes): those of the props the Studio lists now (an id it leaves
 *  out keeps its last). The writer is told a prop's parts where they differ from those the request told it (at the height h). */
export function createCompileTool({ name, outDir = runFiles(name, { prune: true }).outDir, clipFile = runFiles(name).clipFile, variant = "base", off = [], bodies = {}, figure = figureOf(), kept = null, shapes = null, partsSaid = [] }) {
	// about: what a kind of told line measures and leaves out, said once in a session, in the answer where such a line first appears (rowsSaid)
	// partsSaid: the manual's parts told already (with the request, harness.mjs); the others are told on use (manual-parts.mjs)
	const seed = isObject(kept?.spec) ? structuredClone({ scene: isObject(kept.scene) ? kept.scene : null, spec: kept.spec }) : null;
	const body = lookBody(figure), feature = features(variant, off), state = { scene: seed?.scene ?? null, spec: seed?.spec ?? null, kept: !!seed, shapes, said: toldOf(shapes), calls: 0, compiles: 0, prevRows: null, streak: null, notesSaid: false, moversSaid: "", bodiesSaid: "", rowsSaid: new Set(), settledSaid: new Map(), memo: { seen: new Set(), way: false }, last: null, partsSaid: new Set(partsSaid), parts: [], baseline: null }, about = { "inside:": insideText(figure, CLIP_FPS), "balance:": BALANCE_TEXT, "body:": bodyText(figure) };
	const hush = createHush(), ms = t => Math.round((performance.now() - t) * 10) / 10;
	mkdirSync(outDir, { recursive: true });

	/** The engine's clip of a scene and spec, measured: { set, def, world, built, rows?, asBuilt?, key } (built.error when it failed). */
	function measured(scene, spec) {
		const moved = withMovers(withFigure(withBodies(withShapes(scene, state.shapes), bodies, !!feature.body), spec, figure), spec), def = feature.assist === false ? { ...moved.def, assist: false } : moved.def, world = splitLines(inWorld(def, body)), built = compile(spec, world, name);
		const out = { set: moved.set, def, world, built, key: JSON.stringify([def, spec]) };
		if (built.error) return out;
		const { parsed, aux, valid } = built, F = parsed.frameCount, checks = checkClip(parsed, aux);
		const asBuilt = resolveFloor(resolveParts(expandRepeats(spec, F).spec, world), world), rows = besideRest([...measure(parsed, aux, { stretch: valid.stretch, inside: { def: world, spec: asBuilt, look: figure, bodies: !!feature.tops }, spec: asBuilt }), ...(feature.balance ? balanceRows(parsed, aux, asBuilt, world) : [])]); // balance: a body at rest whose centre of mass lies outside its supports (balance.mjs)
		for (const r of rows) { const v = checkValue(r.key, checks); if (v !== undefined && Math.abs(v - r.value) > 1e-6) { r.value = v; r.frame = undefined; } } // checks.js is the reference
		return { ...out, rows, asBuilt };
	}
	/** The motion the tool was seeded with (kept), compiled once before the first call that changes it, as the compile
	 *  the first compile is compared with (state.base; span.mjs, told.mjs marks): nothing of it is drawn, written or
	 *  counted, and it is no compile of the run (state.last stays the writer's own last compile). */
	// prepare() compiles it ahead, while the writer's first model call streams (harness.mjs); a call finds it ready unless
	// the drawn shapes it was measured with have changed since (then it is compiled again there, as before). It is the
	// first compile's comparison only once a call has sent a scene, a spec or an edit (state.touched), as before prepare.
	function baseline(at) {
		const shapesNow = JSON.stringify(state.shapes ?? null);
		if (!seed?.scene || state.last || (state.base !== undefined && state.baseShapes === shapesNow)) return;
		const t = performance.now(), m = measured(seed.scene, seed.spec);
		state.base = m.built.error ? null : { key: m.key, parsed: m.built.parsed, told: toldRows(m.rows, feature, new Map(), m.built.parsed.frameCount) };
		state.baseShapes = shapesNow;
		state.baseline = { ms: (state.baseline?.ms ?? 0) + ms(t), at: state.baseline ? `${state.baseline.at} and call ${at}` : at === 0 ? "ahead" : `call ${at}` };
	}
	/** The manual's parts this call's scene and spec have that were not told before: their lines, marked as told. */
	function partsNow() {
		const fresh = partsUsed({ scene: state.scene, spec: state.spec, bodies, feature }).filter(name => !state.partsSaid.has(name)), lines = partLines(fresh, variant, off);
		fresh.forEach(name => { state.partsSaid.add(name); state.parts.push({ name, at: state.calls }); });
		return { names: fresh, lines };
	}

	function call(args = {}) {
		const r = answer(args), parts = r.parts ?? partsNow(); // an ok compile tells them among its lines, any other answer at its end (a rejected one: of the scene and spec as the call would have left them)
		const loose = typeof args.report === "string" && args.report.trim() ? "" : ["missing", "install"].filter(k => args[k] !== undefined);
		return { ...r, text: [r.text, ...(r.status === "ok" ? [] : parts.lines), loose.length ? `${loose.join(" and ")}: read only with a report; this call has none, so ${loose.length > 1 ? "they were" : "it was"} not kept.` : ""].filter(Boolean).join("\n"), parts: parts.names };
	}

	function answer(args = {}) {
		const n = ++state.calls, t0 = performance.now(), sent = { scene: fromText(args.scene), spec: fromText(args.spec), look: fromText(args.look), edit: feature.edit ? fromText(args.edit) : undefined, report: args.report }, seen = state.last;
		if ([sent.scene, sent.spec, sent.edit].some(v => v !== undefined && v !== null)) { state.touched = true; baseline(n); }
		const held = { scene: state.scene, spec: state.spec }; // what the tool held before this call (span.mjs resentLines)
		if (sent.scene !== undefined && sent.scene !== null) state.scene = sent.scene;
		if (sent.spec !== undefined && sent.spec !== null) { state.spec = sent.spec; state.kept = false; }
		// an edit is applied to the kept spec and scene (edit.mjs); when the call is rejected both go back to what they were before the edit
		const before = { spec: state.spec, scene: state.scene }, edited = sent.edit !== undefined && sent.edit !== null ? applyEdit(state.spec, sent.edit, state.scene) : null;
		if (edited && !edited.error) Object.assign(state, { spec: edited.spec, scene: edited.scene });
		const keeps = ["scene", "spec"].filter(k => isObject(sent[k])), base = { n, scene: state.scene, spec: state.spec, shown: null, images: [], files: [], buildMs: 0, renderMs: 0, edit: edited?.did, kept: state.kept };
		const reject = (error, lines) => { const parts = partsNow(); if (edited) Object.assign(state, before); return { ...base, scene: state.scene, spec: state.spec, status: "rejected", error, parts, text: [`motion ${n}: rejected, nothing compiled`, ...lines, edited ? `The edit was not kept${keeps.includes("spec") ? "." : `: the spec${edited.did?.scene ? " and the scene are as they were" : " is as it was"} before this call.`}` : "", keeps.length ? `The tool keeps this call's ${keeps.join(" and ")} as sent, though nothing compiled.` : "", state.last ? "The last compiled clip is unchanged." : "", sent.report ? "The report was not taken: the run goes on." : ""].filter(Boolean).join("\n"), ms: performance.now() - t0 }; };
		if (edited?.error) return reject(edited.error, [edited.error]);
		// a scene and no spec sent yet: placed, no motion compiled (placed.mjs). A spec that was sent and does not read as
		// one is refused as before; so no call after a compile places, and the last compiled clip's file stays that clip's
		const placing = state.spec == null && isObject(state.scene);
		const bad = problems(state.scene, placing ? {} : state.spec, { turn: !!feature.turn, body: !!feature.body, hollow: !!feature.inside, parts: !state.shapes }); if (bad.length) return reject(bad[0], bad.slice(0, 8));
		if (placing) { const m = measured(state.scene, {}); if (m.built.error) return reject(m.built.error, [`engine error: ${m.built.error}`]); mkdirSync(resolve(clipFile, ".."), { recursive: true }); writeFileSync(clipFile, serializeClip(m.built.clip)); return { ...base, status: "placed", text: placedText(n, state.scene, sent.report, edited?.said), ms: performance.now() - t0 }; }
		const look = isObject(sent.look) ? sent.look : null;
		if (look?.view !== undefined && !VIEWS[look.view]) return reject(`look.view "${look.view}"`, [`look.view: want one of ${Object.keys(VIEWS).join(", ")}, got ${JSON.stringify(look.view)}`]);
		if (look?.frames !== undefined && (!Array.isArray(look.frames) || !look.frames.length || look.frames.length > MAX_LOOK || !look.frames.every(Number.isInteger))) return reject("look.frames", [`look.frames: want 1 to ${MAX_LOOK} whole frame numbers, got ${JSON.stringify(look.frames)}`]);
		const ids = [...state.scene.characters, ...(state.scene.props ?? [])].map(e => e.id), focus = look?.focus == null ? null : [].concat(look.focus);
		const joint = e => isObject(e) && state.scene.characters.some(c => c.id === e.of) && JOINTS.includes(e.joint);
		if (focus?.some(e => !ids.includes(e) && !joint(e))) return reject("look.focus", [`look.focus: want ids or { joint, of } of a character's joint, got ${JSON.stringify(look.focus)} (scene ids: ${ids.join(", ")}; joints: ${JOINTS.join(" ")})`]);
		if (look?.props !== undefined && !["solid", "outline"].includes(look.props)) return reject("look.props", [`look.props: want "solid" or "outline", got ${JSON.stringify(look.props)}`]);

		const tm = performance.now(), { set, def, world, built, rows, asBuilt, key } = measured(state.scene, state.spec), measuredMs = ms(tm);
		if (built.error) {
			return reject(built.error, [`engine error: ${built.error}${built.where ? ` (${built.where})` : ""}`, offender(state.spec, world, name)]);
		}
		const { clip, aux, parsed, valid, buildMs } = built, F = parsed.frameCount;
		Object.assign(clip.stats, { buildMs, stretch: valid.stretch, checks: Object.fromEntries(rows.map(r => [r.key, { value: r.value, unit: r.unit, frame: r.frame }])) });
		mkdirSync(resolve(clipFile, ".."), { recursive: true });
		writeFileSync(clipFile, serializeClip(clip));

		// what this compile changed against the one before it, from the two clips (span.mjs): the writer's last compile, or,
		// at its first compile from a kept motion that this compile changes, that motion compiled (based; one it does not
		// change is a first compile as any other: every row told, no marks)
		const kept0 = state.touched ? state.base : undefined, based = !state.last && kept0 && kept0.key !== key ? kept0 : null, changed = state.last?.key !== key, prevRows = based ? based.told : state.prevRows;
		const diff = changed && (state.last ?? based)?.parsed ? clipDiff((state.last ?? based).parsed, parsed) : null, part = diff && diff.same && diff.changed.length ? [diff.changed[0][0], diff.changed.at(-1)[1]] : null;
		// a run from a kept motion: what its compiles have changed of that motion in all (state.start: that motion compiled),
		// told at each compile after the first, whose own comparison it is
		const since = based ? diff : changed && state.last && state.start ? clipDiff(state.start, parsed) : null;
		// what that compile is called: the kept motion's in full where the answer first names it (the unchanged line, else the checks)
		const span = spanText(diff, based ? "the motion you started from (the kept scene and spec, compiled)" : "the previous compile"), from = !based ? "the previous compile" : span ? "the motion you started from" : "the motion you started from (the kept scene and spec, compiled)";
		// sheets: after a change always the overview (the action boundaries, a close row when the figure is small; after a change
		// that left frames byte-equal, the boundaries of the changed stretch) and the frames around each spike; the look that was asked on top, or alone when nothing changed
		// drawing, telling and encoding timed apart; renderMs keeps its span (the first sheet to the last file written)
		const t1 = performance.now(), sheets = [], shown = [], clock = { draw: 0 }, draw = options => { const t = performance.now(), sheet = drawSheet(parsed, options); clock.draw += performance.now() - t; return sheet; };
		const add = (file, options, says) => { const sheet = draw(options); sheets.push({ file, sheet, says }); shown.push({ frames: sheet.frames, view: sheet.view, focus: options.focus ?? [] }); return sheet; };
		if (changed || !look) {
			const frames = part ? boundaryFrames(state.spec, F, SHEET, ...part) : boundaryFrames(state.spec, F), main = add(`sheet-${n}.png`, { frames, view: "three" }, "overview");
			sheets[0].says = `overview${part ? ` of the changed stretch f${part[0]}-${part[1]}` : ""}, frames ${main.frames.join(" ")}, view three, the whole scene in frame`;
			if (main.figurePx < SMALL_FIGURE) add(`sheet-${n}-close.png`, { frames, view: "three", focus: parsed.characters.map(c => c.id) }, "the overview's frames framed on the characters (the figure is small in the overview)");
		}
		if (look) {
			const view = look.view ?? "three", asked = draw({ frames: look.frames ?? boundaryFrames(state.spec, F), view, focus: focus ?? undefined, props: look.props }), named = focus?.map(e => isObject(e) ? `${e.of}'s ${e.joint}` : e);
			sheets.push({ file: `sheet-${n}-look.png`, sheet: asked, says: `your look, frames ${asked.frames.join(" ")}, view ${view}, ${focus ? `framed on ${named.join(" and ")}` : "the whole scene in frame"}${look.props === "outline" ? ", props as outlines" : ""}` });
			shown.push({ frames: asked.frames, view, focus: named ?? [] });
		}
		// the told rows (told.mjs): measured for every variant (the run record keeps them), told where they are a difference;
		// a call that changed nothing (a look, the same scene and spec again) tells what the compile before it told
		const told = changed || !state.prevRows ? toldRows(rows, feature, state.settledSaid, F) : state.prevRows;
		// in a row: compiles of a changed scene or spec in a row with the same difference past its spike value (a look alone does not count)
		const looked = !changed && look?.frames ? [Math.min(...look.frames), Math.max(...look.frames)] : null;
		const streak = changed || !state.streak ? streakOf(told, state.streak) : state.streak, checks2 = checkLines(told, prevRows, streak.counts, { diff, frames: F, look: looked, against: from, unseen: !!based, hushed: changed ? null : state.hushed, memo: state.memo }), fresh = Object.keys(about).filter(k => !state.rowsSaid.has(k) && told.some(r => r.key.startsWith(k)));
		const worst = changed ? spikes(told.filter(t => !checks2.hushed.includes(t)), F) : []; // no strip of a row counted as unchanged
		if (worst.length) {
			const strips = worst.map(w => draw({ frames: w.frames, view: "three", focus: w.focus.length ? w.focus : undefined, cols: 3, label: w.label }));
			sheets.push({ file: `sheet-${n}-worst.png`, sheet: stackSheets(strips), says: `one row per spike, the frames around its worst frame: ${worst.map(w => `"${w.label}" f${w.frames[0]}-${w.frames.at(-1)}${w.who ? ` (${w.who})` : ""}`).join(", ")}` });
		}
		const table = sheets.findIndex(x => x.file.endsWith("-look.png")) + 1 || 1, tableFrames = sheets[table - 1].sheet.frames;
		const te = performance.now(), images = sheets.map(s => { const png = encodePng(s.sheet.rgba, s.sheet.width, s.sheet.height); writeFileSync(join(outDir, s.file), png); return { data: png.toString("base64"), mimeType: "image/png" }; });
		const encodeMs = ms(te), renderMs = ms(t1), tt = performance.now(), parts = partsNow();
		// the blocks recomputed on every call, each line said once and then only where it changed (hush.mjs)
		const block = (key, lines, head = 0, more = {}) => ({ key, lines: lines.filter(Boolean), head, ...more }), one = { label: () => "" }, row = { label: line => `f${line.split(/\s+/)[0]}` };
		const said = hush.tell(n, [
			block("repeat", [aux.repeat?.added || aux.repeat?.dropped ? `repeat: ${aux.repeat.added} actions added by the repeats${aux.repeat.dropped ? `, ${aux.repeat.dropped} left out because they fall after the last frame` : ""}` : ""], 0, one),
			block("carried", [aux.carried ? `carried: ${Object.entries(aux.carried).map(([id, d]) => `${id} ends up to ${Math.round(d * 1000)} mm from where the body on it followed it`).join("; ")} (that body moves it itself, by its hands or by what rides on it, so the two do not settle)` : ""], 0, one),
			...(feature.pace ? [block("travel", travelLines(parsed, aux, asBuilt), 1), block("air", airLines(parsed, aux), 1), block("legs", legLines(parsed, aux), 1)] : []), block("lines", lineLines(parsed, aux), 1), // air: engine-simple/air-told.js, legs: legs-told.js; lines: line-told.js (none without a line)
			block("state table", [`at the frames of image ${table} (world metres, yaw in degrees):`, ...stateTable(parsed, tableFrames).split("\n")], 2, row),
			block("images", sheets.map((s, k) => `image ${k + 1}: ${s.says}`), 0, { caption: true }),
		]), [repeatLine, carriedLine, ...after] = said.blocks;
		const taken = reportTaken(sent.report, seen, checks2.told, prevRows), text = [
			`motion ${n}: compiled, ${F} frames = ${num(F / CLIP_FPS, 1)} s at ${CLIP_FPS} fps, build ${buildMs} ms, clip valid`,
			edited?.said ?? "", ...resentLines(held, sent), span, based || !since || JSON.stringify(since.by) === JSON.stringify(diff?.by) ? "" : spanText(since, "the motion you started from"),
			...repeatLine, ...carriedLine,
			set.length && set.join() !== state.moversSaid ? `note: moves: true was set on ${set.join(", ")} because the spec moves ${set.length > 1 ? "them" : "it"}` : "",
			bodiesText(def, body) !== state.bodiesSaid ? bodiesText(def, body) || "bodies: every character at scale 1, none with a tint" : "",
			...shapeLines(def, state.shapes, state.said),
			...checks2.lines, ...fresh.map(k => about[k]), ...parts.lines,
			...after.flat(),
			state.notesSaid ? "" : `engine limits (said once): ${(feature.assist === false ? [...parsed.notes.filter(n => !n.startsWith("reach assist")), NO_ASSIST] : parsed.notes).join("; ")}`, // the clip's own: with a mass its weight note (engine-simple/load.js)
			taken.line,
		].filter(Boolean).join("\n");
		const timing = { measureMs: Math.round((measuredMs - buildMs) * 10) / 10, drawMs: Math.round(clock.draw * 10) / 10, tellMs: Math.round((renderMs - clock.draw - encodeMs + ms(tt)) * 10) / 10, encodeMs, ...(state.baseline && !seen ? { baseline: state.baseline } : {}) };
		state.notesSaid = true; fresh.forEach(k => state.rowsSaid.add(k)); state.moversSaid = set.join(); state.bodiesSaid = bodiesText(def, body); state.prevRows = told; state.streak = streak; state.hushed = checks2.hushed; state.compiles++;
		if (!state.last && seed?.scene) state.start = kept0 === undefined ? parsed : kept0?.parsed ?? null; // the kept motion compiled: this compile itself when no call has sent a scene, a spec or an edit
		state.base = null;
		state.last = { key, scene: def, spec: state.spec, rows, frames: F, buildMs, parsed };
		// told: the rows this call tells, each as its line, whether the previous compile told the same difference (was) and it got worse;
		// unchanged: the frames byte-equal to the compile before (span.mjs), when the two are of one scene
		const unchanged = diff ? { same: diff.same, changed: diff.changed, by: diff.by, against: based ? "kept" : "previous" } : null, sinceKept = since ? { same: since.same, changed: since.changed, by: since.by } : null;
		return { ...base, status: "ok", text, images, files: sheets.map(s => join(outDir, s.file)), buildMs, renderMs, rows, told: checks2.told, shown, unchanged, sinceKept, unlisted: told.filter(t => t.unlisted).length, ...(taken.report ? { report: taken.report } : {}), parts, ...timing, hushed: said.saved, ms: performance.now() - t0 };
	}
	// prepare(): the kept motion's baseline compiled ahead, before any call (harness.mjs: while the first model call streams)
	return { call, state, clipFile, outDir, prepare: () => { if (!state.calls) baseline(0); }, setShapes: next => { if (next && typeof next === "object") state.shapes = { ...state.shapes, ...next }; } };
}
