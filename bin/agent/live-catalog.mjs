// Models released after this Studio was built. pi ships its catalogue inside the package, so a model that came out
// yesterday needs a new pi and a new Studio; pi.dev serves the same catalogue as it grows. It is read at most every
// four hours, one request for every provider (it does not say who is signed in where), and only adds to pi's own list.
//
// A turn sends the author's key to its model's baseUrl, so an address, an API or headers are never taken from the
// download: a model is added only when it lives where one of the provider's own models already does.

const CATALOG_URL = "https://pi.dev/api/models";
const FRESH_MS = 4 * 60 * 60_000;
const RETRY_MS = 5 * 60_000;
const TIMEOUT_MS = 4_000;
// the subscription lane runs Anthropic's models under a provider id of its own (anthropic-subscription.mjs)
const LISTED_AS = { "anthropic-subscription": "anthropic" };
// their lists come from the account, the server or the helper binary itself
const OWN_LIST = new Set(["openai-codex", "cliproxy", "openai-compatible", "google-antigravity"]);

const place = (model) => `${model.api} ${model.baseUrl}`;
const positive = (value) => Number.isSafeInteger(value) && value > 0;
const usable = (model) => !!model && typeof model.id === "string" && /^[\w~@.:/-]{1,160}$/.test(model.id) && (model.type ?? "chat") === "chat"
	&& Array.isArray(model.input) && positive(model.contextWindow) && positive(model.maxTokens) && !!model.cost && typeof model.cost === "object";

export function createLiveCatalog({ fetchImpl = (...args) => globalThis.fetch(...args), now = Date.now } = {}) {
	let providers = {}, etag = "", nextAt = 0, pending = null, version = 0;
	async function read() {
		const response = await fetchImpl(CATALOG_URL, { headers: { accept: "application/json", ...(etag ? { "if-none-match": etag } : {}) }, redirect: "error", signal: AbortSignal.timeout(TIMEOUT_MS) });
		if (response.status !== 304) {
			if (!response.ok) throw new Error(`pi.dev answered ${response.status}`);
			const body = await response.json();
			if (!body || typeof body !== "object" || Array.isArray(body)) throw new Error("pi.dev answered no catalogue");
			providers = body; etag = response.headers.get("etag") ?? ""; version++;
		}
		nextAt = now() + FRESH_MS;
	}
	return {
		get version() { return version; },
		models: (id) => Object.values(providers[LISTED_AS[id] ?? id] ?? {}).filter(usable),
		/** Reads the catalogue when the last one is old. Never rejects: without it pi's own list stands. */
		refresh() {
			if (now() < nextAt) return pending ?? Promise.resolve();
			nextAt = now() + RETRY_MS;
			pending = read().catch((error) => { console.warn(`[agent] model catalogue not refreshed: ${error?.message ?? error}`); }).finally(() => { pending = null; });
			return pending;
		},
	};
}

/** The provider with the catalogue's newer models after its own. */
function withLiveModels(provider, catalog) {
	if (OWN_LIST.has(provider.id)) return provider;
	const ownModels = provider.getModels.bind(provider);
	let merged = null, seen = -1, own = null;
	provider.getModels = () => {
		// a provider that reads its list from a server answers a new one after it
		const current = ownModels();
		if (seen === catalog.version && own === current) return merged;
		own = current;
		const known = new Set(own.map((model) => model.id)), places = new Map(own.map((model) => [place(model), model]));
		const added = catalog.models(provider.id).filter((model) => !known.has(model.id) && places.has(place(model))).map((model) => {
			const { headers: _, ...rest } = model, { headers } = places.get(place(model));
			const fallbacks = model.compat?.allowedFallbackModels?.map((fallback) => ({ ...fallback, provider: provider.id }));
			return { ...rest, provider: provider.id, ...(headers ? { headers } : {}), ...(fallbacks ? { compat: { ...model.compat, allowedFallbackModels: fallbacks } } : {}) };
		});
		merged = added.length ? [...own, ...added] : own; seen = catalog.version;
		return merged;
	};
	return provider;
}

// One download for every registry of this process.
const shared = createLiveCatalog();
const catalogs = new WeakMap();

/** The catalogue a registry is built with; COZYCLAY_LIVE_CATALOG=0 keeps to the models pi ships (the tests). */
export const liveCatalog = (env) => ((env.COZYCLAY_LIVE_CATALOG ?? process.env.COZYCLAY_LIVE_CATALOG) === "0" ? null : shared);
export const refreshLiveModels = (models) => catalogs.get(models)?.refresh();

export function addLiveModels(models, catalog) {
	for (const provider of models.getProviders()) models.setProvider(withLiveModels(provider, catalog));
	catalogs.set(models, catalog);
	void catalog.refresh();
	return models;
}
