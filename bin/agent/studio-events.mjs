// State changes delivered to who needs them, once, in order, instead of the receiver asking, sleeping or re-sending.
// One place says what an event is: its name, the key under which a later one replaces an earlier one nobody read yet,
// and whom it concerns. Producers: the editor (its bus events, forwarded by src/live-events.js as hub event frames,
// which mcp/live-hub.mjs hands to its onEvent, agent-routes.mjs) and the sidecar itself (a board change, a motion that
// ended, a user's steer). Each Studio session's receivers read its queue: a running loop takes what
// concerns it at its next step (event-delivery.mjs), a wait wakes on the event that ends its condition (sleeper), a push
// receiver hears at once (the motion writer's inbox, the board's scope wait).
//   const events = createStudioEvents();
//   events.publish({ name, payload, workspaceId })           // an editor's event: every receiver of that workspace
//   events.publish({ name, payload, sessionId })             // a sidecar event: the receivers of that session
//   const r = events.receive({ sessionId, workspaceId, names, test, bound, onEvent });
//   r.take() -> { events, dropped }; r.discard(test); r.unshift(events); r.close()
import { sleepUnlessAborted } from "./studio-busy-wait.mjs";

const list = value => (Array.isArray(value) ? value : []), union = (a, b) => [...new Set([...list(a), ...list(b)])];

/** name -> { from, concerns, key(payload) (null: never coalesced), merge(earlier, later)? }. */
const STUDIO_EVENTS = Object.freeze({
	// the user's own edit of a key a running task holds (src/bus-tasks.js admit): concerns that task's run
	"task.userEdit": { from: "editor", concerns: "task", key: p => p.taskId, merge: (a, b) => ({ ...b, keys: union(a.keys, b.keys) }) },
	// another task changed a key this task reads (src/bus-tasks.js record): concerns the reader's run
	"task.dependencyChanged": { from: "editor", concerns: "task", key: p => `${p.taskId} ${p.key}` },
	// a task's keys went back to the editor (finished, cancelled, released as an orphan): concerns a board waiting on SCOPE_BUSY
	"task.finished": { from: "editor", concerns: "scope", key: p => p.taskId },
	"task.cancelled": { from: "editor", concerns: "scope", key: p => p.taskId },
	"task.released": { from: "editor", concerns: "scope", key: p => p.taskId },
	// the user's last open gesture closed (src/command-bus.js): concerns a command waiting out TARGET_BUSY "editor gesture"
	"gesture.ended": { from: "editor", concerns: "gesture", key: () => "" },
	// the editor held more events than it keeps while no hub was connected (src/live-events.js LIVE_EVENT_BUFFER)
	"events.dropped": { from: "editor", concerns: "task", key: null },
	// a page that follows a native scene kernel session (box-kernel-session.mjs): an edit of its own as patch ops, and
	// its asking for the whole document (it connected, or lost its copy); each concerns the session the payload names
	"kernel.patch": { from: "editor", concerns: "kernel", key: null },
	"kernel.hello": { from: "editor", concerns: "kernel", key: () => "" },
	// a board event (studio-tasks.mjs tell): concerns the coordinator of that board
	board: { from: "sidecar", concerns: "coordinator", key: null },
	// a plain turn's motion settled (motion-door.mjs): concerns the turn of the conversation that holds it
	"motion.ended": { from: "sidecar", concerns: "turn", key: p => p.job ?? "" },
	// a message the user sent to the running turn (agent-routes.mjs steer): concerns the motion writer while one writes
	steer: { from: "sidecar", concerns: "writer", key: null },
});

/** The waits that end on an event (sleeper kind -> the events that end them); a kind not named here sleeps its time. */
const WAKES = Object.freeze({ gesture: ["gesture.ended"] });

const EVENT_BOUND = 32;

