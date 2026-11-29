// A Studio turn's context as the changes since what this conversation was last shown. The first turn of a session (and
// of a scene) carries the whole <studio-context>; a later turn carries <studio-context changes since="r"> with only the
// fields and rows that differ from the context the model was shown last, whoever changed them (the model's edits, the
// user's in the editor, an installed motion), while the earlier context stays live in the view. Nothing earlier in the
// conversation is rewritten, so the cached prefix of the previous turn holds; the whole is still one inspect_studio call
// away. A chain of changes grows only while it is smaller than one whole context; then the whole is sent again and the
// older contexts and their changes are superseded as before. Changes are told only against the part the conversation
// still ends its contexts with, and only where they say everything: a row no longer given in detail is named, and
// another action list, another scene or a note that went away sends the whole. A view that lost the chain's whole context (studio-context-budget.mjs left
// the oldest turns out) gets the whole context back in place of the newest changes (ensureContextBase).
export const STUDIO_CONTEXT_PART = /^<studio-context( changes since="\d+")?>\n([\s\S]*?)\n<\/studio-context>/;
const escapeJson = value => JSON.stringify(value).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e").replaceAll("&", "\\u0026");
const ROWS = ["entities", "entityIndex"], SCENE_KEYS = ["workspaceId", "documentEpoch", "sceneId", "sceneEpoch"];
const MERGE = "These replace the earlier <studio-context>'s fields and rows of the same id; removedIds are gone; the rest stands.";
const byId = rows => new Map((Array.isArray(rows) ? rows : []).map(row => [row.id, JSON.stringify(row)]));
const sameScene = (a, b) => SCENE_KEYS.every(key => a?.host?.[key] === b?.host?.[key]);
// An index that names every entity: only then is an id it no longer lists a removed one.
const complete = value => Array.isArray(value?.entityIndex) && !value.entityPage?.indexOmitted;

/** The changes from `before` to `after` (two parsed contexts), or null when they cannot be told as changes: another
 * scene, an index that does not name every entity, another action list (the diet keeps that list in the system prompt). */
function contextChanges(before, after) {
	if (!sameScene(before, after) || !complete(before) || !complete(after) || !Number.isSafeInteger(before?.revision?.scene)) return null;
	if (JSON.stringify(before.actionIndex) !== JSON.stringify(after.actionIndex)) return null;
	const out = { changesSince: before.revision.scene, merge: MERGE };
	for (const key of new Set([...Object.keys(before), ...Object.keys(after)])) {
		if (ROWS.includes(key) || key === "schema") continue;
		if (!Object.hasOwn(after, key)) out[key] = null;
		else if (JSON.stringify(before[key]) !== JSON.stringify(after[key])) out[key] = after[key];
	}
	for (const key of ROWS) {
		const old = byId(before[key]), rows = (after[key] ?? []).filter(row => old.get(row.id) !== JSON.stringify(row));
		if (rows.length) out[key] = rows;
	}
	const now = new Set([...after.entityIndex, ...(after.entities ?? [])].map(row => row.id));
	const removed = [...new Set([...before.entityIndex, ...(before.entities ?? [])].map(row => row.id))].filter(id => !now.has(id)).sort();
	if (removed.length) out.removedIds = removed;
	// A row the earlier context gave in detail and this one only indexes: its earlier detail no longer stands (the
	// context's own word for a row without detail, as at its size limit).
	const detailed = new Set((after.entities ?? []).map(row => row.id));
	const undetailed = (before.entities ?? []).filter(row => now.has(row.id) && !detailed.has(row.id) && !row.detailsOmitted).map(row => ({ id: row.id, kind: row.kind, detailsOmitted: true }));
	if (undetailed.length) out.entities = [...(out.entities ?? []), ...undetailed];
	return out;
}

