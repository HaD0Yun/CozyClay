// The motion tool's events (studio-events.mjs), beside the door (motion-door.mjs): a plain turn hears its motion end at
// its next step (motion.ended), and while a writer runs, what the user sends to the conversation's running turn reaches
// it too, as typed, between its steps (steer). Who a message is for: the engine cannot tell what words mean, and the
// user's words of a turn reach the writer as typed already, so every message the user sends while the writer works goes
// to both the agent (as before) and the writer; a message meant for the agent alone costs the writer reading its
// characters at its next model call. Once the writer has answered (ANSWERED) it takes no more: a message that waits then
// is the agent's alone (motion.steer dropped), so no later model call of the writer replaces its report, whose
// install and missing (its fields, or its lines where it gives none) decide the install and what the user is told (motion-run.mjs).
import { createSteerInbox } from "./steer-inbox.mjs";

// the turn-end message of the result (motion-door.mjs ENDED), told at a step of the turn instead
const OBSERVED = "Studio motion observation:", HEARD = "Studio motion observation (event motion.ended):";
// The writer has answered: its message with no motion call in it (the report), or a compile that took the report it
// carried (src/lowvis/pi/harness.mjs ends the run on it). Events of the writer's pi Agent.
// What a message is, said to the writer the way its request says whose words it reads (motion-request.mjs WORDS): the
// user's to the Studio, exactly as typed (the Studio agent reads the same message), or the coordinator's to a task.
const WORDS = { user: "USER'S WORDS (a message the user sent to the Studio while you work, exactly as typed):", task: "COORDINATOR'S WORDS (added to this task's instructions while you work):" };
const ANSWERED = event => (event?.type === "message_end" && event.message?.role === "assistant" && !(event.message.content ?? []).some(part => part?.type === "toolCall")) || (event?.type === "tool_execution_end" && event.result?.terminate === true);

/**
 * null without events. ended(): the door's motion settled (published for this conversation's turn). steering(): a steer
 * inbox for one writer run, fed by the steer events of this session, its received and dropped told on the sending
 * turn's stream as motion.steer frames (tell(turnId, frame)); close() when the run settles. attach(door): the door with
 * heard() (event-delivery.mjs): the result, once it ended since the last step and this turn holds it uncollected;
 * pending() no longer counts that motion; closed() when the turn's stream ends.
 */
export function motionEvents({ events, value, tell = () => {}, signal = null }) {
	if (!events) return null;
	const plain = !value.task, hears = plain ? events.receive({ names: ["motion.ended"], sessionId: value.sessionId }) : null;
	signal?.addEventListener?.("abort", () => hears?.close(), { once: true });
	return {
		ended: plain ? () => events.publish({ name: "motion.ended", sessionId: value.sessionId, payload: { job: value.turnId ?? "" } }) : null,
		steering() {
			const turns = new Map(), said = state => id => tell(turns.get(id) ?? value.turnId, { type: "motion.steer", id, state });
			const inbox = createSteerInbox({ received: said("received"), dropped: said("dropped"), until: ANSWERED });
			const receiver = events.receive({ names: ["steer"], sessionId: value.sessionId, onEvent: ({ payload }) => { turns.set(payload.id, payload.turnId); if (!inbox.steer(`${WORDS[payload.of] ?? WORDS.user}\n${payload.text}`, payload.images ?? [], payload.id)) said("dropped")(payload.id); } });
			return { inbox, close: () => { receiver.close(); inbox.close(); } };
		},
		attach(door) {
			if (!plain) return door;
			const unfinished = door.unfinished, pending = door.pending;
			// due: the motion this turn holds uncollected has ended and its end is unread, so the next heard() hands its result over
			const due = () => hears.size > 0 && pending(true);
			return Object.assign(door, {
				// the review before the reply (studio-review.mjs) waits for a motion still to collect: one whose result reaches the
				// agent at this very step is not one, so the review runs at that step and the reply is written once, after both
				pending: (ended = false) => (ended ? pending(true) : pending() && !due()),
				heard: async () => { const told = due(); hears.take(); return told ? (await unfinished())?.replace(OBSERVED, HEARD) ?? null : null; },
				// the turn's stream ended (agent-routes.mjs done): a run after a review still heard until here
				closed: () => { hears.close(); },
			});
		},
	};
}
