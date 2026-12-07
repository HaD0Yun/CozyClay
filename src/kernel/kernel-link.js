// The page's end of the channel between a box project's page and an agent sidecar whose native kernel session owns
// the project's document (native/kernel/CONTRACT.md 2, 17.10). It rides the live hub (mcp/live-hub.mjs). The page
// understands two forms of it and follows whichever a sidecar speaks:
//
// A. hub commands and Session API requests (the form this lane wrote first; test/kernel/verify-kernel-hub-browser.mjs)
//   sidecar -> page   hub commands to this editor (live-control.js handlers), each answered:
//     kernel_attach { session, revision, document }  the session owns the document; the page follows it from here
//                                                   -> { following: true, revision } | { following: false, reason }
//     kernel_delta  { session, delta }               a delta of CONTRACT.md 7.2 (pushed after each change)
//                                                   -> { applied, revision }
//     kernel_detach { session, document?, lines? }   the session ends; the page owns the document again (its last
//                                                   copy when none is sent; `lines` a journal to continue)
//                                                   -> { owner: true, revision }
//     kernel_answer { requestId, response }          the answer to a page request: the kernel's response line as an
//                                                   object ({ ok, result } or { ok: false, error })
//   page -> sidecar   event frames (live-events.js forwards them):
//     kernel.request { requestId, session, method, params }  a Session API call on the owning session: the page's
//                                                   edits as `patch` (with `base`), `tx` (undo, redo, checkpoint,
//                                                   rollback, list), `delta` and `doc` to catch up
//     kernel.hello   { form, sceneId }              sent when a box project's page connects, so a sidecar that runs
//                                                   with no page open can attach it and catch it up
//
// B. event frames both ways (the agent sidecar's own form: bin/agent/box-kernel-session.mjs)
//   sidecar -> page   event frames (App.jsx hands them to kernelLinkEvent):
//     kernel.document { session, revision, document }  the whole document: the page follows that session from here
//     kernel.delta    { session, revision, delta }     after every change, each revision once and in order
//     kernel.patched  { session, id, revision }        the page's patch `id` landed (its delta came before)
//     kernel.refused  { session, id, error }           the page's patch `id` did not land; kernel.document follows
//   page -> sidecar   event frames:
//     kernel.patch { session, ops, base, id }          an edit of the page, one at a time
//     kernel.hello { form, sceneId, session? }         as above; with `session`, the page asks for that session's
//                                                      whole document again (it lost its place)
//   This form has no history steps and no hand-back: the user's undo is the page's own and reaches the owner as a
//   patch, and an owner that does not answer a patch within `timeoutMs` is taken as gone (scene-kernel.js `lost`).
//
// Only this module and the bridge it hands messages to (scene-kernel.js) know the channel. A human project answers
// kernel_attach with { following: false }, ignores the events and never loads the kernel.
const waiting = new Map();
/** How long the page waits for an owner's answer, milliseconds: a Session API request of form A, a patch or a document of form B. */
export const LINK_TIMEOUTS = { request: 30_000, event: 10_000 };

/** A box project's kernel start (box-kernel.js), fetched only when a box project opens: a human project never loads it. */
export const loadBoxKernel = appContext => import("./box-kernel.js").then(module => module.startBoxKernel(appContext));
let follower = null, sequence = 0, eventLink = null;

const emit = detail => globalThis.dispatchEvent?.(new CustomEvent("cozyclay:command", { detail }));
const timeout = what => Object.assign(new Error(`the kernel session did not answer ${what}`), { code: "TIMEOUT" });
/** A promise settled by settle(id, ...) below, or refused with TIMEOUT after `timeoutMs`. */
const wait = (id, what, timeoutMs, send) => new Promise((resolve, reject) => {
	const timer = setTimeout(() => { waiting.delete(id); reject(timeout(what)); }, timeoutMs);
	waiting.set(id, { resolve, reject, timer });
	send?.();
});
function settle(id, value, error = null) {
	const entry = waiting.get(id);
	if (!entry) return false;
	waiting.delete(id); clearTimeout(entry.timer);
	if (error) entry.reject(error); else entry.resolve(value);
	return true;
}

/** The bridge that follows a sidecar (null: none; a human project). */
export function setKernelFollower(bridge, { form = "box", sceneId = null } = {}) {
	follower = bridge; eventLink = null;
	if (bridge) emit({ type: "kernel.hello", form, sceneId });
}

