// A loop that never ends takes the whole page with it: nothing answers, and what it makes fills the memory until even
// the scene before it cannot be shown. So the loops of a module count their turns, and one that is still going after
// all this time stops with an error, which refuses the save like any other fault.
const LONGEST_MS = 7500, OPENING_MS = 60000, MOST_BYTES = 2.5e9;
// The turns between two looks at the clock, and the time between two looks at where the module is.
const TURNS = 63, LOOK_MS = 100;
let began, looked, held, longest = OPENING_MS;

/**
 * `answering`: somebody waits for this revision, and will not wait longer than ten seconds. A page that opens a saved scene
 * may take its time. So may a change to a scene that is heavy already: `took` is how long the one on the stage was built.
 */
export function allow(answering, took = 0) { longest = answering ? Math.max(LONGEST_MS, Math.min(OPENING_MS, took * 3)) : OPENING_MS; }

const used = () => globalThis.performance.memory?.usedJSHeapSize ?? 0;

/** Runs a part of the module: its scene function, or its frame(). */
export function timed(run) {
	if (began !== undefined) return run(); // part of a run that is timed already
	began = looked = performance.now();
	held = undefined;
	try { return run(); } finally { began = undefined; }
}

/** The calls the module is in, the outermost first, each as its line in a stack. */
function calls() {
	const limit = Error.stackTraceLimit;
	Error.stackTraceLimit = 100;
	const { stack } = new Error();
	Error.stackTraceLimit = limit;
	return stack.split("\n").slice(1).filter(line => line.includes("/scene/content.js") || line.includes("blob:")).reverse();
}

globalThis.__cozyclayTurns = () => {
	if (began === undefined) return;
	const now = performance.now();
	if (now - looked < LOOK_MS) return;
	looked = now;
	const bytes = used(), late = now - began > longest;
	held ??= bytes;
	if (!late && bytes - held < MOST_BYTES) return;
	// The outermost call stands in the loop, or calls what holds it. All that is deeper comes and goes.
	const lines = calls(), inside = [...new Set(lines.slice(1).map(line => /at (?:new )?([\w$.]+) \(/.exec(line)?.[1]).filter(Boolean))];
	const error = new RangeError((late ? "The scene did not finish within " + longest / 1000 + " s" : "The scene filled the memory") + ": a loop does not end, or it makes far too much."
		+ (inside.length ? " It was in " + inside.join(" > ") + "." : ""));
	error.stack = error.name + ": " + error.message + "\n" + (lines[0] ?? "");
	throw error;
};

// The words whose bracket is the head of a statement.
const HEADS = ["for", "while", "if"];
// What may stand before a regular expression. After anything else a slash divides.
const BEFORE_REGEX = /(?:^|[=(,:;!&|?{}[+\-*%~^<>]|\b(?:return|typeof|case|in|of|do|else|void|delete|new|throw|instanceof))$/;

/** Where strings, templates, comments and regular expressions end, from their first character. -1 when `at` starts none. */
function skip(code, at, before) {
	const c = code[at];
	if (c === "/" && code[at + 1] === "/") { const end = code.indexOf("\n", at); return end < 0 ? code.length : end; }
	if (c === "/" && code[at + 1] === "*") { const end = code.indexOf("*/", at + 2); return end < 0 ? code.length : end + 2; }
	if (c === "'" || c === '"') { let i = at + 1; while (i < code.length && code[i] !== c) i += code[i] === "\\" ? 2 : 1; return i + 1; }
	if (c === "/" && BEFORE_REGEX.test(before) && before !== "++" && before !== "--") {
		let i = at + 1;
		for (let set = false; i < code.length && (set || code[i] !== "/"); i++) {
			if (code[i] === "\n") return -1;
			if (code[i] === "\\") i++; else if (code[i] === "[") set = true; else if (code[i] === "]") set = false;
		}
		return i + 1;
	}
	return -1;
}

/** The places in front of the condition of every for(;;) and while(), each with whether the condition is empty. */
function conditions(code) {
	const places = [], open = []; // brackets that are open; the head of a statement is an object, and a for() knows what it waits for; a template knows where it goes on
	let before = "";
	for (let i = 0; i < code.length;) {
		const c = code[i], inText = open.at(-1) === "`";
		if (inText) {
			if (c === "\\") i += 2;
			else if (c === "`") { open.pop(); before = ")"; i++; }
			else if (c === "$" && code[i + 1] === "{") { open.push("{"); before = "{"; i += 2; }
			else i++;
			continue;
		}
		const past = skip(code, i, before);
		if (past > 0) { if (c !== "/" || code[i + 1] !== "/" && code[i + 1] !== "*") before = ")"; i = past; continue; }
		if (/\s/.test(c)) { i++; continue; }
		const word = /[\w$]/.test(c) && /^[\w$]+/.exec(code.slice(i, i + 64))?.[0];
		if (word) {
			const member = before.endsWith("."), head = !member && HEADS.includes(word) && /^\s*\(/.exec(code.slice(i + word.length, i + word.length + 16));
			i += word.length;
			before = member ? ")" : word;
			if (!head) continue;
			i += head[0].length;
			open.push({ loop: word === "for" });
			if (word === "while") places.push({ at: i, empty: false });
			before = "(";
			continue;
		}
		if (c === "`") open.push("`");
		else if ("([{".includes(c)) open.push(c);
		else if (")]}".includes(c)) {
			// After the head of an if, a for or a while a statement begins, which a regular expression may open.
			if (typeof open.pop() === "object") { before = ";"; i++; continue; }
		} else if (c === ";" && open.at(-1)?.loop) {
			open.at(-1).loop = false; // the condition stands after the first of the two
			places.push({ at: i + 1, empty: /^\s*;/.test(code.slice(i + 1, i + 200)) });
		}
		before = (before + c).slice(-2);
		i++;
	}
	return places;
}

const START = "var $turns=0;", LOOK = `(++$turns&${TURNS}||__cozyclayTurns())`;
// Where the last modules got longer, by revision: [line, column, how much].
const longer = new Map();

/** The module with its loops counted, line for line as it was. */
export function counted(code, revision) {
	const places = conditions(code);
	if (!places.length) return code;
	let out = START, from = 0, line = 1, start = 0;
	const added = [[1, 0, START.length]];
	for (const { at, empty } of places) {
		const look = LOOK + (empty ? "|1" : ",");
		for (let next; (next = code.indexOf("\n", start)) >= 0 && next < at; start = next + 1) line++;
		added.push([line, at - start, look.length]);
		out += code.slice(from, at) + look;
		from = at;
	}
	longer.set(revision, added);
	if (longer.size > 8) longer.delete(longer.keys().next().value);
	return out + code.slice(from);
}

/** A place in the counted module, as [line, column] from 1, in the module as it was written. */
export function writtenAt(revision, [line, column]) {
	let back = 0;
	for (const [row, at, much] of longer.get(revision) ?? []) if (row === line && column - 1 - back > at) back += Math.min(much, column - 1 - back - at);
	return [line, column - back];
}
