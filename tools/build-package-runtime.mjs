// Package-only files stay outside the static site. Keep the official SDK wrapper intact,
// including its two release manifests, without installing a platform binary for every user.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const runtime = join(root, "dist-runtime");
const source = dirname(fileURLToPath(import.meta.resolve("@anthropic-ai/claude-agent-sdk")));
const sdk = join(runtime, "claude-agent-sdk");
mkdirSync(sdk, { recursive: true });
for (const name of ["sdk.mjs", "LICENSE.md", "README.md", "manifest.json", "manifest.zst.json"]) {
	copyFileSync(join(source, name), join(sdk, name));
}

// The website uses Vite's hashed path. The installed launcher serves it
// from the same module Node and the isolated MCP runtime read from disk.
const dir = join(root, "dist/assets");
const path = "viewport/cc_viewport_bg.wasm";
const matches = readdirSync(dir).filter(file => /^cc_viewport_bg-[\w-]+\.wasm$/.test(file));
if (matches.length !== 1 || !readFileSync(join(root, "src/kernel", path)).equals(readFileSync(join(dir, matches[0])))) {
	throw new Error(`Built asset does not match src/kernel/${path}`);
}
writeFileSync(join(runtime, "wasm.json"), JSON.stringify({ [path]: matches[0] }) + "\n");
