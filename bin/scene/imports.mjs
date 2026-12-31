// The imports of three in what an agent wrote: lifted to the top of the module from wherever they stand, and an add-on
// that is used but not imported comes in by its name. Every line keeps its number, so an error still names the right one.
import { readFileSync } from "node:fs";

const HOME = "three/addons/";
let table;
/** Name -> its file, or its files when several add-ons export it. The editor's build writes it (scene/three-addons.js). */
function addons() {
	if (table) return table;
	let names = {};
	try { names = JSON.parse(readFileSync(new URL("../../dist/scene-node/three/names.json", import.meta.url), "utf8")); }
	catch (error) { if (error.code !== "ENOENT") throw error; }
	return table = new Map(Object.entries(names));
}

const TOKEN = /\s+|\/\/.*|\/\*[^]*?\*\/|[\p{ID_Start}$_][\p{ID_Continue}$]*|"(?:\\[^]|[^"\\\n])*"|'(?:\\[^]|[^'\\\n])*'|\.?\d[\w.]*|\.{3}|\?\.(?!\d)|=>|[=!]==?|[<>]=|\+\+|--|[^]/uy;
const REGEX = /\/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n[])+\/\w*/y, TEXT = /(?:\\[^]|\$(?!\{)|[^\\`$])*(?:`|\$\{)/y;
const VALUE = /^(?:[\p{L}\p{N}$_"'`)\]}]|\.\d|\+\+$|--$)/u, KEYWORD = /^(?:return|typeof|case|in|of|do|else|void|delete|new|throw|instanceof)$/;

/** The tokens without spaces and comments, each with the bracket it stands in and an opening one with its close. Null when they do not add up. */
function read(source) {
	const tokens = [], open = [];
	for (let at = 0; at < source.length;) {
		const before = tokens.at(-1)?.text, c = source[at];
		let match;
		const take = pattern => { pattern.lastIndex = at; return match = pattern.exec(source); };
		const text = c === "`" || c === "}" && tokens[open.at(-1)]?.text === "${";
		if (text) {
			if (c === "}") tokens[open.pop()].close = tokens.length;
			at++;
			if (!take(TEXT)) return null;
		} else if (c !== "/" || /[/*]/.test(source[at + 1]) || before && before !== "${" && VALUE.test(before) && !KEYWORD.test(before) || !take(REGEX)) take(TOKEN);
		const start = at, word = match[0];
		at += word.length;
		if (!text && (/^\s/.test(word) || /^\/[/*]/.test(word))) continue;
		if (!text && ")]}".includes(word)) {
			if (!open.length) return null;
			tokens[open.pop()].close = tokens.length;
		}
		const into = text && word.endsWith("${"), token = { text: into ? "${" : text ? "`" : word, start, end: at, parent: open.at(-1) ?? -1 };
		if (into || !text && "([{".includes(word)) open.push(tokens.length);
		tokens.push(token);
	}
	return open.length ? null : tokens;
}

const IMPORT = /import\b\s*(?:([\w$*{][^"'();]*?)\s*from\s*)?(["'])([^"'\n]*)\2(?:[ \t]*;)?/y;

function importAt(source, tokens, index) {
	const { start, parent } = tokens[index];
	IMPORT.lastIndex = start;
	const match = IMPORT.exec(source);
	if (!match) return null;
	const [text, given = "", , path] = match, clause = given.replace(/\/\*[^]*?\*\/|\/\/.*/g, ""), braces = /\{([^}]*)\}/.exec(clause);
	const list = piece => piece.split(",").map(name => name.trim().replace(/\s+/g, " ")).filter(Boolean);
	const items = [...list(clause.replace(/\{[^}]*\}/, "")).map(name => ({ name, local: name.replace("* as ", "") })),
		...list(braces?.[1] ?? "").map(name => ({ name, local: name.split(" as ").at(-1), braced: true }))];
	return { text, path, items, index, start, end: start + text.length, parent, close: braces ? source.indexOf("}", start) : -1 };
}

const OWNS = new Set(["const", "let", "var", "class", "function", "as", "catch", "typeof"]), PAGE = new Set(["window", "globalThis", "self"]);

/** What a name does where it stands: "use", "own" when the scene may define it there, or nothing. In doubt it is the scene's own. */
function role(tokens, i) {
	const at = k => tokens[k]?.text, before = at(i - 1), after = at(i + 1);
	if (before === "." || before === "?." || before === "#") return after === "=" && PAGE.has(at(i - 2)) ? "own" : "";
	if (OWNS.has(before) || before === "*" && at(i - 2) === "function" || after === "=" || after === "=>") return "own";
	if (after === "as" || after === ":" && before !== "?") return "";
	if (after === "(") return before !== "new" && at(tokens[i + 1].close + 1) === "{" ? "" : "use"; // a method of that name
	if (!/^(?:[,;)\]}]|[\w$]+)$/.test(after ?? ";") || after === "instanceof") return "use";
	if (before === "new" || before === "extends" || before === "instanceof") return "use";
	let { parent } = tokens[i];
	if (before === "," && !["(", "["].includes(at(parent))) return "own"; // let a, Name
	for (; parent >= 0; parent = tokens[parent].parent) {
		const next = at(tokens[parent].close + 1);
		if (["=", "=>", "from", "of", "in"].includes(next) || next === "{" && at(parent) === "(") return "own";
	}
	return "use";
}

function missing(tokens, names) {
	const roles = new Map();
	tokens.forEach(({ text }, i) => {
		if (!names.has(text)) return;
		const is = role(tokens, i);
		if (is && roles.get(text) !== "own") roles.set(text, is);
	});
	return [...roles].filter(([, is]) => is === "use").map(([name]) => name);
}

const fromThree = path => path === "three" || path.startsWith(HOME);

/** The module with the imports of three it needs, at its top. */
export function withImports(source) {
	const known = addons(), names = new Set();
	for (const [word] of source.matchAll(/[A-Za-z_$][\w$]*/g)) if (typeof known.get(word) === "string") names.add(word);
	const imports = /\bimport\s*["'\w$*{]/.test(source);
	if (!names.size && !imports) return source;
	const tokens = read(source);
	if (!tokens) return source;

	const found = imports ? tokens.flatMap(({ text }, i) => text === "import" && tokens[i - 1]?.text !== "." && importAt(source, tokens, i) || []) : [];
	const top = found.filter(one => one.parent < 0), have = new Map(), fresh = [], splices = [];
	const id = (path, item) => path + " " + !!item.braced + " " + item.name;
	for (const { path, items } of top) for (const item of items) have.set(item.local, id(path, item));
	function add(path, items, text) {
		for (const item of items) have.set(item.local, id(path, item));
		const host = items.length && items.every(item => item.braced) && [...top, ...fresh].find(one => one.path === path && one.close >= 0);
		const more = items.map(item => item.name).join(",");
		if (host && host.start !== undefined) splices.push({ start: host.close, end: host.close, text: (/[{,]\s*$/.test(source.slice(host.start, host.close)) ? "" : ",") + more });
		else if (host) { host.text = host.text.slice(0, host.close) + "," + more + host.text.slice(host.close); host.close += more.length + 1; }
		else fresh.push({ path, text, close: text.lastIndexOf("}") });
	}
	for (const { path, items, text, index, start, end, parent } of found) {
		if (parent < 0 || !fromThree(path) || items.some(item => have.has(item.local) && have.get(item.local) !== id(path, item))) continue;
		const lacking = items.filter(item => !have.has(item.local));
		if (lacking.length && lacking.length === items.length || !items.length) add(path, items, text.replace(/\/\/.*/g, "").replace(/\s+/g, " ").replace(/;?$/, ";"));
		else for (const item of lacking) add(path, [item], "import" + (item.braced ? "{" + item.name + "}" : " " + item.name + " ") + "from\"" + path + "\";");
		const next = tokens.find((token, i) => i > index && token.start >= end)?.text;
		splices.push({ start, end, text: (/^[([`/+-]/.test(next) && !";{".includes(tokens[index - 1].text) ? ";" : "") + text.replace(/[^\n]+/g, "") });
	}
	for (const name of missing(tokens, names)) {
		if (have.has(name)) continue;
		const file = known.get(name), whole = file[0] === "*", path = HOME + file.slice(whole ? 1 : 0);
		add(path, [{ name: whole ? "* as " + name : name, local: name, braced: !whole }], (whole ? "import*as " + name + " " : "import{" + name + "}") + "from\"" + path + "\";");
	}
	if (fresh.length) {
		const last = top.at(-1), start = last?.end ?? tokens[0].start;
		splices.push({ start, end: start, text: (last && !last.text.endsWith(";") ? ";" : "") + fresh.map(one => one.text).join("") });
	}
	let out = "", from = 0;
	for (const splice of splices.sort((a, b) => a.start - b.start || a.end - b.end)) {
		out += source.slice(from, splice.start) + splice.text;
		from = splice.end;
	}
	return out + source.slice(from);
}

/** For an error about a name that is not there: where the add-ons have it. */
export function whereFrom(error) {
	const name = /(?:^|[^\w$.])([\w$]+) is not defined/.exec(error)?.[1], files = name && addons().get(name);
	if (!files) return "";
	return " " + name + " is in " + [files].flat().map(file => "\"" + HOME + file.replace("*", "") + "\"").join(" and in ") + ": import it from " + (Array.isArray(files) ? "the one you mean." : "there.");
}
