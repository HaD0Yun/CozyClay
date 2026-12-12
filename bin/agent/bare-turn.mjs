// A bare turn ({ tools: "none" }, host capability "agent-bare-turn"): a host that brings its own canvas and rules in
// the turn's text asks for a model with no Workflow tools and this short prompt instead of SYSTEM_PROMPT, so the model
// never calls an editor tool that cannot answer there. Its runner is kept apart from the session's normal one.
export const HOST_TURN_PROMPT = "You answer in a chat of an app that hosts the CozyClay Studio. Each message holds a block from that app that says what it can do and how to answer. You have no tools in this chat: answer in text only, as that block describes.";

// The saved history as a bare turn reads it: calls of tools and their results (from turns that had tools) are left
// out, since a request that holds tool calls must also name tools. The history kept on disk is not changed.
function withoutToolCalls(store) {
	const strip = (history) => (Array.isArray(history) ? history : []).flatMap((message) => {
		if (message?.role === "toolResult") return [];
		if (message?.role !== "assistant" || !Array.isArray(message.content)) return [message];
		const content = message.content.filter((part) => part?.type !== "toolCall");
		return content.length ? [{ ...message, content }] : [];
	});
	return { ...store, read: (id) => { const saved = store.read(id); return saved ? { ...saved, history: strip(saved.history) } : saved; } };
}

/** Opens (or reuses) the workflow runner/session for either a normal or bare turn.
 * Switching a session between normal and bare turns drops any cached runner for the target mode
 * so openSession reloads the latest on-disk history with the right store view. */
export async function openWorkflowTurnSession({ workflowRunners, session, sessionId, bare, createRunner, sessionStore, systemPrompt, createTools }) {
	const runnerKey = bare ? `bare:${sessionId}` : sessionId;
	const switched = Boolean(session.modelSession) && Boolean(session.modelBare) !== bare;
	if (switched) workflowRunners.delete(runnerKey);
	let workflowRunner = workflowRunners.get(runnerKey);
	if (!workflowRunner) {
		workflowRunner = createRunner({
			tools: bare ? [] : createTools(),
			systemPrompt: bare ? HOST_TURN_PROMPT : systemPrompt,
			sessionStore: bare ? withoutToolCalls(sessionStore) : sessionStore,
		});
		workflowRunners.set(runnerKey, workflowRunner);
	}
	if (!session.modelSession || switched) {
		session.modelSession = await workflowRunner.openSession(sessionId, { surface: "workflow" });
		session.modelBare = bare;
	}
	return session.modelSession;
}
