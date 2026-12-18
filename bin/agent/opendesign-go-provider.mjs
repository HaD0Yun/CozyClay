// OpenDesign Go: hosted OpenAI-compatible model gateway (https://go.open-design.ai/).
// Authenticates with an API key (OPENDESIGN_GO_API_KEY or stored in providers.json), ships a default
// chat-model catalog for offline listing, and refreshes live models from GET /v1/models on demand.
import { cleanBase, fetchModelList } from "./cliproxy-provider.mjs";

export const OPENDESIGN_GO_ID = "opendesign-go";
const DEFAULT_BASE = "https://amr-link.open-design.ai";
const BASE_ENV = "OPENDESIGN_GO_BASE_URL";
const KEY_ENV = "OPENDESIGN_GO_API_KEY";
const DOCS_URL = "https://go.open-design.ai/";

const v1 = (base) => `${base}/v1`;

const DEFAULT_MODELS = [
	{ id: "deepseek-v4.1-flash", contextWindow: 1048000, maxTokens: 128000 },
	{ id: "claude-haiku-5.5", contextWindow: 1000000, maxTokens: 128000 },
	{ id: "gpt-6-luna", contextWindow: 1050000, maxTokens: 128000 },
	{ id: "glm-5.3-flash", contextWindow: 1048000, maxTokens: 32000 },
	{ id: "kimi-k2.7-code", contextWindow: 262000, maxTokens: 32000 },
	{ id: "mimo-v2.6-flash", contextWindow: 1048000, maxTokens: 32000 },
	{ id: "mimo-v2.6-pro", contextWindow: 1048000, maxTokens: 32000 },
	{ id: "minimax-m3.1-flash", contextWindow: 1000000, maxTokens: 32000 },
];

function resolvedBase({ baseUrl, env = process.env } = {}) {
	const fromEnv = typeof env?.[BASE_ENV] === "string" ? env[BASE_ENV].trim() : "";
	return v1(cleanBase(baseUrl || fromEnv || DEFAULT_BASE));
}

function goModel({ id, baseUrl, input = ["text", "image"], contextWindow = 128000, maxTokens = 32000 }) {
	return {
		id,
		name: id,
		type: "chat",
		api: "openai-completions",
		provider: OPENDESIGN_GO_ID,
		baseUrl,
		reasoning: false,
		input,
		cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
		contextWindow,
		maxTokens,
		compat: { supportsStore: false, supportsDeveloperRole: false, supportsReasoningEffort: false, supportsStrictMode: false, maxTokensField: "max_tokens" },
	};
}

function mapLiveEntry(entry, baseUrl) {
	const id = typeof entry === "string" ? entry : entry?.id;
	if (typeof id !== "string" || !id) return null;
	const outputs = entry?.architecture?.output_modalities;
	if (Array.isArray(outputs) && !outputs.includes("text")) return null;
	const inputs = entry?.architecture?.input_modalities;
	const input = Array.isArray(inputs)
		? inputs.filter((modality) => modality === "text" || modality === "image")
		: ["text", "image"];
	const contextWindow = Number(entry?.metadata?.context_limit) || 128000;
	const maxTokens = Number(entry?.metadata?.output_budget) || 32000;
	return goModel({ id, baseUrl, input: input.length ? input : ["text"], contextWindow, maxTokens });
}

function goAuth() {
	return {
		name: "OpenDesign Go API key",
		login: async (interaction) => {
			interaction.signal.throwIfAborted();
			interaction.notify?.({ type: "info", message: "Create an API key at", links: [{ label: "OpenDesign Go", url: DOCS_URL }] });
			const key = String(await interaction.prompt({ type: "secret", message: "OpenDesign Go API key" })).trim();
			interaction.signal.throwIfAborted();
			if (!key) throw new Error("An OpenDesign Go API key is required.");
			return { type: "api_key", key };
		},
		resolve: async ({ ctx, credential, signal }) => {
			signal.throwIfAborted();
			if (credential?.key) return { auth: { apiKey: credential.key }, source: "stored credential" };
			const key = await ctx.env(KEY_ENV);
			return key ? { auth: { apiKey: key }, source: KEY_ENV } : undefined;
		},
	};
}

export async function opendesignGoProvider({ baseUrl, env = process.env } = {}) {
	const base = resolvedBase({ baseUrl, env });
	const [{ createProvider }, completionsApi] = await Promise.all([
		import("@earendil-works/pi-ai"),
		import("@earendil-works/pi-ai/api/openai-completions"),
	]);
	return createProvider({
		id: OPENDESIGN_GO_ID,
		name: "OpenDesign Go",
		baseUrl: base,
		auth: { apiKey: goAuth() },
		models: DEFAULT_MODELS.map((entry) => goModel({ ...entry, baseUrl: base })),
		api: { "openai-completions": completionsApi },
		fetchModels: async ({ credential, ctx, signal }) => {
			const key = credential?.key || (await ctx?.env?.(KEY_ENV));
			if (!key) return DEFAULT_MODELS.map((entry) => goModel({ ...entry, baseUrl: base }));
			const data = await fetchModelList(base, key, "OpenDesign Go", signal);
			return data.map((entry) => mapLiveEntry(entry, base)).filter(Boolean);
		},
	});
}

/** Re-reads OpenDesign Go's /v1/models into the registry; the reason it failed, or null. */
export async function refreshOpenDesignGo(models) {
	if (typeof models?.refresh !== "function") return null;
	const { errors } = await models.refresh({ providers: [OPENDESIGN_GO_ID] });
	return errors.get(OPENDESIGN_GO_ID)?.message ?? null;
}
