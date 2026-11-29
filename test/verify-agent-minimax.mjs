#!/usr/bin/env node
// Both MiniMax endpoints (global and China) are curated agent providers: each
// takes its key from the environment or the key file, and MiniMax-M3.1-Flash
// reaches the /agent/models catalogue with the thinking levels its data declares.
import assert from "node:assert/strict";

const { providerStatus, createModels, listAgentModels } = await import(new URL("../bin/agent/providers.mjs", import.meta.url).href);

const auth = { readStored: () => undefined };
const noKeys = { readKeys: () => ({}) };
const env = { MINIMAX_API_KEY: "test-minimax-key", MINIMAX_CN_API_KEY: "test-minimax-cn-key" };

const signedIn = providerStatus({ auth, keys: noKeys, env });
for (const [id, label] of [["minimax", "MiniMax"], ["minimax-cn", "MiniMax (China)"]]) {
	const entry = signedIn.find((row) => row.id === id);
	assert.ok(entry, `${id} is a provider`);
	assert.equal(entry.label, label, `${id} label`);
	assert.equal(entry.signedIn, true, `${id} is signed in from its environment key`);
	assert.equal(entry.authSource, "env", `${id} reads its key from the environment`);
}

const signedOut = providerStatus({ auth, keys: noKeys, env: {} });
for (const id of ["minimax", "minimax-cn"]) {
	assert.equal(signedOut.find((row) => row.id === id)?.signedIn, false, `${id} is signed out without a key`);
}

const fromFile = providerStatus({ auth, keys: { readKeys: () => ({ minimax: "test-file-key" }) }, env: {} });
assert.equal(fromFile.find((row) => row.id === "minimax")?.authSource, "file", "minimax reads its key from the key file");

const models = await createModels({ auth, keys: noKeys, env });
const listed = await listAgentModels({ models, auth, keys: noKeys, env });

const global = listed.providers.find((provider) => provider.id === "minimax");
assert.ok(global, "minimax is in the model catalogue");
const flash = global.models.find((model) => model.id === "MiniMax-M3.1-Flash");
assert.ok(flash, "minimax lists MiniMax-M3.1-Flash");
assert.equal(flash.key, "minimax/MiniMax-M3.1-Flash", "MiniMax-M3.1-Flash catalogue key");
assert.deepEqual(flash.efforts, ["low", "medium", "high", "xhigh", "max"], "MiniMax-M3.1-Flash thinking levels");
assert.equal(flash.defaultEffort, "medium", "MiniMax-M3.1-Flash default thinking level");
assert.ok(global.models.some((model) => model.id === "MiniMax-M3"), "minimax still lists MiniMax-M3");

const china = listed.providers.find((provider) => provider.id === "minimax-cn");
assert.ok(china, "minimax-cn is in the model catalogue");
assert.ok(china.models.some((model) => model.id === "MiniMax-M3.1-Flash"), "minimax-cn lists MiniMax-M3.1-Flash");

const globalModel = models.getModel("minimax", "MiniMax-M3.1-Flash");
assert.equal(globalModel.baseUrl, "https://api.minimax.io/anthropic", "minimax base URL");
assert.equal(globalModel.api, "anthropic-messages", "minimax API");
assert.deepEqual(globalModel.input, ["text", "image"], "MiniMax-M3.1-Flash input kinds");

const chinaModel = models.getModel("minimax-cn", "MiniMax-M3.1-Flash");
assert.equal(chinaModel.baseUrl, "https://api.minimaxi.com/anthropic", "minimax-cn base URL");

console.log("MiniMax provider checks PASS");
