// The page's end of the channel between a box project's page and an agent sidecar whose native kernel session owns
// the project's document (native/kernel/CONTRACT.md 2, 17.10). It rides the live hub (mcp/live-hub.mjs) both ways:
//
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
// Only this module and the bridge it hands messages to (scene-kernel.js) know the channel. A human project answers
// kernel_attach with { following: false } and never loads the kernel.
const waiting = new Map();

/** A box project's kernel start (box-kernel.js), fetched only when a box project opens: a human project never loads it. */
export const loadBoxKernel = appContext => import("./box-kernel.js").then(module => module.startBoxKernel(appContext));
let follower = null, sequence = 0;

const emit = detail => globalThis.dispatchEvent?.(new CustomEvent("cozyclay:command", { detail }));

/** The bridge that follows a sidecar (null: none; a human project). */
export function setKernelFollower(bridge, { form = "box", sceneId = null } = {}) {
	follower = bridge;
	if (bridge) emit({ type: "kernel.hello", form, sceneId });
}

/** A Session API call on the owning session, answered by the sidecar through kernel_answer. */
export function createHubLink({ session = null, timeoutMs = 30_000 } = {}) {
	const link = {
		session,
		request(method, params = {}) {
			const requestId = `kernel-${++sequence}`;
			return new Promise((resolve, reject) => {
				const timer = setTimeout(() => { waiting.delete(requestId); reject(Object.assign(new Error(`the kernel session did not answer ${method}`), { code: "TIMEOUT" })); }, timeoutMs);
				waiting.set(requestId, { resolve, reject, timer });
				emit({ type: "kernel.request", requestId, session: link.session, method, params });
			});
		},
	};
	return link;
}

/** The live-control handlers of the channel (App.jsx adds them to the editor's commands). */
export const kernelLinkHandlers = {
	async kernel_attach({ session, revision, document }) {
		if (!follower) return { following: false, reason: "this page has no box project open" };
		if (typeof session !== "string" || !Number.isInteger(revision) || !document) throw Object.assign(new Error("kernel_attach needs session, revision and document"), { code: "INVALID_ARGUMENT" });
		return follower.attach({ session, revision, document });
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
		const entry = waiting.get(requestId);
		if (!entry) return { delivered: false };
		waiting.delete(requestId); clearTimeout(entry.timer);
		if (response?.ok) entry.resolve(response.result);
		else entry.reject(Object.assign(new Error(response?.error?.message ?? "the kernel session refused the request"), { code: response?.error?.code ?? "KERNEL" }));
		return { delivered: true };
	},
};