/** The newest studio context part (whole or changes) a conversation holds, as it was sent, or null. */
export function newestContextPart(messages) {
	for (let index = messages.length - 1; index >= 0; index -= 1) {
		if (messages[index]?.role !== "user" || !Array.isArray(messages[index].content)) continue;
		for (const part of messages[index].content) { const match = part?.type === "text" && typeof part.text === "string" ? STUDIO_CONTEXT_PART.exec(part.text) : null; if (match) return match[0]; }
	}
	return null;
}

/** What one session's model was last shown, and the whole context behind each changes part it was sent. */
export function createContextShown() {
	let shown = null, shownTail = "", sent = null, chain = 0;
	const wholes = new Map();
	return {
		/** The turn's context part for the encoded context text (JSON, then any notes after a newline). standing: the newest
		 * context part the conversation holds (newestContextPart). Changes are told only against the part this sent last
		 * and the conversation still ends its contexts with: after a turn whose message never reached the conversation, a
		 * conversation cut back or one restored from its file, the whole context is sent. */
		compose(contextText, standing = sent) {
			const text = String(contextText ?? ""), cut = text.indexOf("\n"), head = cut === -1 ? text : text.slice(0, cut), tail = cut === -1 ? "" : text.slice(cut);
			const whole = `<studio-context>\n${text}\n</studio-context>`;
			let value = null;
			try { value = JSON.parse(head); } catch { /* not one JSON line: sent whole, and the next turn starts a chain again */ }
			// a note after the JSON that the turn before carried and this one lacks would stand in the earlier part: whole then
			const changes = value && shown && sent !== null && standing === sent && !(shownTail && !tail) ? contextChanges(shown, value) : null;
			shown = value && typeof value === "object" ? value : null; shownTail = tail;
			const part = changes ? `<studio-context changes since="${changes.changesSince}">\n${escapeJson(changes)}${tail}\n</studio-context>` : null;
			if (!part || chain + part.length >= whole.length) { chain = 0; wholes.clear(); sent = whole; return whole; }
			chain += part.length; wholes.set(part, whole); sent = part;
			return part;
		},
		wholeOf: part => wholes.get(part),
	};
}

/** The prompt indices whose studio context stays live: the newest, and when it is a changes part, the parts back to the
 * whole context it builds on. Every other context is superseded (agent-runner.mjs studioContextDiet). */
export function liveContexts(messages, isContextPart) {
	const live = new Set();
	for (let index = messages.length - 1; index >= 0; index -= 1) {
		const part = Array.isArray(messages[index]?.content) && messages[index].role === "user" ? messages[index].content.find(isContextPart) : null;
		if (!part) continue;
		const match = STUDIO_CONTEXT_PART.exec(part.text);
		if (!match) { if (!live.size) live.add(index); break; }
		live.add(index);
		if (!match[1]) break;
	}
	return live;
}

/** A view whose newest context is a changes part with no whole context before it gets that part's whole context back
 * (from `wholeOf`), and its other changes parts superseded. */
export function ensureContextBase(messages, wholeOf, superseded) {
	const parts = messages.flatMap((message, index) => (message?.role === "user" && Array.isArray(message.content) ? message.content.map((part, at) => ({ index, at, part })) : []))
		.filter(({ part }) => part?.type === "text" && STUDIO_CONTEXT_PART.test(part.text ?? ""));
	const newest = parts.at(-1), match = newest && STUDIO_CONTEXT_PART.exec(newest.part.text);
	if (!match?.[1] || parts.some(({ part }) => !STUDIO_CONTEXT_PART.exec(part.text)[1])) return messages;
	const whole = wholeOf(match[0]);
	if (!whole) return messages;
	const swap = (index, at, text) => { const message = messages[index]; messages[index] = { ...message, content: message.content.map((part, i) => (i === at ? { ...part, text } : part)) }; };
	messages = [...messages];
	for (const { index, at, part } of parts.slice(0, -1)) swap(index, at, superseded + part.text.slice(STUDIO_CONTEXT_PART.exec(part.text)[0].length));
	swap(newest.index, newest.at, whole + newest.part.text.slice(match[0].length));
	return messages;
}
