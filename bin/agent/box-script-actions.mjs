import { thingRecipe } from "./box-script.mjs";

export const round = v => Math.round(v * 100) / 100;
export const clone = s => ({ vars: new Map(s.vars), macros: new Map(s.macros), decls: new Map(s.decls), ids: new Map(s.ids), notes: new Map(s.notes), lastEval: s.lastEval });
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const idsIn = r => [...(Array.isArray(r?.affectedIds) ? r.affectedIds : []), ...(Array.isArray(r?.delta) ? r.delta.map(d => d?.id) : [])].filter(id => typeof id === "string");
const coded = (code, message) => Object.assign(new Error(message), { code });

// Translate a compiled scene into the editor actions for one undoable step.
export function scriptActions(invoke, frameCount) {
	const act = async (action, args, receipts) => {
		const r = await invoke("run_action", { action, args });
		strict(r, action);
		if (r?.revision && r.revision.after !== r.revision.before) receipts.push(r);
		return r;
	};
	const tool = async (name, args, receipts) => {
		const r = await invoke(name, args);
		strict(r, name);
		if (r?.revision && r.revision.after !== r.revision.before) receipts.push(r);
		return r;
	};
	// a step that landed only in part is a failed step: the whole eval goes back (strict)
	function strict(r, what) {
		const dropped = (r?.ops ?? []).filter(op => op?.droppedPaths?.length).map(op => op.droppedPaths.join(", "));
		const refused = (r?.warnings ?? []).filter(w => /REFUSED|DROPPED/.test(w?.code ?? ""));
		if (r?.status === "partial" || dropped.length || refused.length) throw coded("PARTIAL", `${what} landed only in part: ${[...dropped, ...refused.map(w => w.message)].join("; ") || "status partial"}`);
	}

	// what the Studio holds now: characters and objects (ids, names, kinds)
	async function sceneRows() {
		const rows = [];
		let cursor;
		for (let page = 0; page < 10; page++) {
			const r = await invoke("inspect_studio", { scope: "entities", fields: ["id", "kind", "name", "characterKind", "position", "renderer"], ...(cursor ? { cursor } : {}) });
			rows.push(...(r?.entities ?? []));
			if (!r?.nextCursor) break;
			cursor = r.nextCursor;
		}
		return rows;
	}

	async function apply(result, prev, rows, receipts, done) {
		const next = clone(prev);
		const sceneIds = new Set(rows.map(r => r.id));
		const unbound = rows.filter(r => r.kind === "character" && ![...prev.ids.values()].includes(r.id)).map(r => r.id);
		const idOf = name => next.ids.get(name);
		// a thing or person the user removed meanwhile is made again; shots are not entity rows, so the names keep them
		const live = name => { const id = idOf(name); return id && (sceneIds.has(id) || (prev.decls.get(name) ?? result.decls.get(name))?.value.kind === "shot") ? id : null; };
		const removeOld = async (name, kind) => {
			const id = live(name);
			if (!id) return;
			if (kind === "thing") await act("object.remove", { ids: [id] }, receipts);
			else if (kind === "person") await act("character.remove", { characterId: id }, receipts);
			else await act("shot.remove", { shotId: id }, receipts);
			next.ids.delete(name); sceneIds.delete(id);
		};
		// deletions, and names whose kind changed
		for (const name of result.deletes) { const was = prev.decls.get(name)?.value; if (was) { await removeOld(name, was.kind); done.removed.push(name); } next.decls.delete(name); }
		for (const name of result.touched) { const was = prev.decls.get(name)?.value, now = result.decls.get(name).value; if (was && was.kind !== now.kind) await removeOld(name, was.kind); }
		const changed = name => { const was = prev.decls.get(name)?.value; return !(was && live(name) && same(was, result.decls.get(name).value)); };
		const touched = result.touched.filter(name => result.decls.has(name));
		const of = kind => touched.filter(name => result.decls.get(name).value.kind === kind);
		const stage = { line: 0 };
		const step = async (name, fn) => { stage.line = result.decls.get(name).line; stage.name = name; await fn(); };
		try {
			// things first: a person's rest and a shot's framing read the set
			for (const name of of("thing")) {
				const t = result.decls.get(name).value;
				if (!changed(name)) { done.same.push(name); continue; }
				await step(name, async () => {
					const placement = { x: round(t.at.x), y: round(t.at.y), z: round(t.at.z), rot: round(t.turn) };
					const id = live(name);
					const r = await act("object.sculpt", { ...(id ? { id } : {}), name, placement, recipe: thingRecipe(t) }, receipts);
					const newId = id ?? idsIn(r)[0];
					if (!newId) throw coded("NO_ID", "the Studio answered no id for the new thing");
					next.ids.set(name, newId); sceneIds.add(newId);
					const check = /Box check: (.*?)\. Spans/.exec(r?.summary ?? "")?.[1];
					if (check && !/^no floating, hidden or below-floor parts$/.test(check)) done.notes.push(`${name}: ${check}`);
					for (const w of r?.warnings ?? []) if (w?.code && !/^SIZES_/.test(w.code)) done.notes.push(`${name}: ${w.message ?? w.code}`);
					(id ? done.changed : done.added).push(name);
				});
			}
			let peopleMoved = false;
			for (const name of of("person")) {
				const p = result.decls.get(name).value, was = prev.decls.get(name)?.value;
				if (!changed(name)) { done.same.push(name); continue; }
				peopleMoved = true;
				await step(name, async () => {
					let id = live(name);
					const fresh = !id;
					if (!id && unbound.length) {
						id = unbound.shift();
						await act("character.set", { id, set: { position: { x: p.at.x, y: 0, z: p.at.z }, rot: p.face, posture: p.posture, ...(p.color ? { tint: p.color } : {}), ...(p.scale ? { scale: p.scale } : {}) } }, receipts);
						try { await act("character.clearWaypoints", { characterId: id }, receipts); } catch { /* it had none */ }
					} else if (!id) {
						const r = await act("character.add", { character: { model: "proxy-figure", posture: p.posture, x: p.at.x, z: p.at.z, rot: p.face, ...(p.color ? { tint: p.color } : {}), ...(p.scale ? { scale: p.scale } : {}) } }, receipts);
						id = idsIn(r).find(x => !sceneIds.has(x));
						if (!id) throw coded("NO_ID", "the Studio answered no id for the new person");
					} else {
						await act("character.set", { id, set: { position: { x: p.at.x, y: 0, z: p.at.z }, rot: p.face, posture: p.posture, ...(p.color ? { tint: p.color } : {}), ...(p.scale ? { scale: p.scale } : {}) } }, receipts);
						if (was?.pins?.length) await act("character.clearWaypoints", { characterId: id }, receipts);
					}
					next.ids.set(name, id); sceneIds.add(id);
					for (const pin of p.pins) {
						await act("character.addWaypoint", { characterId: id, frame: pin.frame, position: { x: pin.x, z: pin.z }, ...(pin.posture ? { posture: pin.posture } : {}), ...(pin.y !== undefined ? { y: pin.y } : {}), ...(pin.face !== undefined ? { heading: pin.face } : {}) }, receipts);
					}
					(fresh ? done.added : done.changed).push(name);
				});
			}
			if (of("thing").some(changed)) peopleMoved = true;
			// shots: a changed one is made again (its old camera keys go with it), in start order; one framed from its
			// people is framed again when they or the set changed (it keeps its framing intent)
			const shots = touched.filter(name => result.decls.get(name).value.kind === "shot");
			const redo = shots.filter(changed);
			for (const name of redo) await step(name, async () => { if (live(name)) await removeOld(name, "shot"); });
			for (const name of [...redo].sort((a, b) => result.decls.get(a).value.start - result.decls.get(b).value.start)) {
				const s = result.decls.get(name).value;
				await step(name, async () => {
					const subjectIds = subjectsOf(s, result, next, done);
					await tool("operate_studio", { frame: s.start }, receipts);
					const made = await act("shot.create", {}, receipts);
					const id = idsIn(made).find(x => /^shot/.test(x) && !sceneIds.has(x));
					if (!id) throw coded("NO_ID", "the Studio answered no id for the new shot");
					next.ids.set(name, id); sceneIds.add(id);
					await act("shot.setRange", { shotId: id, range: { startFrame: s.start, endFrameExclusive: Math.min(s.end, frameCount) } }, receipts);
					await frame(s, id, subjectIds, receipts);
					(prev.decls.get(name) ? done.changed : done.added).push(name);
				});
			}
			if (peopleMoved) for (const [name, d] of result.decls) {
				if (d.value.kind !== "shot" || !d.value.intent || redo.includes(name) || !live(name)) continue;
				await step(name, async () => { await frame(d.value, live(name), subjectsOf(d.value, result, next), receipts); done.reframed.push(name); });
			}
			for (const name of shots) if (!redo.includes(name)) done.same.push(name);
		} catch (error) {
			throw Object.assign(error, { at: { line: stage.line, name: stage.name } });
		}
		for (const name of result.touched) next.decls.set(name, result.decls.get(name));
		next.vars = result.vars; next.macros = result.macros;
		return next;
	}
	// a shot frames the people among its subjects (the Studio frames cast); a thing named there is left out, and said so
	const subjectsOf = (s, result, next, done) => {
		const things = (s.subjects ?? []).filter(n => result.decls.get(n)?.value.kind === "thing");
		if (things.length && done) done.notes.push(`a shot frames people only: ${things.join(", ")} left out of its subjects`);
		const names = (s.subjects ?? [...result.decls].filter(([, d]) => d.value.kind === "person").map(([n]) => n)).filter(n => result.decls.get(n)?.value.kind === "person");
		const ids = names.map(n => next.ids.get(n)).filter(Boolean);
		if (!ids.length) throw coded("NO_SUBJECTS", "a shot needs at least one person in the scene to frame");
		return ids;
	};
	async function frame(s, shotId, subjectIds, receipts) {
		const framing = s.exact ? { exact: s.exact } : { intent: s.intent };
		await tool("frame_shot", { shotId, subjectIds, framing, keyAtFrame: s.start, ...(s.over ? { over: s.over } : {}) }, receipts);
		for (const k of s.keys ?? []) await tool("frame_shot", { shotId, subjectIds, framing: { exact: { position: k.position, lookAt: k.lookAt, focalMm: k.focalMm } }, keyAtFrame: k.frame }, receipts);
	}

	return { apply, sceneRows };
}
