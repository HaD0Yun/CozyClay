// Module hooks for the told traces (trace-told.mjs): every module named in `wrap` (a file under one of the told
// folders) is served as a wrapper that passes each call of an exported function through the motion oracle's tracer
// (../trace.mjs __call), and the module itself is served under "?real". The module key a trace is filed under is
// "<folder>/<file name without extension>" (pi/measure, studio/contacts, agent/motion-fit).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

let wrap = null, tracer = null, kinds = null;
export function initialize(data) { wrap = new Map(Object.entries(data.wrap)); tracer = data.tracer; kinds = data.kinds; }

export async function load(url, context, next) {
	const [path, query] = url.split("?");
	const mod = wrap.get(path);
	if (!mod) return next(url, context);
	if (query === "real") return { format: "module", source: readFileSync(fileURLToPath(path), "utf8"), shortCircuit: true };
	if (query) return next(url, context);
	const ns = kinds[mod] ?? {}, file = path.slice(path.lastIndexOf("/") + 1);
	const lines = [`import * as R from "./${file}?real";`, `import { __call } from ${JSON.stringify(tracer)};`];
	const others = [];
	for (const [name, v] of Object.entries(ns)) {
		if (name === "default") continue;
		if (v === "function") lines.push(`export function ${name}(...a) { return __call(${JSON.stringify(mod)}, ${JSON.stringify(name)}, R, a); }`);
		else others.push(name);
	}
	if (others.length) lines.push(`export { ${others.join(", ")} } from "./${file}?real";`);
	return { format: "module", source: lines.join("\n") + "\n", shortCircuit: true };
}
