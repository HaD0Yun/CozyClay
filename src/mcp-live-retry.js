// The MCP server's side of two agent refusals (#1426), kept out of mcp/tool-handlers.mjs:
//   - a TARGET_NOT_READY the editor marks recovery { action: "retry", retryAllowed: true } (a body, the shot camera
//     or a rig still loading) is re-sent with backoff for up to NOT_READY_WAIT_MS, as the Studio agent's sidecar
//     does (bin/agent/wait-not-ready.mjs), instead of handing the client a refusal it can only wait out. The
//     admission refused before anything changed, so a re-send under a fresh command id is safe; a caller that
//     named its own commandId (its idempotency key) gets the answer of that one send.
//   - set_camera frames a subject: the focus, else the active character, else the first character on stage.
//     With none at all it is refused here with what to do, not sent as subjectIds [null].
const NOT_READY_WAIT_MS = 8_000;
const FIRST_DELAY_MS = 250, MAX_DELAY_MS = 2_000;

const transient = receipt => receipt?.ok === false && receipt.code === "TARGET_NOT_READY" && receipt.recovery?.retryAllowed === true;
const pause = ms => new Promise(resolve => setTimeout(resolve, ms));

/** send(commandId) -> receipt, re-sent while it is a transient TARGET_NOT_READY. `options` { newId, sleep, maxMs }. */
export async function sendUntilReady(send, fixedId, { newId, sleep = pause, maxMs = NOT_READY_WAIT_MS } = {}) {
	if (fixedId) return send(fixedId);
	let waitedMs = 0, delay = FIRST_DELAY_MS;
	for (;;) {
		const receipt = await send(newId());
		if (!transient(receipt)) {
			if (!waitedMs || receipt?.ok !== true) return receipt;
			const warning = { code: "NOT_READY_WAITED", message: `The target was not ready (still loading); waited ${waitedMs} ms and re-sent the command.` };
			return { ...receipt, warnings: [...(Array.isArray(receipt.warnings) ? receipt.warnings : []), warning] };
		}
		if (waitedMs + delay > maxMs) return { ...receipt, message: `${receipt.message} Waited ${waitedMs} ms for it to become ready (the bound is ${maxMs} ms); still not ready.` };
		await sleep(delay);
		waitedMs += delay; delay = Math.min(MAX_DELAY_MS, delay * 2);
	}
}

/** The character set_camera measures its shot against, from the MCP focus and the editor's context. */
export function cameraSubjectId(focus, context) {
	const id = focus ?? context?.activeCharacterId ?? [...(context?.entities ?? []), ...(context?.entityIndex ?? [])].find(row => row?.kind && row.kind !== "object")?.id;
	if (typeof id === "string" && id) return id;
	throw Object.assign(new Error("set_camera measures the shot against a character, and this scene has none; add one first (add_character), then set the camera."), { code: "TARGET_NOT_READY" });
}
