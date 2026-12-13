// Run inside the packager's unpublished staging folder. Keep the two dependency
// locks isolated and use Node resolution at each original entry point.
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { promisify } from "node:util";
import { brotliCompress, constants } from "node:zlib";
import { rolldown } from "rolldown";

const [inputDir, studio, ...assets] = process.argv.slice(2);
const compress = promisify(brotliCompress);
const root = join(import.meta.dirname, "../..");
const json = file => JSON.parse(readFileSync(file, "utf8"));

// Keep upstream licence and attribution files, including nested dependency versions.
function notices(dir, out) {
	const modules = join(dir, "node_modules");
	const records = [];
	for (const path of Object.keys(json(join(modules, ".package-lock.json")).packages).sort()) {
		if (!path.startsWith("node_modules/")) continue;
		const folder = join(dir, path);
		if (!existsSync(folder)) continue;
		const { name, version, license } = json(join(folder, "package.json"));
		records.push(`${name} ${version}  ${license ?? ""}  https://www.npmjs.com/package/${name}/v/${version}`);
		const files = readdirSync(folder, { withFileTypes: true }).filter(e => e.isFile());
		let entries = files.filter(e => /^(licen[sc]e|notice|copying|copyright|third.party)/i.test(e.name));
		if (entries.length === 0) entries = files.filter(e => /^readme\b/i.test(e.name));
		for (const file of entries) records.push(readFileSync(join(folder, file.name), "utf8").trim());
	}
	writeFileSync(join(out, "THIRD_PARTY_NOTICES.txt"), records.join("\n\n") + "\n");
}

async function compact(path, packages, keep = []) {
	const dir = join(inputDir, path);
	const modules = join(dir, "node_modules");
	const out = join(studio, path, "node_modules");
	mkdirSync(out);
	notices(dir, out);
	const input = {};
	for (const [name, paths] of Object.entries(packages)) {
		const { version, license } = json(join(modules, name, "package.json"));
		const exports = {};
		for (const path of paths) {
			const entry = path ? path.replace(/\.js$/, "") : "index";
			input[`${name}/${entry}`] = path ? `${name}/${path}` : name;
			exports[path ? `./${path}` : "."] = `./${entry}.mjs`;
		}
		mkdirSync(join(out, name), { recursive: true });
		writeFileSync(join(out, name, "package.json"), JSON.stringify({ name, version, license, type: "module", exports }));
	}
	const build = await rolldown({
		cwd: dir, input, platform: "node", preserveEntrySignatures: "strict",
		resolve: { mainFields: ["module", "main"] },
		onLog(level, log, forward) {
			if (log.code === "UNRESOLVED_IMPORT") throw new Error(log.message);
			forward(level, log);
		},
	});
	try {
		await build.write({
			dir: out, format: "esm", minify: true, keepNames: true,
			entryFileNames: "[name].mjs", chunkFileNames: ".shared/[name]-[hash].mjs",
			banner: 'import { createRequire as __ccRequire } from "node:module";const require = __ccRequire(import.meta.url);',
		});
	} finally {
		await build.close();
	}
	// Pi's OAuth flows and Bedrock use URL-relative dynamic imports. Its sandbox
	// starts a real worker which resolves quickjs.wasm by package name.
	for (const name of keep) {
		const pkg = join(modules, name);
		cpSync(pkg, join(out, name), {
			recursive: true,
			filter: file => !/\.(?:[cm]?ts|map)$/.test(relative(pkg, file)),
		});
	}
}

// Build the web assets in parallel with the Node modules. Only the compressed
// bytes enter the app. bin/studio-files.mjs also serves identity-only clients.
const compressed = assets.map(async path => {
	const bytes = readFileSync(join(root, path));
	const packed = await compress(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } });
	writeFileSync(join(studio, path + ".br"), packed);
});

const agent = compact(".", {
	"@anthropic-ai/sdk": [""],
	"@aws-sdk/client-bedrock-runtime": [""],
	"@aws-sdk/credential-provider-node": [""],
	"@google/genai": [""],
	"@smithy/node-http-handler": [""],
	"http-proxy-agent": [""],
	"https-proxy-agent": [""],
	openai: [""], typebox: ["", "value"], zod: [""],
}, ["@earendil-works", "partial-json", "quickjs-wasi"]);
const mcp = compact("mcp", {
	"@modelcontextprotocol/sdk": ["server/mcp.js", "server/stdio.js", "server/streamableHttp.js", "client/stdio.js", "types.js"],
	"jpeg-js": [""], ws: [""], zod: [""],
});
await Promise.all([...compressed, agent, mcp]);
