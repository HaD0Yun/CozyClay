/**
 * The native scene kernel's tools as an MCP surface: eval, inspect, tx and render, the same four a box project's agent
 * has on the kernel in the Studio (bin/agent/box-kernel-tools.mjs), answering from one kernel session of this server.
 *
 * Which tools a server lists is its surface (server.mjs: `--surface` or COZYCLAY_MCP_SURFACE):
 *   legacy  the authoring tools of tool-handlers.mjs (the default, as before the switch existed)
 *   kernel  only the kernel's four tools; the server's instructions are the scene language the kernel reads
 *   fused   both lists; the kernel's tools work on the kernel's own scene, which the other tools do not read
 *
 * The kernel (`cozykernel serve`, native/kernel) starts on the first kernel tool call, so listing the tools needs no
 * binary; its session journal lives in a temporary folder removed when the server exits (the kernel, reading its input
 * to the end, ends with it).
 */
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { z } from "zod";

export const SURFACES = Object.freeze(["legacy", "kernel", "fused"]);

/** The surface `--surface <name>` names, else COZYCLAY_MCP_SURFACE, else legacy; any other name is refused. */
export function surfaceOf(argv, env) {
	const flag = argv.indexOf("--surface");
	const asked = flag === -1 ? env.COZYCLAY_MCP_SURFACE || "legacy" : argv[flag + 1];
	if (!SURFACES.includes(asked)) throw new Error(`--surface must be one of ${SURFACES.join(", ")} (got ${asked === undefined ? "nothing" : JSON.stringify(asked)}).`);
	return asked;
}

const INSPECT_DESCRIPTION = "Without changing anything: without name, the context (the clip's frames, fps and aspect, and the scene as script: every declared name as last written, with its id); with name, that one's measured facts.";

const ANNOTATIONS = {
	eval: { readOnlyHint: false, destructiveHint: true, idempotentHint: false, openWorldHint: false },
	inspect: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false },
	tx: { readOnlyHint: false, destructiveHint: true, idempotentHint: false, openWorldHint: false },
	render: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false },
};

/**
 * createKernelToolHandlers({ env? }) -> { handlers, instructions, cleanup }
 * handlers: registrations in tool-handlers.mjs's shape ({ name, title, description, inputSchema, annotations, live,
 * handler }); instructions: the scene language (bin/agent/box-script-spec.mjs BOX_KERNEL_SPEC); cleanup(): removes the
 * session folder (synchronous, for an exit hook).
 */
export async function createKernelToolHandlers({ env = process.env } = {}) {
	const [{ startKernel }, { BOX_KERNEL_SPEC, boxKernelContext, createBoxKernelTools }] = await Promise.all([
		import("../bin/agent/kernel-process.mjs"),
		import("../bin/agent/box-kernel-tools.mjs"),
	]);
	const session = "mcp";
	let started = null, root = null;
	const kernelNow = () => {
		started ??= (async () => {
			// one folder for the server's life: a kernel started again opens the session from its journal there
			root ??= mkdtempSync(join(tmpdir(), "cozyclay-mcp-kernel-"));
			const kernel = startKernel({ root, env });
			await kernel.call("open", session, {});
			return kernel;
		})();
		return started;
	};
	// the kernel is started by the first call that needs it; a kernel that ended is started again on the same session,
	// which continues from its journal (CONTRACT.md, open with a journal that holds lines)
	const kernel = { call: async (method, name, params) => {
		let k = await kernelNow();
		if (!k.alive()) { started = null; k = await kernelNow(); }
		return k.call(method, name, params);
	} };
	const tools = createBoxKernelTools({ kernel, session });
	const toMcp = result => ({ content: result.content });
	const handlers = tools.map(tool => ({
		name: tool.name,
		title: tool.label,
		// a client here has no context block, so inspect without a name answers it; its description says so
		description: tool.name === "inspect" ? INSPECT_DESCRIPTION : tool.description,
		inputSchema: z.fromJSONSchema(JSON.parse(JSON.stringify(tool.parameters))).shape,
		annotations: ANNOTATIONS[tool.name],
		live: false,
		// inspect without a name answers the scene with the clip it is in (frames, fps, aspect), as a Studio turn reads it
		handler: tool.name === "inspect"
			? async (args = {}) => (args.name ? toMcp(await tool.execute(null, args)) : { content: [{ type: "text", text: await boxKernelContext(kernel, session) }] })
			: async (args = {}) => toMcp(await tool.execute(null, args)),
	}));
	const cleanup = () => { if (root) rmSync(root, { recursive: true, force: true }); };
	return { handlers, instructions: BOX_KERNEL_SPEC, cleanup };
}
