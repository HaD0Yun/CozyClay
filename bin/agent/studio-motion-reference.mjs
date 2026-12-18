// A turn may edit the set while the writer runs. A task waits in the motion
// call itself and must never be asked to fetch an intermediate result.
export async function studioSystemPrompt({ motion = false, background = true } = {}) {
	const { lowvisStudioPrompt } = await import("./studio-prompt-lowvis.mjs");
	return lowvisStudioPrompt({ motion, background });
}
