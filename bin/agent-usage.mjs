// How much coding agents use the scene tools, over MCP and the command line (docs/privacy.md): which kind of tool, how
// often, and why calls fail. Counts only. Never a file, a source, an argument, an answer or an error's text. Most of a
// 4.0 user's work can happen here with no editor page open, so without this they would not be seen at all.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { installationProperties, maySend, sendEvent } from "./telemetry-relay.mjs";

const TOOLS = ["read", "edit", "write", "status", "capture", "control", "export", "guide"];
const REASONS = [
	["retry", /^Expired edit retry|^Retry (?:needs|requires)/],
	["stale", /^Stale scene|newer edit|expired scene receipt|There is a scene here already/i],
	["no_match", /^No edits applied|^Edit \d/],
	["rejected", /^Preview rejected/],
	["offline", /^Scene editor unavailable|^Open |requires host authorization|not running/],
	["busy", /busy|current export|hand drag/i],
	["syntax", /SyntaxError|Unexpected (?!option)|syntax/],
	["refused", /^Step \d/],
	["invalid", /argument|^Expected|^Supply|^Choose|^Unknown scene tool|--/],
];
/** The closed reason of a failed call. The message is read here only to pick it. */
export const failureOf = error => REASONS.find(([, pattern]) => pattern.test(String(error?.message ?? "")))?.[0] ?? "other";

const CLIENTS = [["claude_code", /claude[- ]?code/i], ["claude", /claude/i], ["codex", /codex/i], ["cursor", /cursor/i], ["vscode", /visual studio code|vscode|copilot/i],
	["gemini", /gemini/i], ["antigravity", /antigravity/i], ["windsurf", /windsurf/i], ["cline", /cline|roo/i], ["opencode", /opencode/i], ["zed", /^zed/i]];
/** The agent behind an MCP connection, as one of a closed list. */
export const clientOf = name => name ? CLIENTS.find(([, pattern]) => pattern.test(name))?.[0] ?? "other" : "unknown";

export function countCall(counts, name, { error, result } = {}) {
	const tool = String(name).replace(/^scene_/, "");
	const add = (key, n = 1) => { counts[key] = (counts[key] ?? 0) + n; };
	add("calls");
	add(TOOLS.includes(tool) ? "tool_" + tool : "tool_other");
	if (error) { add("failed"); add("fail_" + failureOf(error)); }
	// Steps that changed nothing are round trips the agent could have saved.
	const steps = Array.isArray(result?.done) ? result.done : [];
	if (steps.length) { add("steps", steps.length); add("steps_unchanged", steps.filter(step => step.changed === false).length); }
	return counts;
}

/** Sends `counts` as one agent:tools_used. Totals are sums over the events; the people are the distinct installations. */
const send = (telemetry, counts, extra, timeoutMs = 5000) => {
	const runtime = telemetry.takeRuntime();
	if (!counts.calls || !maySend(runtime, telemetry.env)) return Promise.resolve(false);
	return sendEvent(runtime, "agent:tools_used", { ...counts, ...extra, ...installationProperties(runtime, telemetry.updateStatus?.()) }, { ...telemetry, timeoutMs });
};

/** An MCP server's calls: the first at once, so a day of use is counted, then what gathered once the agent pauses. */
export function mcpUsage(telemetry, { idleMs = 20_000, maxMs = 600_000 } = {}) {
	let counts = {}, client = "unknown", first = true, since = 0, timer = null;
	const flush = timeoutMs => {
		clearTimeout(timer);
		timer = null;
		const gathered = counts;
		counts = {};
		return send(telemetry, gathered, { surface: "mcp", client }, timeoutMs);
	};
	return {
		client(name) { client = clientOf(name); },
		note(name, outcome) {
			countCall(counts, name, outcome);
			if (first) { first = false; void flush(); return; }
			if (!timer) since = Date.now();
			clearTimeout(timer);
			timer = setTimeout(() => void flush(), Math.min(idleMs, Math.max(0, since + maxMs - Date.now())));
			timer.unref();
		},
		/** The client closed the connection: what is left goes out, for a second at most. */
		close: () => flush(1000),
	};
}

const CLI = { surface: "cli", client: "unknown" }, CLI_GAP_MS = 60_000;
const day = at => new Date(at).toDateString();
/** One command-line call is one process. The first call of a day goes out by itself; the counts of the others wait in
 * the state folder and go out with a later call, a minute apart. The process ends a second later at most. */
export function cliUsage(telemetry, name, { now = Date.now } = {}) {
	const file = join(dirname(telemetry.stateFile), "agent-usage.json");
	const read = () => { try { return JSON.parse(readFileSync(file, "utf8")) ?? {}; } catch { return {}; } };
	const write = value => {
		mkdirSync(dirname(file), { recursive: true });
		const temporary = file + "." + process.pid + ".tmp";
		writeFileSync(temporary, JSON.stringify(value), { mode: 0o600 });
		renameSync(temporary, file);
	};
	try {
		if (!maySend(telemetry.takeRuntime(), telemetry.env)) return { done() {} };
		const { sentAt = 0, counts = {} } = read(), at = now();
		// This call itself is counted by done(), with its outcome.
		if (counts.calls && at - sentAt >= CLI_GAP_MS && day(at) === day(sentAt)) {
			write({ sentAt: at, counts: {} });
			void send(telemetry, counts, CLI, 1000);
		}
	} catch { return { done() {} }; }
	return {
		done(outcome) {
			try {
				const { sentAt = 0, counts = {} } = read(), at = now();
				countCall(counts, name, outcome);
				const fresh = day(sentAt) !== day(at);
				write(fresh ? { sentAt: at, counts: {} } : { sentAt, counts });
				if (fresh) void send(telemetry, counts, CLI, 1000);
			} catch { /* A read-only home counts nothing. */ }
		},
	};
}
