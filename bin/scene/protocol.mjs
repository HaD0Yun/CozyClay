// Keep the editor's internal scene messages wire-compatible. Empty control
// arguments are equivalent to omitted arguments, while populated arguments
// and other fields pass through unchanged.
export function compactControlSteps(steps) {
	if (!Array.isArray(steps)) return steps;
	return steps.map(step => {
		if (!step || typeof step !== "object" || Array.isArray(step)) return step;
		const { action, args } = step;
		return args && typeof args === "object" && !Array.isArray(args) && Object.keys(args).length
			? { action, args }
			: { action };
	});
}

// Message consumed by livePreview over SSE. Preserve the existing flat
// message shape and any future fields. Only remove the HTTP-only scene scope
// and compact empty control arguments.
export function compactSceneMessage(query = {}) {
	const { scope: _scope, ...message } = query;
	if (message.steps !== undefined) message.steps = compactControlSteps(message.steps);
	return message;
}

// Message sent from the CLI/MCP adapter to the preview. Keep all validated
// query fields and apply the same empty-control-argument compaction.
export function compactSceneQuery(query = {}) {
	const { scope, ...message } = query;
	return { ...(scope !== undefined ? { scope } : {}), ...compactSceneMessage(message) };
}
