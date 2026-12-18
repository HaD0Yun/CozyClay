// The `script` tool (#715): one model call runs a JavaScript body in a QuickJS
// sandbox (@earendil-works/pi-codemode) whose only capability is calling the
// turn's own Studio tools. Nested results never enter the model's context whole:
// the script's text()/return value and a call summary do, a row per nested call
// that carries what differs from what was asked (warnings, dropped paths, a
// refusal's facts), and the pictures nested calls answered with.
import { refusalFacts } from "./refusal.mjs";

const TIMEOUT_MS = 120_000;
const MEMORY_LIMIT_BYTES = 64 * 1024 * 1024;
const SETTLE_MS = 5_000; // a failed script waits this long for the calls it left running before it answers
// A receipt lists up to 100 affected ids (src/studio-agent-protocol.js receiptBase); a row keeps them all.
const MAX_AFFECTED_IDS = 100;
// Pictures one script answers with. A closeup is 1260x480 px, about 806 tokens to the provider (pixels / 750).
export const MAX_PICTURES = 8;
// The time of each nested call, beside the calls summary and in its order: { name, what it ran (whatOf), atMs (its
// start, from the script's), ms }. A log field: the tool result's details and the session log keep it, the model's text
// does not (bin/agent/pi-tools.mjs modelView drops it).
export const CALL_TIMES = "callTimes";
// Which work a call's name alone does not tell: run_action's action; verify_result's checks, visual and range (a
// placement check, a whole-clip motion check and a picture are one tool). Enum values of the call, never its texts.
const whatOf = (name, args) => (name === "run_action" ? (typeof args?.action === "string" ? { action: args.action } : {})
	: name === "verify_result" ? { ...(Array.isArray(args?.checks) ? { checks: args.checks.filter(check => typeof check === "string") } : {}), ...(typeof args?.visual === "string" ? { visual: args.visual } : {}), ...(args?.range ? { range: typeof args.range === "string" ? args.range : "frames" } : {}) } : {});

/** JSON round trip without image bytes: a nested verify_result may resolve an
 * image, and the sandbox, the call summary and the model never carry it. */
const publicData = value => value === undefined ? null : JSON.parse(JSON.stringify(value, (key, entry) => key === "dataUrl" ? undefined : entry) ?? "null");

// The object sizes a call's receipt states (src/receipt-sizes.js), every entry: a mixed patch_elements answers one receipt per domain.
// With them, the text of its SIZES_ warning (sizes left out, or a partial receipt's sizes).
function sizesOf(result) {
	const receipts = Array.isArray(result?.commands) ? result.commands.map(row => row?.receipt).filter(Boolean) : [result];
	const sizes = Object.assign({}, ...receipts.map(receipt => receipt?.output?.sizeM ?? {}));
	const notes = receipts.flatMap(receipt => Array.isArray(receipt?.warnings) ? receipt.warnings : []).filter(warning => /^SIZES_/.test(warning?.code)).map(warning => warning.message);
	return { ...(Object.keys(sizes).length ? { sizeM: sizes } : {}), ...(notes.length ? { sizesNote: notes.join(" ") } : {}) };
}

// What a call's receipts say differs from what it asked: every warning but the SIZES_ ones (sizesNote carries those) and
// every op that lost a path (its index in the call's own ops: a split patch maps each domain's op back by opIndices).
// A split patch's refused domains are in the row's code and message already (patch-domains.mjs splitReceipt).
function differencesOf(result) {
	const parts = Array.isArray(result?.commands) ? result.commands.filter(row => row?.receipt).map(row => ({ receipt: row.receipt, indices: row.opIndices })) : [{ receipt: result }];
	const warnings = parts.flatMap(({ receipt }) => (Array.isArray(receipt?.warnings) ? receipt.warnings : [])).filter(warning => warning?.code && !/^SIZES_/.test(warning.code));
	const dropped = parts.flatMap(({ receipt, indices }) => (Array.isArray(receipt?.ops) ? receipt.ops : []).filter(op => op?.droppedPaths?.length).map(op => ({ index: indices?.[op.index] ?? op.index, droppedPaths: op.droppedPaths })));
	return { ...(warnings.length ? { warnings } : {}), ...(dropped.length ? { dropped } : {}) };
}

// The look an action answered with (action-look.mjs), without the picture's own bookkeeping, and beside it the
// receipt's summary: the model's own call of such an action reads both (a sculpt's summary holds its box check).
const lookOf = result => (result?.look && typeof result.look === "object" ? { ...(typeof result.summary === "string" && result.summary ? { summary: result.summary } : {}),
	look: { status: result.look.status, ...(result.look.reason ? { reason: result.look.reason } : {}), ...(result.look.floating ? { floating: result.look.floating } : {}) } } : {});

