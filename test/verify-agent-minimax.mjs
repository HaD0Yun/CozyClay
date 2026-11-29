// MiniMax global and China endpoints are curated agent providers: a key from
// the environment or the key file signs them in, and MiniMax-M3.1-Flash is in
// the catalogue with its thinking levels. No network: auth and keys are fakes.
import assert from "node:assert/strict";

const { providerStatus, createModels, listAgentModels } = await import(new URL("../bin/agent/providers.mjs", import.meta.url));

const noOauth = { readStored: () => undefined };
const keysFrom = (stored) => ({ readKeys: () => stored });
const env = { MINIMAX_API_KEY: "test-minimax-key", MINIMAX_CN_API_KEY: "test-minimax-cn-key" };

const rowOf = (rows, id) => {
	const row = rows.find((entry) => entry.id === id);
	assert.ok(row, `providerStatus lists ${id}`);
	return row;
};

{
	const rows = providerStatus({ auth: noOauth, keys: keysFrom({}), env });
	const global = rowOf(rows, "minimax");
	const china = rowOf(rows, "minimax-cn");
	assert.equal(global.label, "MiniMax", "env keys: global label");
	assert.equal(china.label, "MiniMax (China)", "env keys: China label");
	for (const row of [global, china]) {
		assert.equal(row.signedIn, true, `env keys: ${row.id} signed in`);
		assert.equal(row.authSource, "env", `env keys: ${row.id} auth source`);
	}
}

{
	const rows = providerStatus({ auth: noOauth, keys: keysFrom({}), env: {} });
	assert.equal(rowOf(rows, "minimax").signedIn, false, "no keys: minimax signed out");
	assert.equal(rowOf(rows, "minimax-cn").signedIn, false, "no keys: minimax-cn signed out");
}

{
	const rows = providerStatus({ auth: noOauth, keys: keysFrom({ minimax: "test-file-key" }), env: {} });
	assert.equal(rowOf(rows, "minimax").authSource, "file", "key file: minimax auth source");
}

const options = { auth: noOauth, keys: keysFrom({}), env };
const models = await createModels(options);
const catalogue = await listAgentModels({ ...options, models });
const providerOf = (id) => {
	const provider = catalogue.providers.find((entry) => entry.id === id);
	assert.ok(provider, `catalogue lists provider ${id}`);
	return provider;
};

{
	const listed = providerOf("minimax").models;
	const flash = listed.find((model) => model.id === "MiniMax-M3.1-Flash");
	assert.ok(flash, "catalogue: minimax lists MiniMax-M3.1-Flash");
	assert.equal(flash.key, "minimax/MiniMax-M3.1-Flash", "catalogue: flash key");
	assert.deepEqual(flash.efforts, ["low", "medium", "high", "xhigh", "max"], "catalogue: flash efforts");
	assert.equal(flash.defaultEffort, "medium", "catalogue: flash default effort");
	assert.ok(listed.some((model) => model.id === "MiniMax-M3"), "catalogue: minimax still lists MiniMax-M3");
	assert.ok(providerOf("minimax-cn").models.some((model) => model.id === "MiniMax-M3.1-Flash"), "catalogue: minimax-cn lists MiniMax-M3.1-Flash");
}

{
	const global = models.getModel("minimax", "MiniMax-M3.1-Flash");
	assert.ok(global, "registry: global flash model");
	assert.equal(global.baseUrl, "https://api.minimax.io/anthropic", "registry: global base URL");
	assert.equal(global.api, "anthropic-messages", "registry: global API");
	assert.deepEqual(global.input, ["text", "image"], "registry: global input");
	const china = models.getModel("minimax-cn", "MiniMax-M3.1-Flash");
	assert.ok(china, "registry: China flash model");
	assert.equal(china.baseUrl, "https://api.minimaxi.com/anthropic", "registry: China base URL");
}

console.log("MiniMax provider checks PASS");
