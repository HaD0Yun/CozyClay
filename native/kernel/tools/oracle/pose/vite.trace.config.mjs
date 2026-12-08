// The dev server of this tree with the pose oracle's trace wrappers: every exported function of every src module
// (modules.mjs) is wrapped, at the end of its module, by globalThis.__poseTrace (trace-hook.js, injected into the page
// before any module runs), which counts its calls by caller and, for a sampled module, records a few of its calls
// with their inputs, results and the results of the traced calls they made. Nothing else changes; without the hook
// the wrapper hands the function back as it is.
//   POSE_TRACE=1 node node_modules/vite/bin/vite.js --config native/kernel/tools/oracle/pose/vite.trace.config.mjs --port 5680 --strictPort --host 127.0.0.1
import { mergeConfig } from "vite";
import { relative, resolve } from "node:path";
import base from "../../../../../vite.config.js";
import { traced } from "./modules.mjs";

const SRC = resolve(import.meta.dirname, "../../../../../src");

/** The module's own source with a wrapper assignment for each exported function (const exports turn into let). */
export function wrapExports(code, rel, mode) {
	const names = [];
	let text = code.replace(/^export (async )?function\*? ?([A-Za-z_$][\w$]*)\s*\(/gm, (m, a, name) => { names.push(name); return m; });
	text = text.replace(/^export const ([A-Za-z_$][\w$]*) = (?=async\b|function\b|\(|[A-Za-z_$][\w$]* =>)/gm, (m, name) => { names.push(name); return `export let ${name} = `; });
	// an export list of local names (not a re-export): a function declaration is wrapped as it is, a const of a
	// function becomes a let first
	for (const m of code.matchAll(/^export \{([^}]*)\};?\s*$/gm)) {
		for (const part of m[1].split(",")) {
			const local = part.trim().split(/\s+as\s+/)[0].trim();
			if (!local || names.includes(local)) continue;
			if (new RegExp(`^(async )?function\\*? ?${local}\\s*\\(`, "m").test(text)) names.push(local);
			else if (new RegExp(`^const ${local} = (?=async\\b|function\\b|\\(|[A-Za-z_$][\\w$]* =>)`, "m").test(text)) { text = text.replace(new RegExp(`^const ${local} = `, "m"), `let ${local} = `); names.push(local); }
		}
	}
	// React components and hooks are traced through what they call: their props and contexts are the page itself
	const kept = names.filter(n => !/^[A-Z]/.test(n) && !/^use[A-Z]/.test(n));
	if (!kept.length) return null;
	const tail = kept.map(n => `${n} = globalThis.__poseTrace ? globalThis.__poseTrace(${JSON.stringify(rel)}, ${JSON.stringify(n)}, ${n}, ${JSON.stringify(mode)}) : ${n};`).join("\n");
	return `${text}\n;${tail}\n`;
}

const plugin = {
	name: "pose-oracle-trace",
	enforce: "pre",
	transform(code, id) {
		if (process.env.POSE_TRACE !== "1") return null;
		const file = id.split("?")[0];
		if (!file.startsWith(SRC) || !/\.(m?js|jsx)$/.test(file)) return null;
		const rel = relative(SRC, file);
		if (rel.startsWith("kernel/") || rel.includes("/vendor/")) return null;
		const out = wrapExports(code, rel, traced(rel));
		return out ? { code: out, map: null } : null;
	},
};
export default mergeConfig(base, { plugins: [plugin] });