/** Form A: a Session API call on the owning session, answered by the sidecar through kernel_answer. */
export function createHubLink({ session = null, timeoutMs = LINK_TIMEOUTS.request } = {}) {
	const link = {
		session,
		request(method, params = {}) {
			const requestId = `kernel-${++sequence}`;
			return wait(requestId, method, timeoutMs, () => emit({ type: "kernel.request", requestId, session: link.session, method, params }));
		},
	};
	return link;
}

/** Form B: the page's patches as kernel.patch events, the whole document asked again with kernel.hello. */
export function createEventLink({ session = null, timeoutMs = LINK_TIMEOUTS.event } = {}) {
	const link = {
		session, expecting: false, held: null,
		patch({ ops, base }) {
			const id = `patch-${++sequence}`;
			return wait(id, "the patch", timeoutMs, () => emit({ type: "kernel.patch", session: link.session, ops, base, id }));
		},
		// after a refusal the owner sends the document unasked; otherwise the page asks for it
		whole() {
			const asked = link.expecting, held = link.held;
			link.expecting = false; link.held = null;
			if (held) return Promise.resolve(held); // it came before the bridge asked
			return wait(`document:${link.session}`, "with its document", timeoutMs, asked ? null : () => emit({ type: "kernel.hello", form: "box", session: link.session }));
		},
		catchUp: () => link.whole(),
	};
	return link;
}

/** The live-control handlers of form A (App.jsx adds them to the editor's commands). */
export const kernelLinkHandlers = {
	async kernel_attach({ session, revision, document }) {
		if (!follower) return { following: false, reason: "this page has no box project open" };
		if (typeof session !== "string" || !Number.isInteger(revision) || !document) throw Object.assign(new Error("kernel_attach needs session, revision and document"), { code: "INVALID_ARGUMENT" });
		eventLink = null;
		return follower.attach({ session, revision, document, link: createHubLink({ session }) });
	},
	async kernel_delta({ delta }) {
		if (!follower) return { applied: false, reason: "this page has no box project open" };
		return follower.receive(delta);
	},
	async kernel_detach({ document = null, lines = null } = {}) {
		if (!follower) return { owner: false, reason: "this page has no box project open" };
		return follower.release({ document, lines });
	},
	kernel_answer({ requestId, response }) {
		const error = response?.ok ? null : Object.assign(new Error(response?.error?.message ?? "the kernel session refused the request"), { code: response?.error?.code ?? "KERNEL" });
		return { delivered: settle(requestId, response?.result, error) };
	},
};

/**
 * Form B: an event frame from the hub (App.jsx's live-control onEvent). True when the name is one of the channel's,
 * whether or not a box project is open to hear it.
 */
export function kernelLinkEvent(name, payload = {}) {
	if (!["kernel.document", "kernel.delta", "kernel.patched", "kernel.refused"].includes(name)) return false;
	if (!follower || typeof payload.session !== "string") return true;
	const mine = eventLink && eventLink.session === payload.session && follower.following() === payload.session;
	if (name === "kernel.document") {
		if (!Number.isInteger(payload.revision) || !payload.document) return true;
		// asked for by the bridge (a gap, a refusal): it takes the document itself
		if (mine && settle(`document:${payload.session}`, { document: payload.document, revision: payload.revision })) return true;
		if (mine) { if (eventLink.expecting) eventLink.held = { document: payload.document, revision: payload.revision }; }
		else eventLink = createEventLink({ session: payload.session });
		void follower.attach({ session: payload.session, revision: payload.revision, document: payload.document, link: eventLink }).catch(error => console.warn("scene kernel: the session's document was not taken", error));
	} else if (!mine) {
		// a session this page does not follow (it has not been sent its document yet)
	} else if (name === "kernel.delta") {
		if (payload.delta) void follower.receive(payload.delta).catch(error => console.warn("scene kernel: a delta was not taken", error));
	} else if (name === "kernel.patched") {
		settle(payload.id, { revision: payload.revision });
	} else {
		eventLink.expecting = true; eventLink.held = null;
		settle(payload.id, null, Object.assign(new Error(payload.error?.message ?? "the kernel session refused the edit"), { code: payload.error?.code ?? "KERNEL" }));
	}
	return true;
}