export function createStudioEvents({ bound = EVENT_BOUND, now = Date.now } = {}) {
	const receivers = new Set();
	let seq = 0;
	const published = {}, unheard = {};
	const count = (into, name, n = 1) => { into[name] = (into[name] ?? 0) + n; };
	function publish({ name, payload = {}, workspaceId = null, sessionId = null }) {
		const kind = STUDIO_EVENTS[name];
		// an editor's event comes with its workspace, a sidecar's with its session: a name of the other side is no event
		if (!kind || !payload || typeof payload !== "object" || kind.from !== (sessionId != null ? "sidecar" : "editor")) return 0;
		const event = { seq: ++seq, name, payload, workspaceId, sessionId, at: now(), key: kind.key ? `${name}|${kind.key(payload)}` : null };
		count(published, name);
		let reached = 0;
		// a payload that does not read as its kind reaches nobody and never fails the producer (the hub's frame handler)
		for (const receiver of [...receivers]) if (receiver.takes(event)) try { receiver.push(event); reached += 1; } catch { /* left out */ }
		if (!reached) count(unheard, name);
		return reached;
	}
	/**
	 * A receiver of one session: names (the events it reads), sessionId (a sidecar event is that session's), workspaceId
	 * (an editor's event is that workspace's; a function when it moves, as a coordinator's host does), test(payload) (it
	 * concerns this receiver: a task's own id). onEvent(event): pushed at once; else held until take(), with an unread
	 * event of the same key replaced by the later one (merged where the kind says) and past `bound` the oldest dropped,
	 * counted by name (take() says how many).
	 */
	function receive({ names, sessionId = null, workspaceId = null, test = () => true, bound: max = bound, onEvent = null }) {
		const wanted = new Set(names), held = [], stats = { delivered: {}, coalesced: 0, dropped: {}, closedUnread: 0 };
		let dropped = {}, closed = false;
		const workspace = () => (typeof workspaceId === "function" ? workspaceId() : workspaceId);
		const receiver = {
			stats,
			get size() { return held.length; },
			/** Whether an unread event passes test (nothing is taken). */
			some: test => held.some(test),
			takes(event) {
				if (closed || !wanted.has(event.name)) return false;
				if (event.sessionId != null && event.sessionId !== sessionId) return false;
				if (event.workspaceId != null && event.workspaceId !== workspace()) return false;
				if (event.sessionId == null && event.workspaceId == null) return false;
				try { return Boolean(test(event.payload, event)); } catch { return false; }
			},
			push(event) {
				if (onEvent) { count(stats.delivered, event.name); try { onEvent(event); } catch { /* a receiver never fails the producer */ } return; }
				const at = event.key ? held.findIndex(e => e.key === event.key) : -1;
				if (at >= 0) {
					const [earlier] = held.splice(at, 1), merge = STUDIO_EVENTS[event.name].merge;
					if (merge) event = { ...event, payload: merge(earlier.payload, event.payload) };
					stats.coalesced += 1;
				}
				held.push(event);
				while (held.length > max) { const gone = held.shift(); count(dropped, gone.name); count(stats.dropped, gone.name); }
			},
			/** What arrived since the last take, oldest first, and how many the bound dropped meanwhile (by name). */
			take() {
				const events = held.splice(0), out = { events, dropped };
				dropped = {};
				for (const event of events) count(stats.delivered, event.name);
				return out;
			},
			/** Put taken events back in front (a reader that could not tell them: the coordinator's preempted hidden turn). */
			unshift(events) {
				for (const event of events) count(stats.delivered, event.name, -1);
				held.unshift(...events);
			},
			/** Drop the unread events the reader learned another way (a receipt's notice, a refusal); answers how many. */
			discard(test) {
				let n = 0;
				for (let i = held.length - 1; i >= 0; i--) if (test(held[i])) { held.splice(i, 1); n += 1; }
				return n;
			},
			close() {
				if (closed) return stats;
				closed = true; receivers.delete(receiver);
				stats.closedUnread += held.length; held.length = 0;
				return stats;
			},
		};
		receivers.add(receiver);
		return receiver;
	}
	/**
	 * sleep(ms, signal, kind) for the waits of studio-busy-wait.mjs and wait-not-ready.mjs: it ends at the first event of
	 * WAKES[kind] from that workspace, answering the milliseconds it slept (at least 1), else after ms (true) or at an
	 * abort (false). A kind with no event, or none sent by the editor, sleeps exactly as sleepUnlessAborted. waits[kind]
	 * counts each sleep, the milliseconds slept and the ones an event ended.
	 */
	function sleeper({ workspaceId }) {
		const waits = {};
		const sleep = (ms, signal, kind) => {
			const names = WAKES[kind];
			const record = waits[kind ?? "timed"] ??= { sleeps: 0, ms: 0, woken: 0 };
			record.sleeps += 1;
			const started = now();
			if (!names) return sleepUnlessAborted(ms, signal).then(value => { record.ms += now() - started; return value; });
			return new Promise(resolve => {
				if (signal?.aborted) return resolve(false);
				let receiver = null;
				const done = value => { clearTimeout(timer); signal?.removeEventListener?.("abort", onAbort); receiver?.close(); record.ms += now() - started; resolve(value); };
				const onAbort = () => done(false);
				const timer = setTimeout(() => done(true), ms);
				signal?.addEventListener?.("abort", onAbort, { once: true });
				receiver = receive({ names, workspaceId, onEvent: () => { record.woken += 1; done(Math.max(1, now() - started)); } });
			});
		};
		return Object.assign(sleep, { waits });
	}
	return { publish, receive, sleeper, stats: () => ({ published: { ...published }, unheard: { ...unheard }, receivers: receivers.size }) };
}
