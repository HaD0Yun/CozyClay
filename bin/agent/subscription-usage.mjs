// Subscription usage as each provider's own official channel last reported it. Nothing is fetched for it: ChatGPT
// sends x-codex-* headers with every Codex answer (providers.mjs observes them), and the official Claude Code binary
// emits a rate_limit_event during a Claude subscription turn (anthropic-subscription-stream.mjs). The last report of each
// provider is kept in subscription-usage.json beside auth.json, mode 0600, so a host can show it before the next turn.
// It holds percentages, reset times and the plan name: no token, no account id. Gemini's antigravity-acp reports none.
// GET /agent/usage answers it (provider-routes.mjs).
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { writeSecureJson } from "./secure-file.mjs";

const usageFile = (env) => join(env.COZYCLAY_CONFIG_DIR || join(env.XDG_CONFIG_HOME || join(homedir(), ".config"), "cozyclay"), "subscription-usage.json");
const number = (value) => (value === undefined || value === null || value === "" ? undefined : Number.isFinite(Number(value)) ? Number(value) : undefined);
const percent = (value) => (Number.isFinite(value) ? Math.min(100, Math.max(0, Math.round(value * 10) / 10)) : null);
const iso = (ms) => (Number.isFinite(ms) && ms > 0 ? new Date(ms).toISOString() : null);
const STATUS = { allowed: "ok", allowed_warning: "warning", rejected: "limited" };
const STATUSES = new Set(Object.values(STATUS));
// Claude Code's rate-limit kinds, as the window names a host shows.
const CLAUDE_WINDOW = { five_hour: "5h", seven_day: "week", seven_day_opus: "week-opus", seven_day_sonnet: "week-sonnet", seven_day_overage_included: "week", overage: "overage" };
const windowName = (minutes) => (minutes === 300 ? "5h" : minutes === 10080 ? "week" : Number.isFinite(minutes) ? `${minutes}m` : "window");

function readAll(env) {
	try {
		const value = JSON.parse(readFileSync(usageFile(env), "utf8"));
		return value && typeof value === "object" && !Array.isArray(value) ? value : {};
	} catch {
		return {};
	}
}
// A report that cannot be written is lost; it never fails the answer it came with.
function keep(provider, entry, env) {
	try { writeSecureJson(usageFile(env), { ...readAll(env), [provider]: entry }); } catch { /* the next report tries again */ }
}

function codexWindow(headers, which, now) {
	const used = number(headers[`x-codex-${which}-used-percent`]);
	const minutes = number(headers[`x-codex-${which}-window-minutes`]);
	if (used === undefined && minutes === undefined) return null;
	const at = number(headers[`x-codex-${which}-reset-at`]), after = number(headers[`x-codex-${which}-reset-after-seconds`]);
	const resetAt = at !== undefined ? iso(at * 1000) : after !== undefined ? iso(now + after * 1000) : null;
	const usedPercent = percent(used);
	return { window: windowName(minutes), usedPercent, resetAt, status: usedPercent !== null && usedPercent >= 100 ? "limited" : "ok" };
}

/** ChatGPT: the x-codex-* headers of one Codex response (a plain object or a Headers). */
export function recordCodexUsage(headersLike, { now = Date.now(), env = process.env } = {}) {
	const entries = typeof headersLike?.entries === "function" ? [...headersLike.entries()] : Object.entries(headersLike ?? {});
	const headers = Object.fromEntries(entries.map(([name, value]) => [String(name).toLowerCase(), value]));
	const windows = [codexWindow(headers, "primary", now), codexWindow(headers, "secondary", now)].filter(Boolean);
	if (!windows.length) return;
	const plan = typeof headers["x-codex-plan-type"] === "string" && headers["x-codex-plan-type"] ? headers["x-codex-plan-type"].slice(0, 40) : null;
	keep("openai-codex", { plan, status: windows.some((w) => w.status === "limited") ? "limited" : "ok", windows, updatedAt: iso(now) }, env);
}

/** Claude: one rate_limit_event's rate_limit_info from the Claude Agent SDK (utilization is a fraction, 0 to 1). */
export function recordClaudeRateLimit(info, { now = Date.now(), env = process.env } = {}) {
	const status = STATUS[info?.status];
	if (!status) return;
	const name = CLAUDE_WINDOW[info.rateLimitType] ?? null;
	const before = readAll(env)["anthropic-subscription"];
	// An event that names no window says the plan as a whole: "allowed" again clears what an earlier one limited.
	const windows = (Array.isArray(before?.windows) ? before.windows : []).filter((w) => w && w.window !== name).map((w) => (!name && status === "ok" ? { ...w, status } : w));
	if (name) windows.push({ window: name, usedPercent: Number.isFinite(info.utilization) ? percent(info.utilization * 100) : null, resetAt: Number.isFinite(info.resetsAt) ? iso(info.resetsAt * 1000) : null, status });
	// The plan's status is the worst of its windows: an "allowed" for one window leaves another one's limit standing.
	const RANK = { ok: 0, warning: 1, limited: 2 };
	const worst = windows.length ? windows.reduce((a, w) => (RANK[w.status] > RANK[a] ? w.status : a), "ok") : status;
	keep("anthropic-subscription", { plan: null, status: worst, windows, updatedAt: iso(now) }, env);
}

const cleanWindow = (w) => (w && typeof w === "object" && typeof w.window === "string" ? {
	window: w.window.slice(0, 24),
	usedPercent: Number.isFinite(w.usedPercent) ? percent(w.usedPercent) : null,
	resetAt: typeof w.resetAt === "string" && !Number.isNaN(Date.parse(w.resetAt)) ? w.resetAt : null,
	status: STATUSES.has(w.status) ? w.status : "ok",
} : null);

/** Every provider's last report: [{ provider, plan, status, windows: [{ window, usedPercent, resetAt, status }], updatedAt }]. */
export function subscriptionUsage({ env = process.env } = {}) {
	return Object.entries(readAll(env)).filter(([, e]) => e && typeof e === "object").map(([provider, e]) => ({
		provider,
		plan: typeof e.plan === "string" ? e.plan : null,
		status: STATUSES.has(e.status) ? e.status : "ok",
		windows: (Array.isArray(e.windows) ? e.windows : []).map(cleanWindow).filter(Boolean),
		updatedAt: typeof e.updatedAt === "string" ? e.updatedAt : null,
	}));
}
