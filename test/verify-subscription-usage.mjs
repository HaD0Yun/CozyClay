#!/usr/bin/env node
// Subscription usage (bin/agent/subscription-usage.mjs): what ChatGPT's x-codex-* headers and the official Claude Code
// binary's rate_limit_event say is kept per provider in a private file, and GET /agent/usage answers it. Nothing is
// fetched for it, and nothing in the file is a credential.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { normalizeContext } from "@earendil-works/pi-ai";
import { recordClaudeRateLimit, recordCodexUsage, subscriptionUsage } from "../bin/agent/subscription-usage.mjs";
import { createSubscriptionStream } from "../bin/agent/anthropic-subscription-stream.mjs";

const scratch = mkdtempSync(join(tmpdir(), "cozyclay-usage-"));
const env = { COZYCLAY_CONFIG_DIR: scratch };
const now = Date.parse("2026-12-04T10:00:00Z");
const file = join(scratch, "subscription-usage.json");
const byProvider = () => Object.fromEntries(subscriptionUsage({ env }).map((u) => [u.provider, u]));

try {
	// --- nothing reported yet, or a file that is not ours ---
	assert.deepEqual(subscriptionUsage({ env }), []);
	writeFileSync(file, "not json");
	assert.deepEqual(subscriptionUsage({ env }), []);
	rmSync(file);
	console.log("PASS no report: an empty list");

	// --- ChatGPT: the primary (5-hour) and secondary (weekly) windows of one Codex answer ---
	recordCodexUsage(new Headers({
		"X-Codex-Plan-Type": "plus",
		"x-codex-primary-used-percent": "42.25", "x-codex-primary-window-minutes": "300", "x-codex-primary-reset-after-seconds": "1800",
		"x-codex-secondary-used-percent": "100", "x-codex-secondary-window-minutes": "10080", "x-codex-secondary-reset-at": String(now / 1000 + 86400),
		authorization: "Bearer should-not-be-kept",
	}), { now, env });
	assert.deepEqual(byProvider()["openai-codex"], {
		provider: "openai-codex", plan: "plus", status: "limited", updatedAt: "2026-12-04T10:00:00.000Z",
		windows: [
			{ window: "5h", usedPercent: 42.3, resetAt: "2026-12-04T10:30:00.000Z", status: "ok" },
			{ window: "week", usedPercent: 100, resetAt: "2026-12-05T10:00:00.000Z", status: "limited" },
		],
	});
	assert.equal(statSync(file).mode & 0o777, 0o600, "the file is private");
	assert.doesNotMatch(readFileSync(file, "utf8"), /Bearer|should-not-be-kept/, "nothing but usage is kept");
	// An answer without usage headers (another endpoint, an error) leaves the last report.
	recordCodexUsage({ "content-type": "text/event-stream" }, { now: now + 1, env });
	assert.equal(byProvider()["openai-codex"].updatedAt, "2026-12-04T10:00:00.000Z");
	console.log("PASS ChatGPT: x-codex-* headers become the 5-hour and weekly windows");

	// --- Claude: each rate_limit_event says one window; utilization is a fraction ---
	recordClaudeRateLimit({ status: "allowed_warning", rateLimitType: "five_hour", utilization: 0.83, resetsAt: now / 1000 + 3600 }, { now, env });
	recordClaudeRateLimit({ status: "rejected", rateLimitType: "seven_day", resetsAt: now / 1000 + 7200 }, { now: now + 1000, env });
	let claude = byProvider()["anthropic-subscription"];
	assert.equal(claude.status, "limited");
	assert.deepEqual(claude.windows, [
		{ window: "5h", usedPercent: 83, resetAt: "2026-12-04T11:00:00.000Z", status: "warning" },
		{ window: "week", usedPercent: null, resetAt: "2026-12-04T12:00:00.000Z", status: "limited" },
	]);
	// A plan-wide "allowed" again clears the limited window; a later report of the same window replaces it.
	recordClaudeRateLimit({ status: "allowed" }, { now: now + 2000, env });
	recordClaudeRateLimit({ status: "allowed", rateLimitType: "five_hour", utilization: 0.1 }, { now: now + 3000, env });
	claude = byProvider()["anthropic-subscription"];
	assert.equal(claude.status, "ok");
	assert.deepEqual(claude.windows.map((w) => [w.window, w.usedPercent, w.status]), [["week", null, "ok"], ["5h", 10, "ok"]]);
	// A limit on one window stands while another window reports "allowed": the plan stays limited.
	recordClaudeRateLimit({ status: "rejected", rateLimitType: "seven_day_opus", resetsAt: now / 1000 + 7200 }, { now: now + 2500, env });
	recordClaudeRateLimit({ status: "allowed", rateLimitType: "five_hour", utilization: 0.1 }, { now: now + 3000, env });
	claude = byProvider()["anthropic-subscription"];
	assert.equal(claude.status, "limited", "an allowed five_hour leaves the week-opus limit standing");
	recordClaudeRateLimit({ status: "allowed" }, { now: now + 3000, env });
	assert.equal(byProvider()["anthropic-subscription"].status, "ok", "a plan-wide allowed clears it");
	recordClaudeRateLimit({ status: "nonsense" }, { now: now + 4000, env });
	recordClaudeRateLimit(null, { now: now + 4000, env });
	assert.equal(byProvider()["anthropic-subscription"].updatedAt, new Date(now + 3000).toISOString(), "an event it cannot read changes nothing");
	assert.ok(byProvider()["openai-codex"], "one provider's report leaves the other's");
	console.log("PASS Claude: rate_limit_event windows, warning and limit, cleared by a plan-wide allowed");

	// --- the Claude lane passes every rate_limit_event on, and a failing report never fails the turn ---
	const seen = [];
	const turn = [
		{ type: "rate_limit_event", rate_limit_info: { status: "allowed_warning", rateLimitType: "five_hour", utilization: 0.9 } },
		{ type: "result", subtype: "success", result: "Hi", stop_reason: "end_turn", usage: { input_tokens: 1, output_tokens: 1 } },
	];
	const sdk = { query: () => ({ interrupt: async () => {}, close: () => {}, [Symbol.asyncIterator]: async function* () { yield* turn; } }), tool: () => ({}), createSdkMcpServer: (c) => c };
	const model = { id: "claude-fable-5", api: "anthropic-messages", provider: "anthropic-subscription", reasoning: false, input: ["text"], cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 }, contextWindow: 1000, maxTokens: 100 };
	const context = normalizeContext({ systemPrompt: "", messages: [{ role: "user", content: "hi", timestamp: 1 }], tools: [] });
	for (const onRateLimit of [(info) => seen.push(info), () => { throw new Error("disk full"); }]) {
		const stream = createSubscriptionStream({ loadSdk: async () => sdk, resolveExecutable: () => "/fake/claude", env: {}, onRateLimit });
		const events = [];
		for await (const event of await stream(model, context, { apiKey: "token" })) events.push(event);
		assert.equal(events.at(-1).type, "done");
	}
	assert.deepEqual(seen, [turn[0].rate_limit_info]);
	console.log("PASS the Claude lane hands each rate_limit_event to the usage report");
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