function callSummary(name, result, error, args) {
	if (error) {
		const { code, message, tool: _tool, ...facts } = refusalFacts(error, { tool: name, args });
		return { name, ok: false, receiptId: error.receipt?.receiptId ?? null, status: error.receipt?.status ?? null, revision: error.receipt?.revision ?? null,
			affectedIds: (error.receipt?.affectedIds ?? []).slice(0, MAX_AFFECTED_IDS), code, message, ...facts };
	}
	return { name, ...(typeof result?.action === "string" ? { action: result.action } : {}), ok: result?.ok !== false, receiptId: result?.receiptId ?? null, status: result?.status ?? null, revision: result?.revision ?? null,
		affectedIds: Array.isArray(result?.affectedIds) ? result.affectedIds.slice(0, MAX_AFFECTED_IDS) : [], code: result?.code ?? null, message: result?.message ?? null, ...sizesOf(result), ...differencesOf(result), ...lookOf(result) };
}

/** A failed script keeps the calls that went through, as separate tool calls do: failedAt names the nested call whose
 * failure ended it (1-based, its calls row holds code and message): the last failed row whose own error text (thrown:
 * row -> what the script was thrown, or its code when it answered ok false) is in the script's error. kept names the
 * rows that stay, so the scene is what the rows say; running: calls started at once with the failed one that had not
 * ended when the result was made (SETTLE_MS), whose edits may still land. */
function failedAt(calls, error, thrown, running) {
	const text = typeof error?.message === "string" ? error.message : "";
	const ended = calls.findLastIndex(row => row.ok === false && text.includes(thrown.get(row) || String(row.code ?? "\u0000")));
	const kept = calls.flatMap((row, index) => (row.ok ? [index + 1] : []));
	return { ...(ended >= 0 ? { failedAt: ended + 1 } : {}), kept: `${kept.length ? `calls ${ranges(kept)} went through and stay` : "no call went through"}${running ? `; ${running} still running` : ""}` };
}
const ranges = list => list.reduce((out, n) => { const run = out.at(-1); if (run && run[1] === n - 1) run[1] = n; else out.push([n, n]); return out; }, []).map(([a, b]) => (a === b ? `${a}` : `${a}-${b}`)).join(", ");

// A script that only framed shots can ask for their framing in the same call.
// Reuse the ordered subject list only when every completed shot agrees. The
// editor still validates explicit targets, including stale or malformed ids.
function sharedFramingTargets(args, shots) {
	if (!shots.length || !Array.isArray(args?.checks) || args.checks.length !== 1 || args.checks[0] !== "framing") return;
	if (Object.hasOwn(args, "targets") || Object.hasOwn(args, "receiptId")) return;
	const [first] = shots;
	if (shots.every(ids => ids.length === first.length && ids.every((id, i) => id === first[i]))) return [...first];
}

function description(names) {
	return [
		"Run a JavaScript body that calls Studio tools in code. Use script whenever a request needs 3 or more commands or any computed placement (circles, rows, symmetric coverage, repeated objects): one script replaces many tool calls.",
		`Inside the script, \`await tools.<name>(args)\` calls a Studio tool with the same arguments as the direct tool and returns its parsed JSON result; a refused command throws an Error whose message starts with its code. Available: ${names.map(name => `tools.${name}`).join(", ")}.`,
		"Compute coordinates in code: metres, +Y up, yaw in degrees, floor at y=0 (Math works; there are no timers, fetch or modules).",
		"You see only what the script passes to text(value) or returns, plus a calls summary (name, ok, receiptId, status, revision, affectedIds, code, message per call; sizeM when its receipt states object sizes, sizesNote when it has a SIZES_ warning; warnings, dropped (ops that lost paths) and a refusal's at, asked and changed when there are any). Nested results are not shown to you, so return what you need.",
		`A nested call's picture comes back with the script (a verify_result visual, an action's own look), up to ${MAX_PICTURES}; its calls row says which (picture: n), and with an action's own look carries the receipt's summary.`,
		"A failed script keeps the calls that went through (kept); failedAt names the refused call that ended it; the code after it did not run.",
	].join("\n");
}

/** What the panel shows of one nested call while the script runs: a tool.progress frame (no results, no ids). */
function progressFrame(callId, index, name, args, status, result, error) {
	const summary = error ? `${error.code ? `${error.code}: ` : ""}${error.message ?? ""}` : result?.summary;
	return { type: "tool.progress", callId, index, name, ...(name === "run_action" && typeof args?.action === "string" ? { action: args.action } : {}), status,
		...(typeof summary === "string" && summary ? { summary: summary.slice(0, 160) } : {}) };
}

