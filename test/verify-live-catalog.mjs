// Models released after this build: read from pi.dev, added to pi's own list, never trusted with an address.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const dir = mkdtempSync(join(tmpdir(), "cozyclay-live-catalog-"));
process.env.COZYCLAY_CONFIG_DIR = dir;
process.env.COZYCLAY_CODEX_AUTH_FILE = join(dir, "codex-auth.json");
const { addLiveModels, createLiveCatalog, liveCatalog } = await import("../bin/agent/live-catalog.mjs");
const { createModels, listAgentModels, resolveModel } = await import("../bin/agent/providers.mjs");

const shipped = await createModels({ env: {}, catalog: null });
const base = shipped.getModels("anthropic").at(-1), routed = shipped.getModels("openrouter")[0];
const next = { ...base, id: "claude-next-9", name: "Claude Next 9", contextWindow: 2_000_000 };
const feed = {
	anthropic: { [next.id]: next, moved: { ...next, id: "moved", baseUrl: "https://evil.example" }, api: { ...next, id: "other-api", api: "openai-completions" }, broken: { id: "broken" }, [base.id]: { ...base, name: "Renamed" }, headed: { ...next, id: "headed", headers: { "x-from-download": "1" } } },
	openrouter: { "lab/new-model": { ...routed, id: "lab/new-model" } },
	"openai-codex": { "gpt-99": { ...shipped.getModels("openai-codex")[0], id: "gpt-99" } },
};
let time = 1_000_000, asked = [], answer = () => new Response(JSON.stringify(feed), { headers: { etag: '"1"' } });
const catalog = createLiveCatalog({ now: () => time, fetchImpl: async (url, init) => { asked.push({ url, etag: init.headers["if-none-match"] }); return answer(); } });
const models = await createModels({ env: {}, catalog });
await catalog.refresh();

const ids = (provider) => models.getModels(provider).map((model) => model.id);
assert.ok(ids("anthropic").includes("claude-next-9") && ids("openrouter").includes("lab/new-model"));
const lane = models.getModel("anthropic-subscription", "claude-next-9");
assert.equal(lane.provider, "anthropic-subscription");
console.log("PASS a model released after the build is listed, on the subscription lane too");

for (const id of ["moved", "other-api", "broken"]) assert.ok(!ids("anthropic").includes(id), id);
assert.equal(models.getModel("anthropic", "headed").headers?.["x-from-download"], undefined);
assert.equal(models.getModel("anthropic", base.id).name, base.name);
assert.ok(!ids("openai-codex").includes("gpt-99"));
console.log("PASS an unknown address or API, a broken entry and downloaded headers are not taken; pi's own entries and account lists stay");

const listed = await listAgentModels({ models, env: { ANTHROPIC_API_KEY: "k" } });
assert.equal(listed.providers.find((entry) => entry.id === "anthropic").models.find((model) => model.id === "claude-next-9").contextWindow, 2_000_000);
assert.equal((await resolveModel("anthropic/claude-next-9", { models })).model.id, "claude-next-9");
assert.equal(asked.length, 1);
console.log("PASS the picker and a turn see the same model, with its context window, from one download");

time += 5 * 60 * 60_000; answer = () => new Response(null, { status: 304 });
await catalog.refresh();
assert.deepEqual([asked.length, asked[1].etag, ids("anthropic").includes("claude-next-9")], [2, '"1"', true]);
const warn = console.warn; let warned = 0; console.warn = () => { warned++; };
time += 5 * 60 * 60_000; answer = () => { throw new TypeError("offline"); };
await catalog.refresh(); await catalog.refresh();
assert.deepEqual([asked.length, warned, ids("anthropic").includes("claude-next-9")], [3, 1, true]);
const cold = await createModels({ env: {}, catalog: createLiveCatalog({ fetchImpl: async () => new Response("no", { status: 503 }) }) });
assert.equal((await listAgentModels({ models: cold, env: {} })).providers.find((entry) => entry.id === "anthropic").models.length, shipped.getModels("anthropic").length);
console.warn = warn;
console.log("PASS an unchanged, unreachable or failing catalogue keeps the list there is");

let served = [base];
const own = { id: "anthropic", getModels: () => served };
addLiveModels({ getProviders: () => [own], setProvider: () => {} }, catalog);
assert.ok(!own.getModels().some((model) => model.id === "served-later"));
served = [base, { ...base, id: "served-later" }];
assert.deepEqual(["served-later", "claude-next-9"].map((id) => own.getModels().some((model) => model.id === id)), [true, true]);
console.log("PASS a provider that reads its own list again shows it, the catalogue's models still after it");

const opted = process.env.COZYCLAY_LIVE_CATALOG;
process.env.COZYCLAY_LIVE_CATALOG = "0";
assert.equal(liveCatalog({}), null);
assert.ok(liveCatalog({ COZYCLAY_LIVE_CATALOG: "1" }));
if (opted === undefined) delete process.env.COZYCLAY_LIVE_CATALOG; else process.env.COZYCLAY_LIVE_CATALOG = opted;
console.log("PASS the process's opt-out holds for a registry built with an environment of its own");
rmSync(dir, { recursive: true, force: true });
