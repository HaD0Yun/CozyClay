import { liveContexts, STUDIO_CONTEXT_PART } from "./studio-context-delta.mjs";
import { BOX_FORM_PARAGRAPH } from "./studio-prompt-lowvis.mjs";

const STUDIO_CONTEXT_PREFIX = "<studio-context>";
const STUDIO_CONTEXT_BLOCK = STUDIO_CONTEXT_PART; // a whole context or the changes since the last one shown (studio-context-delta.mjs)
export const STUDIO_CONTEXT_SUPERSEDED = "<studio-context superseded/>";
const escapeStudioJson = (value) => JSON.stringify(value).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e").replaceAll("&", "\\u0026");
const isStudioContextPart = (part) => part?.type === "text" && typeof part.text === "string" && (part.text.startsWith(STUDIO_CONTEXT_PREFIX) || part.text.startsWith("<studio-context changes since=")); // a whole context or a changes part

function withoutInspectContext(part) {
	if (part?.type !== "text" || typeof part.text !== "string") return part;
	let parsed;
	try { parsed = JSON.parse(part.text); } catch { return part; }
	if (!parsed || typeof parsed !== "object" || Array.isArray(parsed) || !Object.hasOwn(parsed, "context")) return part;
	const { context: _context, ...rest } = parsed;
	return { ...part, text: JSON.stringify(rest) };
}

/** The Studio per-request context diet (#716), applied to the provider view
 * only (the Agent's transformContext): every <studio-context> but the latest is
 * replaced by a superseded marker, every inspect_studio result but the most
 * recent tool result drops its re-embedded `context`, and the latest
 * context's static actionIndex moves to the end of the system prompt. The
 * stored transcript is never touched; edited messages are new objects. */
export function studioContextDiet({ messages, systemPrompt, input }) {
	// A restored session can resume in a different project. Scope the default rules per
	// request, leaving the stored prompt, custom tasks and unknown forms intact.
	const scene = input.context?.scene;
	if (!input.systemPrompt && scene && (scene.form === undefined || scene.form === "human")) {
		systemPrompt = systemPrompt.replace(`\n\n${BOX_FORM_PARAGRAPH}`, "");
	}
	const live = liveContexts(messages, isStudioContextPart); // the newest context, and a changes part's chain back to its whole context
	let latestToolResult = -1;
	messages.forEach((message, index) => { if (message?.role === "toolResult") latestToolResult = index; });
	let actionIndex;
	const edited = messages.map((message, index) => {
		if (message?.role === "toolResult" && message.toolName === "inspect_studio" && index !== latestToolResult && Array.isArray(message.content)) {
			const content = message.content.map(withoutInspectContext);
			return content.some((part, i) => part !== message.content[i]) ? { ...message, content } : message;
		}
		if (message?.role !== "user" || !Array.isArray(message.content) || !message.content.some(isStudioContextPart)) return message;
		const content = message.content.map((part) => {
			if (!isStudioContextPart(part)) return part;
			const block = STUDIO_CONTEXT_BLOCK.exec(part.text);
			if (!live.has(index)) return { ...part, text: block ? STUDIO_CONTEXT_SUPERSEDED + part.text.slice(block[0].length) : STUDIO_CONTEXT_SUPERSEDED };
			if (!block) return part;
			let context;
			try { context = JSON.parse(block[2]); } catch { return part; }
			if (!context || typeof context !== "object" || !Array.isArray(context.actionIndex)) return part;
			({ actionIndex } = context);
			const { actionIndex: _actionIndex, ...rest } = context;
			return { ...part, text: `${STUDIO_CONTEXT_PREFIX.slice(0, -1)}${block[1] ?? ""}>\n${escapeStudioJson(rest)}\n</studio-context>${part.text.slice(block[0].length)}` };
		});
		return { ...message, content };
	});
	return {
		messages: edited,
		// timeoutMs is the sidecar's hub deadline (studio-tools.mjs reads its own copy), nothing a model can use: the block leaves it out.
		systemPrompt: actionIndex ? `${systemPrompt}\n<actions>\n${JSON.stringify(actionIndex.map(({ timeoutMs: _timeoutMs, ...row }) => row))}\n</actions>` : systemPrompt,
	};
}
