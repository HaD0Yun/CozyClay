// The coordinator's events (studio-events.mjs), beside its routes (studio-task-routes.mjs): its board's events wait in
// one receiver for the coordinator, which reads them when its context is composed (as before) or, while a turn of it
// runs, at that turn's next step once one of them is an end that would wake it (event-delivery.mjs boardNote); and the
// editor's task.finished / cancelled / released wake a board task waiting out a SCOPE_BUSY backoff (studio-tasks.mjs wake).
import { createStudioEvents } from "./studio-events.mjs";
import { boardNote } from "./event-delivery.mjs";
import { mainContextText } from "./main-agent.mjs";

// The board events kept for the coordinator; past it the oldest go, said in its next context (mainContextText shows 50).
const KEPT = 2000;
const leftOut = dropped => (dropped?.board ? `\n(${dropped.board} older events were dropped before this turn read them)` : "");

/**
 * The coordinator's receiver (main: its routes' record; terminal: the board events that wake it). tell(event): a board
 * event in. context(board, eventTurn): the <task-board> and <task-events> text of a turn's context, taking the events
 * (eventTurn.told keeps them for a preempted hidden turn). heard(eventTurn, { reviewing }): at a step of a running turn,
 * the note of the events since, or null while none of them is an end, or while the end is the request's last and its
 * finished scene waits for its review (ended: the statuses of a task that has ended; reviewing: the turn is reviewed).
 * unshift, size, close as the receiver's.
 */
export function mainInbox({ events, main, terminal, ended = new Set() }) {
	events ??= createStudioEvents();
	const inbox = events.receive({ names: ["board"], sessionId: main.sessionId, bound: KEPT });
	const freed = events.receive({ names: ["task.finished", "task.cancelled", "task.released"], workspaceId: () => main.host?.workspaceId ?? null, onEvent: () => main.board?.wake?.() });
	const close = inbox.close;
	return Object.assign(inbox, {
		tell: event => events.publish({ name: "board", sessionId: main.sessionId, payload: event }),
		context(board, eventTurn) {
			const taken = inbox.take();
			if (eventTurn) eventTurn.told = taken.events;
			return mainContextText(board, taken.events.map(event => event.payload)) + leftOut(taken.dropped);
		},
		heard(eventTurn, { reviewing = true } = {}) {
			if (!inbox.some(event => terminal.has(event.payload.type))) return null;
			// the request's tasks have all ended with changes no review has measured: the finished scene is reviewed at the
			// start of the coordinator's next turn (studio-review.mjs settledEdits), so the events stay for that turn, which
			// the timer starts as before; a turn that read them here would leave the finished scene unreviewed
			if (reviewing && main.changed?.size && main.board?.board().every(task => ended.has(task.status))) return null;
			const taken = inbox.take();
			if (eventTurn) eventTurn.told.push(...taken.events);
			return boardNote(taken.events.map(event => event.payload)) + leftOut(taken.dropped);
		},
		close: () => { freed.close(); return close(); },
	});
}
