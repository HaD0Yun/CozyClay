// A box project's turn in the Studio when the native scene kernel owns the document (COZYCLAY_KERNEL=1): one
// `cozykernel serve` per sidecar, one kernel session per conversation with its journal under the config folder (so
// checkpoints and undo outlive a turn and a restart), and the page told every change through the live hub, so a
// page that follows the kernel (CONTRACT.md 2) shows the kernel's document. Events, to the editors of the turn's
// workspace (mcp/live-hub.mjs sendEvent):
//   kernel.document { session, revision, document }   when this sidecar opens the session (the page replaces its copy)
//   kernel.delta    { session, revision, delta }       after every change (CONTRACT.md 7.2: from, to, changes | document)
import { join } from "node:path";
import { homedir } from "node:os";
import { startKernel } from "./kernel-process.mjs";
import { BOX_KERNEL_SPEC, boxKernelContext, createBoxKernelTools } from "./box-kernel-tools.mjs";

let shared = null;
const opened = new Set();
const configDir = env => env.COZYCLAY_CONFIG_DIR || join(env.XDG_CONFIG_HOME || join(homedir(), ".config"), "cozyclay");

/** The sidecar's kernel process, started on first use; a process that ended is started again. */
function kernelOf(env) {
	if (!shared?.alive()) {
		shared = startKernel({ root: join(configDir(env), "kernel-sessions"), env });
		opened.clear();
	}
	return shared;
}

/** A session name the kernel's --root accepts as a folder name. */
export const kernelSessionName = sessionId => `box-${String(sessionId).replace(/[^A-Za-z0-9._-]/g, "_").slice(0, 100)}`;

/**
 * kernelBoxTurn({ sessionId, hub, workspaceId, env }) -> { tools, spec, context }: what agent-routes.mjs hands a box
 * turn in place of the page's box-script tools.
 */
export async function kernelBoxTurn({ sessionId, hub, workspaceId, env = process.env }) {
	const kernel = kernelOf(env), session = kernelSessionName(sessionId);
	const send = (name, payload) => { try { hub?.sendEvent?.(workspaceId, name, payload); } catch (error) { console.warn(`[box-kernel] ${name} not sent: ${error.message}`); } };
	if (!opened.has(session)) {
		await kernel.call("open", session, {});
		opened.add(session);
		const { revision, document } = await kernel.call("doc", session, {});
		send("kernel.document", { session, revision, document });
	}
	const tools = createBoxKernelTools({ kernel, session, publish: (delta, revision) => send("kernel.delta", { session, revision, delta }) });
	return { tools, spec: BOX_KERNEL_SPEC, context: await boxKernelContext(kernel, session) };
}

/** Ends the sidecar's kernel process (its sessions' journals stay on disk and are continued by the next one). */
export async function closeBoxKernel() {
	const kernel = shared;
	shared = null; opened.clear();
	await kernel?.close();
}
