// A box project's turn in the Studio when the native scene kernel owns the document (COZYCLAY_KERNEL=1): one
// `cozykernel serve` per sidecar, one kernel session per conversation with its journal under the config folder (so
// checkpoints and undo outlive a turn and a restart), and the page a follower of that session over the live hub's
// event frames (CONTRACT.md 2). The sidecar's side of that channel, all of it:
//
// to the editor of the turn's workspace (mcp/live-hub.mjs sendEvent):
//   kernel.document { session, revision, document }   the whole document: when this sidecar opens the session, when the
//                                                     conversation moves to another workspace, in answer to
//                                                     kernel.hello, and after a refused patch (the page replaces its copy)
//   kernel.delta    { session, revision, delta }      after every change, whoever made it, each revision once and in
//                                                     order (CONTRACT.md 7.2: from, to, changes | document)
//   kernel.patched  { session, id, revision }         the page's patch `id` landed; its delta was sent before this
//   kernel.refused  { session, id, error: { code, message, path? } }   the page's patch `id` did not land (CONFLICT,
//                                                     INVALID_ARGUMENT, ...); kernel.document follows
// from the editor (hub event frames, studio-events.mjs names them):
//   kernel.patch { session, ops, base?, id? }         an edit of the page as patch ops (CONTRACT.md 7.1), made on
//                                                     revision `base`; one at a time: the next after patched / refused
//   kernel.hello { session? }                         the page asks for the whole document of the session it follows
//                                                     (without a name: the session of its workspace's last turn)
// The session starts from its journal, or as a new box project: the page's own document is not handed over yet.
import { join } from "node:path";
import { homedir } from "node:os";
import { KernelError, startKernel } from "./kernel-process.mjs";
import { BOX_KERNEL_SPEC, boxKernelContext, createBoxKernelTools, deltaFeed } from "./box-kernel-tools.mjs";

let shared = null;
const opened = new Map(); // kernel session name -> { workspaceId, hub, send, tell, receiver }
const lastOf = new Map(); // workspace id -> the kernel session its last turn used
const configDir = env => env.COZYCLAY_CONFIG_DIR || join(env.XDG_CONFIG_HOME || join(homedir(), ".config"), "cozyclay");
const forget = () => { for (const held of opened.values()) held.receiver?.close(); opened.clear(); lastOf.clear(); };

/** The sidecar's kernel process, started on first use; a process that ended is started again. */
function kernelOf(env) {
	if (!shared?.alive()) {
		forget();
		shared = startKernel({ root: join(configDir(env), "kernel-sessions"), env });
	}
	return shared;
}

/** A session name the kernel's --root accepts as a folder name. */
export const kernelSessionName = sessionId => `box-${String(sessionId).replace(/[^A-Za-z0-9._-]/g, "_").slice(0, 100)}`;

/** What the page sent for this session: a patch is applied and answered, a hello is answered with the document. */
async function fromPage(kernel, session, held, { name, payload }) {
	try {
		if (name === "kernel.hello") { await held.tell.whole(); return; }
		const id = payload.id ?? null;
		try {
			const { revision } = await kernel.call("patch", session, { ops: payload.ops, ...(Number.isInteger(payload.base) ? { base: payload.base } : {}) });
			await held.tell();
			held.send("kernel.patched", { session, id, revision });
		} catch (error) {
			if (!(error instanceof KernelError)) throw error;
			held.send("kernel.refused", { session, id, error: { code: error.code, message: error.message, ...(error.path !== undefined ? { path: error.path } : {}) } });
			await held.tell.whole();
		}
	} catch (error) { console.warn(`[box-kernel] ${name} not answered: ${error.message}`); }
}

/**
 * kernelBoxTurn({ sessionId, hub, workspaceId, events?, env }) -> { tools, spec, context }: what agent-routes.mjs hands a
 * box turn in place of the page's box-script tools. events: the sidecar's studio events (studio-events.mjs), on which
 * the page's kernel.patch and kernel.hello arrive; without it the page is told and not heard.
 */
export async function kernelBoxTurn({ sessionId, hub, workspaceId, events = null, env = process.env }) {
	const kernel = kernelOf(env), session = kernelSessionName(sessionId);
	let held = opened.get(session);
	if (!held) {
		await kernel.call("open", session, {});
		const { revision } = await kernel.call("revision", session, {});
		held = { workspaceId, hub };
		held.send = (name, payload) => { try { held.hub?.sendEvent?.(held.workspaceId, name, payload); } catch (error) { console.warn(`[box-kernel] ${name} not sent: ${error.message}`); } };
		held.tell = deltaFeed({ kernel, session, from: revision, send: (delta, to) => held.send("kernel.delta", { session, revision: to, delta }), sendWhole: (document, at) => held.send("kernel.document", { session, revision: at, document }) });
		const concerns = (payload, event) => (event.name === "kernel.hello" && payload.session === undefined ? lastOf.get(held.workspaceId) === session : payload.session === session);
		held.receiver = events?.receive?.({ names: ["kernel.patch", "kernel.hello"], workspaceId: () => held.workspaceId, test: concerns, onEvent: event => { void fromPage(kernel, session, held, event); } }) ?? null;
		opened.set(session, held);
		await held.tell.whole();
	} else if (held.workspaceId !== workspaceId || held.hub !== hub) {
		// the conversation goes on in another workspace: that page has no copy yet
		Object.assign(held, { workspaceId, hub });
		await held.tell.whole();
	}
	lastOf.set(workspaceId, session);
	const tools = createBoxKernelTools({ kernel, session, changed: held.tell });
	return { tools, spec: BOX_KERNEL_SPEC, context: await boxKernelContext(kernel, session) };
}

/** Ends the sidecar's kernel process (its sessions' journals stay on disk and are continued by the next one). */
export async function closeBoxKernel() {
	const kernel = shared;
	shared = null; forget();
	await kernel?.close();
}