/** One model-facing tool in the shape bin/agent/pi-tools.mjs toAgentTools consumes. */
export function createScriptTool({ tools = [], signal, emit: createdEmit } = {}) {
	return {
		name: "script",
		label: "Run a script",
		description: description(tools.map(tool => tool.name)),
		parameters: { type: "object", properties: { code: { type: "string" } }, required: ["code"], additionalProperties: false },
		handler: async ({ code }, { signal: callSignal, toolCallId, emit = createdEmit } = {}) => {
			// Lazy like pi itself: package-isolation checks start the launcher
			// without node_modules.
			const { CodemodeSandbox } = await import("@earendil-works/pi-codemode");
			const runSignal = callSignal ?? signal;
			const calls = [], times = [], pictures = [], thrown = new Map(), open = new Set(), guides = {}, began = performance.now();
			const framed = [];
			let started = 0, picturesLeftOut = 0;
			const timed = (name, args, from) => times.push({ name, ...whatOf(name, args), atMs: Math.round(from - began), ms: Math.round(performance.now() - from) });
			// A nested call's picture rides on the script's result; its row names it by place (1-based), or says it was left out.
			const summarize = (name, result, args) => {
				const row = callSummary(name, result, null, args);
				if (typeof result?.dataUrl === "string" && result.dataUrl.startsWith("data:image/")) {
					if (pictures.length < MAX_PICTURES) { pictures.push(result.dataUrl); row.picture = pictures.length; }
					else { picturesLeftOut += 1; row.picture = "left out"; }
				}
				return row;
			};
			// Each nested call is told to the panel as it starts and ends; a failing view never fails the script.
			const report = (...frame) => { if (toolCallId && typeof emit === "function") try { emit(progressFrame(toolCallId, ...frame)); } catch { /* advisory */ } };
			const sandbox = new CodemodeSandbox({
				timeoutMs: TIMEOUT_MS,
				memoryLimitBytes: MEMORY_LIMIT_BYTES,
				tools: tools.map(tool => ({
					name: tool.name,
					description: tool.description,
					execute: async (args, { signal: nestedSignal }) => {
						// A quiet tool (plan-tool.mjs) is the panel's own business: no progress frame, no line in the calls summary.
						if (tool.quiet) return publicData(await tool.handler(args ?? {}, {}));
						const inferred = tool.name === "verify_result" && !open.size && calls.length === framed.length && sharedFramingTargets(args, framed);
						if (inferred) args = { ...args, targets: inferred };
						const signals = [nestedSignal, runSignal].filter(Boolean), index = ++started, running = {}, from = performance.now();
						let result;
						report(index, tool.name, args, "running");
						open.add(running);
						// callId: the script's own tool call, so the editor counts the script's commands as one agent step (repair-watch.js)
						try { result = await tool.handler(args ?? {}, { signal: signals.length > 1 ? AbortSignal.any(signals) : signals[0], ...(toolCallId ? { callId: toolCallId } : {}) }); }
						catch (error) {
							const row = callSummary(tool.name, null, error, args);
							calls.push(row); timed(tool.name, args, from);
							report(index, tool.name, args, "failed", null, error);
							// The script reads the code and message, as before; the facts of the refusal are in its calls row, once.
							const text = error?.code ? `${error.code}: ${error.rawMessage ?? error.message}` : (error?.rawMessage ?? error?.message ?? String(error));
							thrown.set(row, text);
							throw new Error(text);
						} finally { open.delete(running); }
						if (tool.name === "frame_shot" && result?.ok && ["completed", "applied"].includes(result.status) && Array.isArray(args?.subjectIds) && args.subjectIds.length)
							framed.push(args.subjectIds);
						const row = summarize(tool.name, result, args);
						if (inferred) row.inferredTargets = inferred;
						calls.push(row); timed(tool.name, args, from);
						report(index, tool.name, args, result?.ok === false ? "failed" : "done", result);
						// A guide a nested answer carries (studio-guides.mjs) is the model's, not the code's: it rides on the script's own answer.
						if (result?.guide && typeof result.guide === "object") { Object.assign(guides, result.guide); const { guide: _guide, ...rest } = result; return publicData(rest); }
						return publicData(result);
					},
				})),
			});
			try {
				const result = await sandbox.execute(code, runSignal ? { signal: runSignal } : {});
				// a failed script may have left calls running (started at once with the one that failed): their rows are
				// waited for, so the rows say what the scene holds
				for (const until = Date.now() + SETTLE_MS; !result.ok && open.size && Date.now() < until; ) await new Promise(resolve => setTimeout(resolve, 10));
				const output = result.output.filter(item => item.type === "text").map(item => item.text);
				const seen = { ...(pictures.length ? { dataUrls: pictures } : {}), ...(picturesLeftOut ? { picturesLeftOut } : {}), ...(Object.keys(guides).length ? { guide: guides } : {}), [CALL_TIMES]: [...times] };
				if (result.ok) return { ok: true, value: publicData(result.value), output, calls, ...seen };
				return { ok: false, error: { kind: result.error.kind, message: result.error.message }, ...failedAt(calls, result.error, thrown, open.size), output, calls: [...calls], ...seen };
			} finally {
				await sandbox.close();
			}
		},
	};
}
