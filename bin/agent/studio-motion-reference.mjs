// The Studio animation-mode system prompt: the animation-mode prompt (studio-prompt.mjs) as the motion tool's engine
// reads it (studio-prompt-lowvis.mjs).

/**
 * The Studio animation-mode system prompt (studio-prompt-lowvis.mjs): the rules and procedure without the old motion
 * guidance, then the motion tool's paragraph when motion is true (the session has the motion tool) or the sentence that
 * body motion is not available; background false: the motion tool waits for its motion (a task), so the paragraph
 * leaves what only a "started" answer has.
 */
export async function studioSystemPrompt({ motion = false, background = true } = {}) {
	const { STUDIO_SYSTEM_PROMPT } = await import("./studio-prompt.mjs");
	return (await import("./studio-prompt-lowvis.mjs")).lowvisStudioPrompt(STUDIO_SYSTEM_PROMPT, { motion, background });
}
