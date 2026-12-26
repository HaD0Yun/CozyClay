#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { computePackageDigest } from "../bin/package-signature.mjs";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const packageRoot = fileURLToPath(new URL("..", import.meta.url));
// CI has no signing key: --imports-only skips only signature authentication.
const importsOnly = process.argv.includes("--imports-only");
const temporaryRoot = mkdtempSync(join(tmpdir(), "cozyclay-package-check-"));
const extractionRoot = join(temporaryRoot, "extracted");
// Static, side-effect and dynamic imports with a relative specifier.
const RELATIVE_IMPORT = /(?:\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)["'](\.\.?\/[^"']+)["']/g;

function* modulesUnder(dir) {
	if (!existsSync(dir)) return;
	for (const entry of readdirSync(dir, { withFileTypes: true })) {
		if (entry.name === "node_modules") continue;
		const path = join(dir, entry.name);
		if (entry.isDirectory()) yield* modulesUnder(path);
		else if (entry.name.endsWith(".mjs")) yield path;
	}
}

// Every relative import of a shipped bin/ module must resolve inside the
// tarball: a dev checkout has every file, an npm install only what `files` lists.
function missingImports(packedRoot) {
	const missing = [];
	for (const file of modulesUnder(join(packedRoot, "bin"))) {
		for (const [, specifier] of readFileSync(file, "utf8").matchAll(RELATIVE_IMPORT)) {
			const target = resolve(dirname(file), specifier);
			if (!existsSync(target)) missing.push(`${relative(packedRoot, file)} imports ${specifier} (${relative(packedRoot, target)} is not in the tarball)`);
		}
	}
	return missing;
}

function verifyScene(root) {
	const meta = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
	if (Object.keys(meta.dependencies ?? {}).length) throw new Error("The local scene launcher must work without runtime dependencies.");
	for (const path of ["src", "tools", "mcp", "bin/agent", "dist/site", "dist/models", "dist/media", "dist/scene-node/models"]) {
		if (existsSync(join(root, path))) throw new Error("Unexpected package contents: " + path);
	}
	const editor = join(root, "dist", "scene-node");
	for (const path of ["scene/index.html", "scene/content.js", "icons/icon-192.png"]) {
		if (!existsSync(join(editor, path))) throw new Error("Missing built scene file: " + path);
	}
	for (const path of [
		"plugins/cozyclay/skills/cozyclay-previs/SKILL.md",
		"plugins/cozyclay/skills/cozyclay-mcp/SKILL.md",
	]) {
		if (!existsSync(join(root, path))) throw new Error("Missing packaged skill file: " + path);
	}
	// Clients keep an installed plugin until its version changes.
	for (const host of [".claude-plugin", ".codex-plugin"]) {
		const { version } = JSON.parse(readFileSync(join(packageRoot, "plugins", "cozyclay", host, "plugin.json"), "utf8"));
		if (version !== meta.version) throw new Error("plugins/cozyclay/" + host + "/plugin.json is " + version + ", the package is " + meta.version + ".");
	}
	const html = readFileSync(join(editor, "scene", "index.html"), "utf8");
	for (const [, path] of html.matchAll(/(?:src|href)="\/([^"]+)"/g)) {
		if (!existsSync(join(editor, path))) throw new Error("Missing scene asset: " + path);
	}
	if (computePackageDigest(root) !== computePackageDigest(packageRoot)) throw new Error("Published files differ from the files used for signing.");
	console.log("package scene and unsigned digest PASS");
}

function verifyRootReadme(packedRoot) {
	const rootEntries = readdirSync(packedRoot);
	if (!rootEntries.includes("README.md")) {
		throw new Error("npm tarball is missing package/README.md at root");
	}
	const extraReadmes = rootEntries.filter((name) => name !== "README.md" && /^readme\..+\.md$/i.test(name));
	if (extraReadmes.length > 0) {
		throw new Error(`npm tarball carries localized root README files: ${extraReadmes.map((name) => `package/${name}`).join(", ")} (move localized READMEs under docs/i18n/ so npmjs.com displays package/README.md)`);
	}
	console.log("package tarball README PASS (package/README.md present at root and zero package/README.*.md files)");
}

async function verifySignature(packedRoot) {
	const metadataPath = join(packedRoot, "package.json");
	const markerPath = join(packedRoot, "dist", "cozyclay-package.json");
	const signatureModulePath = join(packedRoot, "bin", "package-signature.mjs");
	if (!existsSync(metadataPath) || !existsSync(markerPath) || !existsSync(signatureModulePath)) {
		throw new Error("npm tarball is missing package metadata or its signature marker");
	}
	const metadata = JSON.parse(readFileSync(metadataPath, "utf8"));
	const { verifyPackageMarker } = await import(pathToFileURL(signatureModulePath).href);
	if (!verifyPackageMarker(markerPath, packedRoot, metadata)) {
		throw new Error("npm tarball signature digest does not match the files npm ships");
	}
	console.log(`package tarball signature PASS (${metadata.name}@${metadata.version})`);
}

try {
	mkdirSync(extractionRoot);
	const npm = process.env.npm_execpath;
	execFileSync(npm ? process.execPath : "npm", [
		...(npm ? [npm] : []),
		"pack",
		"--ignore-scripts",
		"--pack-destination", temporaryRoot,
	], { cwd: packageRoot, stdio: "pipe" });

	const tarball = readdirSync(temporaryRoot)
		.filter((entry) => entry.endsWith(".tgz"))
		.map((entry) => join(temporaryRoot, entry))[0];
	if (!tarball) throw new Error("npm pack did not produce a tarball");
	execFileSync("tar", ["-xzf", tarball, "-C", extractionRoot]);

	const packedRoot = join(extractionRoot, "package");
	const missing = missingImports(packedRoot);
	if (missing.length > 0) throw new Error(`npm tarball is missing modules its bin/ code imports:\n  ${missing.join("\n  ")}`);
	console.log("package tarball imports PASS (every relative import in bin/ resolves inside the tarball)");
	verifyRootReadme(packedRoot);
	verifyScene(packedRoot);
	if (!importsOnly) await verifySignature(packedRoot);
} finally {
	rmSync(temporaryRoot, { recursive: true, force: true });
}
