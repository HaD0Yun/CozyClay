// The editor's own state changes the agent sidecar acts on (bin/agent/studio-events.mjs), sent to the hub as event
// frames (mcp/LIVE-PROTOCOL.md "event"), for the editor client of live-control.js: each command bus event (the window's
// "cozyclay:command", App.jsx emitCommandEvent) of these types, with only these fields. Others stay in the page.
const FORWARDED_EVENTS = Object.freeze({
	"task.userEdit": ["taskId", "keys"],
	"task.dependencyChanged": ["taskId", "key", "by"],
	"task.finished": ["taskId"],
	"task.cancelled": ["taskId"],
	"task.released": ["taskId", "by"],
	"gesture.ended": [],
	// a box project's page and a sidecar's kernel session (src/kernel/kernel-link.js)
	"kernel.request": ["requestId", "session", "method", "params"],
	"kernel.patch": ["session", "ops", "base", "id"],
	"kernel.hello": ["form", "sceneId", "session"],
});
// Held while no hub is connected and sent after the next handshake; past this many the oldest go, and the hub is told
// how many and of which types (events.dropped), after the held ones.
export const LIVE_EVENT_BUFFER = 64;
// Not held: it only ends a wait for a command this socket refused, and with the socket gone nothing waits for it.
const NOT_HELD = new Set(["gesture.ended"]);

/**
 * Listens on target (an EventTarget; none: nothing is forwarded) and sends with send(frame) while open; send answers
 * true when the socket took the frame, and an event it did not take is held like one that came while closed. open():
 * the hub's handshake is done, the held events go, oldest first; closed(): the socket went, events are held again;
 * dispose(): stop.
 */
export function forwardBusEvents({ target, send }) {
	let ready = false, held = [], dropped = new Map();
	const onEvent = event => {
		const detail = event?.detail, fields = FORWARDED_EVENTS[detail?.type];
		if (!fields) return;
		const frame = { type: "event", name: detail.type, payload: Object.fromEntries(fields.filter(key => detail[key] !== undefined).map(key => [key, detail[key]])) };
		// behind held ones it waits its turn (the next open sends them in order)
		if (ready && !held.length && send(frame)) return;
		if (NOT_HELD.has(frame.name)) return;
		held.push(frame);
		if (held.length > LIVE_EVENT_BUFFER) { const gone = held.shift(); dropped.set(gone.name, (dropped.get(gone.name) ?? 0) + 1); }
	};
	if (typeof target?.addEventListener === "function") target.addEventListener("cozyclay:command", onEvent);
	return {
		open() {
			ready = true;
			while (held.length && send(held[0])) held.shift();
			if (held.length || !dropped.size) return; // the socket went again: what is left stays held
			if (send({ type: "event", name: "events.dropped", payload: { count: [...dropped.values()].reduce((a, b) => a + b, 0), names: Object.fromEntries(dropped) } })) dropped = new Map();
		},
		closed() { ready = false; },
		dispose() { ready = false; held = []; target?.removeEventListener?.("cozyclay:command", onEvent); },
	};
}
