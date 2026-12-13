// No signing tools or GPU are needed for the packager tests. Also check real bundles when
// invoked with their paths, e.g. node test/verify-app-package.mjs dist-app/CozyClay.app.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { checkDownload } from "./app-download.mjs";
import { checkRuntime } from "./app-runtime.mjs";
import { publishBundle } from "../tools/app/resources.mjs";
import { writeNotices } from "../tools/app/notices.mjs";

await checkDownload();

const mac = "aarch64-apple-darwin", win = "x86_64-pc-windows-msvc";
const text = path => readFileSync(path, "utf8");
const work = mkdtempSync(join(tmpdir(), "cozyclay-app-test-"));
try {
	const previous = join(work, "CozyClay"), program = "CozyClay.exe";
	const build = fn => publishBundle(work, "CozyClay", program, fn);
	mkdirSync(previous);
	assert.throws(() => build(() => assert.fail("must never start")), /unrelated folder/);
	writeFileSync(join(previous, program), "original");
	assert.throws(() => build(() => { throw new Error("install failed"); }), /install failed/);
	assert.throws(() => build(() => {}), /Missing CozyClay.exe/);
	assert.equal(text(join(previous, program)), "original");
	build(next => {
		mkdirSync(next);
		writeFileSync(join(next, program), "updated");
	});
	assert.equal(text(join(previous, program)), "updated");
	assert.deepEqual(readdirSync(work), ["CozyClay"]);

	const crate = (name, license) => {
		const dir = join(work, name);
		mkdirSync(dir);
		writeFileSync(join(dir, "LICENSE"), `record for ${name}`);
		return { name, version: "0.2.0", license, manifest_path: join(dir, "Cargo.toml") };
	};
	const option = crate("option-ext", "MPL-2.0"), data = crate("icu_properties", "Unicode-3.0");
	writeFileSync(join(dirname(option.manifest_path), "lib.rs"), "// upstream source");
	for (const target of [mac, win]) {
		const dir = join(work, target);
		mkdirSync(dir);
		writeNotices(dir, target, target === mac ? [option, data] : [data]);
		const notice = text(join(dir, "THIRD_PARTY_NOTICES.txt"));
		assert.match(notice, /record for icu_properties/);
		assert.ok(notice.includes("https://crates.io/crates/icu_properties/0.2.0"));
		assert.equal(notice.includes("MPL-2.0"), target === mac);
		const source = join(dir, "sources/option-ext-0.2.0/lib.rs");
		assert.equal(existsSync(source), target === mac);
		if (target === mac) assert.equal(text(source), "// upstream source");
	}
	assert.throws(() => writeNotices(work, win, [option]), /Review option-ext/);
	assert.throws(() => writeNotices(work, mac, [{ ...option, version: "0.3.0" }]), /Review option-ext/);
	assert.throws(() => writeNotices(work, mac, [{ ...option, name: "other" }]), /Review other/);
	rmSync(join(dirname(data.manifest_path), "LICENSE"));
	assert.throws(() => writeNotices(work, win, [data]), /Missing licence/);
} finally {
	rmSync(work, { recursive: true, force: true });
}
console.log("PASS desktop packaging preserves the previous app and limits licences by target and version");

const systemNode = process.argv.includes("--system-node");
for (const folder of process.argv.slice(2).filter(value => value !== "--system-node")) {
	const app = resolve(folder), windows = !app.endsWith(".app");
	const root = windows ? app : join(app, "Contents");
	const resources = join(root, "Resources"), studio = join(resources, "studio");
	const notice = text(join(resources, "THIRD_PARTY_NOTICES.txt"));
	const target = notice.split("\n")[0].split(" ").at(-1);
	assert.equal(target.includes("-windows-"), windows);
	const os = windows ? "win32" : "darwin";
	const ext = windows ? ".exe" : "";
	const required = [
		...(windows ? ["CozyClay.exe", "WebView2Loader.dll"] : ["MacOS/cozyclay-app", "Info.plist", "Resources/CozyClay.icns"]),
		...(systemNode ? [] : ["Resources/runtime/node" + ext]),
		"Resources/studio/dist/app/index.html", "Resources/studio/dist/workflow/index.html",
		"Resources/studio/src/kernel/viewport/cc_viewport_bg.wasm.br",
		"Resources/studio/bin/cozyclay.mjs", "Resources/studio/mcp/node_modules/@modelcontextprotocol/sdk/package.json",
		"Resources/studio/dist-runtime/claude-agent-sdk/sdk.mjs",
		"Resources/studio/node_modules/THIRD_PARTY_NOTICES.txt", "Resources/studio/mcp/node_modules/THIRD_PARTY_NOTICES.txt",
	];
	for (const path of required) assert.ok(statSync(join(root, path)).size > 0, path);
	assert.equal(JSON.parse(text(join(studio, "package.json"))).name, "cozyclay");
	assert.equal(existsSync(join(resources, "runtime/node" + ext)), !systemNode);
	assert.equal(existsSync(join(studio, "src/App.jsx")), false);
	assert.equal(existsSync(join(studio, "dist/media")), false);
	assert.equal(existsSync(join(studio, "src/kernel/cc-kernel.wasm.br")), false);
	await checkRuntime(app, studio, !systemNode && process.platform === os ? join(resources, "runtime/node" + ext) : process.execPath);
	assert.match(notice, /UNICODE LICENSE V3/i);
	assert.match(notice, /https:\/\/crates.io\/crates\/icu_properties\//);
	assert.equal(notice.includes("option-ext 0.2.0  MPL-2.0"), !windows);
	assert.equal(existsSync(join(resources, "sources/option-ext-0.2.0/src/lib.rs")), !windows);
	console.log(`PASS packaged desktop resources for ${target}`);
}
