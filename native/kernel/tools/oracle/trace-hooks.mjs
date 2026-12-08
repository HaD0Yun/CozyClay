// Module hooks for trace.mjs: every module of the engine folder is served as a wrapper that passes each call of an
// exported function through the tracer, and the module itself is served under "?real". A module with state kept
// between calls gets an accessor for it appended (STATE), so a trace sample carries that state too. With plain (trace-
// select.mjs) every module is served as it is, with its state accessor and no wrapper.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";


let dir = null, tracer = null, kinds = null, plain = false;
// the module-level state a function reads besides its arguments: hand-hold.js RUN (the build under way of planHolds),
// line-memo.js kept (steps kept over the builds of one clip). low-reach.js hinges is a cache of tables worked out from
// their key alone, so it changes no result and is not recorded.
const STATE = {
	"hand-hold": "\nexport const __state = { get: () => RUN, set: v => { Object.assign(RUN, v); } };\n",
	"line-memo": "\nexport const __state = { get: () => ({ kept }), set: v => { kept = v.kept; } };\n",
};
export function initialize(data) { dir = pathToFileURL(data.engineDir).href + "/"; tracer = data.tracer; kinds = data.kinds; plain = !!data.plain; }

export async function load(url, context, next) {
	if (!url.startsWith(dir) || url.slice(dir.length).includes("/")) return next(url, context);
	const [path, query] = url.split("?"), mod = basename(fileURLToPath(path), ".js");
	if (!path.endsWith(".js")) return next(url, context);
	if (query === "real") return { format: "module", source: readFileSync(fileURLToPath(path), "utf8") + (STATE[mod] ?? ""), shortCircuit: true };
	if (query) return next(url, context);
	if (plain) return { format: "module", source: readFileSync(fileURLToPath(path), "utf8") + (STATE[mod] ?? ""), shortCircuit: true }; // trace-select.mjs: the modules as they are, with their state accessors
	const ns = kinds[mod] ?? {}; // export name -> "function" | other (trace.mjs reads them in a child process)
	const lines = [`import * as R from "./${mod}.js?real";`, `import { __call } from ${JSON.stringify(tracer)};`];
	const others = [];
	for (const [name, v] of Object.entries(ns)) {
		if (v === "function") lines.push(`export function ${name}(...a) { return __call(${JSON.stringify(mod)}, ${JSON.stringify(name)}, R, a); }`);
		else others.push(name);
	}
	if (others.length) lines.push(`export { ${others.join(", ")} } from "./${mod}.js?real";`);
	return { format: "module", source: lines.join("\n") + "\n", shortCircuit: true };
}
