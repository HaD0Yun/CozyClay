// #1423: a ChatGPT sign-in that can no longer be refreshed, found at page open. Listing the models is what tries the
// refresh (pi's getAuth); before, its refusal was swallowed there, /oauth/status still said signed in, the panel went
// ready and the composer stayed shut with no "Sign in with ChatGPT" card. Now:
// 1. a refused refresh while listing marks the sign-in expired: status says signed out with failure "expired";
// 2. a token endpoint that does not answer (offline) leaves the sign-in alone: a later try can work;
// 3. the panel reads the model list before the status, at open and on refresh, so it sees the expired state.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const rootDir = mkdtempSync(join(tmpdir(), "cozyclay-codex-expired-"));
process.env.COZYCLAY_CONFIG_DIR = join(rootDir, "config");
process.env.COZYCLAY_CODEX_AUTH_FILE = join(rootDir, "config", "codex-auth.json");

const [auth, keys, providers] = await Promise.all([import("../bin/codex-auth.mjs"), import("../bin/agent/provider-keys.mjs"), import("../bin/agent/providers.mjs")]);

let failures = 0;
const check = async (name, fn) => {
	try { await fn(); console.log(`PASS ${name}`); } catch (error) { failures += 1; console.log(`FAIL ${name} — ${error.stack || error.message}`); }
};
const realFetch = globalThis.fetch;
/** The ChatGPT token endpoint answers with `answer` (a Response) or, when it is null, never connects. */
const tokenEndpoint = (answer) => {
	let calls = 0;
	globalThis.fetch = async (input, init) => {
		const url = String(input?.url ?? input);
		if (!url.startsWith("https://auth.openai.com/")) return realFetch(input, init);
		calls += 1;
		if (!answer) throw new TypeError("fetch failed");
		return answer();
	};
	return () => calls;
};
const storeExpiredSignIn = () => auth.writeStored({ access_token: "old-access", refresh_token: "old-refresh", expires_at: Date.now() - 60_000 });
const codexRow = (listing) => listing.providers.find((provider) => provider.id === "openai-codex");

await check("a refused refresh while listing the models makes /oauth/status say signed out, expired", async () => {
	storeExpiredSignIn();
	assert.equal(auth.status().signedIn, true, "before the listing the stored sign-in reads as signed in");
	const calls = tokenEndpoint(() => new Response(JSON.stringify({ error: "invalid_grant" }), { status: 400, headers: { "content-type": "application/json" } }));
	try {
		const listing = await providers.listAgentModels({ auth, keys, env: {} });
		assert.ok(calls() >= 1, "the listing tried the refresh");
		assert.equal(codexRow(listing).signedIn, false);
		const status = auth.status();
		assert.equal(status.signedIn, false);
		assert.equal(status.failure, "expired");
	} finally { globalThis.fetch = realFetch; }
	storeExpiredSignIn();
	assert.equal(auth.status().signedIn, true, "a new sign-in (new tokens written) clears it");
});

await check("a token endpoint that never answers leaves the sign-in as it was", async () => {
	storeExpiredSignIn();
	tokenEndpoint(null);
	try {
		await providers.listAgentModels({ auth, keys, env: {} });
		assert.equal(auth.status().signedIn, true);
		assert.equal(auth.status().failure, undefined);
	} finally { globalThis.fetch = realFetch; }
});

await check("the panel reads the model list before the status, at open and on refresh", () => {
	const source = readFileSync(new URL("../src/workflow/AgentPanel.jsx", import.meta.url), "utf8");
	const open = source.match(/const \[advertised\] = await Promise\.allSettled\(\[transport\.models\(\)\]\), \[status\] = await Promise\.allSettled\(\[transport\.status\(\)\]\);/);
	assert.ok(open, "at open the status is read after the list");
	const refresh = source.slice(source.indexOf("const refreshProviderState = useCallback"), source.indexOf("}, [applyModelList, readAccount, transport]);"));
	assert.ok(refresh.indexOf("transport.models()") !== -1 && refresh.indexOf("transport.models()") < refresh.indexOf("await readAccount()"), "on refresh the list comes first");
});

if (failures) { console.log(`verify-codex-expired-at-open: ${failures} failed`); process.exit(1); }
console.log("verify-codex-expired-at-open: all checks passed");
