// What a running loop reads of the events that concern it (studio-events.mjs), at its next step: agent-runner.mjs hands
// input.heard() to the loop where steering messages enter (pi's prepareNextTurn, before the next model call), and only
// when the loop calls the model again anyway, so an event never makes a model call of its own. A loop that ends first
// leaves its events where a later reader takes them (the coordinator's next context, the motion's turn-end message).
// The note is the engine's: one user message labelled as the editor's own (session-store.mjs OBSERVATION_LABEL).
import { mainContextText } from "./main-agent.mjs";

const EVENT_LABEL = "Studio event observation";
const listOf = keys => `${keys.slice(0, 6).join(", ")}${keys.length > 6 ? ` and ${keys.length - 6} more` : ""}`;
// the editor's events a task run is told; of the ones the editor could not send (events.dropped), only these concern it
const TASK_EVENTS = ["task.userEdit", "task.dependencyChanged"];
const lost = (names = {}) => Object.entries(names).filter(([name, n]) => TASK_EVENTS.includes(name) && n > 0);
const LINES = {
	"task.userEdit": ({ keys = [] }) => `the user edited ${listOf(keys)} in the Studio while this task ran; ${keys.length === 1 ? "it is" : "they are"} in this task's scope.`,
	"task.dependencyChanged": ({ key, by }) => `${key}, which this task reads, was changed by task ${by}.`,
	"events.dropped": ({ names }) => `the Studio could not send ${lost(names).reduce((sum, [, n]) => sum + n, 0)} of its events while it was not connected (${lost(names).map(([name, n]) => `${name} ${n}`).join(", ")}).`,
};
const names = events => [...new Set(events.map(event => event.name))].join(", ");
const droppedLines = dropped => Object.entries(dropped).map(([name, n]) => `- ${n} older ${name} event${n === 1 ? " was" : "s were"} left out.`);

/** The note of one task run's events ({ events, dropped } of a receiver's take()), or null. */
export function taskNote({ events, dropped = {} }) {
	if (!events.length && !Object.keys(dropped).length) return null;
	return `${EVENT_LABEL} (${names(events) || "dropped"}):\n${[...events.map(event => `- ${LINES[event.name]?.(event.payload) ?? event.name}`), ...droppedLines(dropped)].join("\n")}`;
}

/** The coordinator's note: its board events as its context's <task-events> block (main-agent.mjs mainContextText), or null. */
export function boardNote(events) {
	if (!events.length) return null;
	return `${EVENT_LABEL} (${[...new Set(events.map(event => event.type))].join(", ")}):${mainContextText({ board: () => [] }, events).replace(/^\n<task-board>\[\]<\/task-board>/, "")}`;
}

const NOTICE = /^(.+), which this task reads, was changed by task (.+)\.$/;
const MOVED = /^(.+) changed outside this task \(the user, or an undo\)/;

/**
 * A task run's hearing: the editor's events about its task (task.userEdit, task.dependencyChanged, events.dropped).
 * heard() -> the note for the next step, or null. tools(list): its tools, so that a fact the run learns another way is
 * told once: a receipt's DEPENDENCY_CHANGED notice (src/bus-tasks.js record) already told as an event is left out of
 * the receipt, and one told by the receipt first drops its unread event; a STALE_TARGET refusal naming keys the user
 * changed drops their unread task.userEdit. close() -> the receiver's counts.
 */
export function taskHearing({ events, sessionId, workspaceId, taskId }) {
	const receiver = events.receive({ names: [...TASK_EVENTS, "events.dropped"], sessionId, workspaceId, test: (payload, event) => (event.name === "events.dropped" ? lost(payload.names).length > 0 : payload.taskId === taskId) });
	const told = new Set(); // `${key} ${by}` of the dependency changes this run was told
	const tells = { notes: 0, chars: 0, left: 0 };
	const heard = () => {
		const taken = receiver.take();
		for (const event of taken.events) if (event.name === "task.dependencyChanged") told.add(`${event.payload.key} ${event.payload.by}`);
		const note = taskNote(taken);
		if (note) { tells.notes += 1; tells.chars += note.length; }
		return note;
	};
	const seen = result => {
		if (!Array.isArray(result?.warnings)) return result;
		const warnings = result.warnings.filter(warning => {
			const match = warning?.code === "DEPENDENCY_CHANGED" && NOTICE.exec(String(warning.message ?? ""));
			if (!match) return true;
			const id = `${match[1]} ${match[2]}`;
			if (told.has(id)) { tells.left += 1; return false; }
			told.add(id);
			receiver.discard(event => event.name === "task.dependencyChanged" && `${event.payload.key} ${event.payload.by}` === id);
			return true;
		});
		return warnings.length === result.warnings.length ? result : { ...result, warnings };
	};
	const refused = error => {
		const match = error?.code === "STALE_TARGET" && MOVED.exec(String(error.message ?? ""));
		if (match) {
			const keys = new Set(match[1].split(", "));
			receiver.discard(event => event.name === "task.userEdit" && (event.payload.keys ?? []).every(key => keys.has(key)));
		}
		throw error;
	};
	return {
		heard,
		tools: list => list.map(tool => ({ ...tool, handler: async (args, call) => { try { return seen(await tool.handler(args, call)); } catch (error) { return refused(error); } } })),
		close: () => ({ ...receiver.close(), ...tells }),
	};
}

/** One engine message of the texts heard at a step (null ones left out), or null when none. */
function noteMessage(texts) {
	const parts = texts.filter(text => typeof text === "string" && text);
	return parts.length ? { role: "user", content: parts.map(text => ({ type: "text", text })) } : null;
}

/**
 * A turn's input.heard (agent-runner.mjs): at a step, one message of what its sources tell (a task's hearing, the
 * coordinator's board, the motion door), each a function answering a text or null; undefined when it has none, so a
 * turn with nothing to hear runs as before. send: the panel's frame of each note, its event names and characters.
 */
export function turnHeard(sources, send) {
	const live = sources.filter(source => typeof source === "function");
	if (!live.length) return undefined;
	return async () => {
		// a note that could not be made never fails the turn it was for (the log says so)
		const message = noteMessage(await Promise.all(live.map(async source => { try { return await source(); } catch (error) { console.warn(`[agent] event note skipped: ${error?.message ?? error}`); return null; } })));
		// names: the event names of each note's label ("Studio event observation (a, b):", "Studio motion observation (event motion.ended):")
		if (message) send({ type: "event.delivered", names: message.content.map(part => /\((?:event )?([^)]*)\)/.exec(part.text)?.[1] ?? "").join(", "), chars: message.content.reduce((sum, part) => sum + part.text.length, 0) });
		return message;
	};
}
