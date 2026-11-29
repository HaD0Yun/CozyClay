#!/usr/bin/env node
/**
 * The update notice, without the registry.
 *
 * Two things can go wrong here and both are silent in the wild: telling people
 * about a version that is not newer, and hammering registry.npmjs.org on every
 * launch because the cache never takes. So the version compare is exercised
 * directly and every network path runs against a local mock over
 * COZYCLAY_REGISTRY_URL, with a request counter to prove when a fetch did and
 * did not happen. No fixed sleeps, no real network: this passes offline.
 *
 * Run: `npm run test:update-check`.
 */

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { checkForUpdate, compareVersions, updateChecksOn } from "../bin/update-check.mjs";
import { canSelfUpdate, classifyNpmError, isGlobalPackage } from "../bin/update-install.mjs";
import {
	HOSTS, INSTALL_KINDS, installKindFromTelemetry, installKindOf, launchHostOf, launchNotice, resolveInstallKind, telemetryKindOf, updateCommandOf,
} from "../bin/update-kind.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const FAKE_NPM = join(ROOT, "test", "fixtures", "fake-npm.mjs");
const PACKAGE_VERSION = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")).version;

function pass(message) {
	console.log(`PASS ${message}`);
}

const CACHE_TTL_MS = 24 * 60 * 60 * 1000;
const stateDir = mkdtempSync(join(tmpdir(), "cozyclay-update-check-"));
const cacheFile = join(stateDir, "update-check.json");

/* ------------------------------------------------------ the mock npm ---- */

/** What the next GET answers with, and how many GETs there have been. */
const registry = { body: JSON.stringify({ version: "9.9.9" }), status: 200, requests: 0 };

const server = createServer((req, res) => {
	registry.requests += 1;
	res.writeHead(registry.status, { "content-type": "application/json" });
	res.end(registry.body);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const registryUrl = `http://127.0.0.1:${server.address().port}/cozyclay/latest`;

/** A port nobody is listening on, so the fetch is refused rather than slow. */
const deadServer = createServer(() => {});
await new Promise((resolve) => deadServer.listen(0, "127.0.0.1", resolve));
const deadUrl = `http://127.0.0.1:${deadServer.address().port}/cozyclay/latest`;
await new Promise((resolve) => deadServer.close(resolve));

function clearCache() {
	rmSync(cacheFile, { force: true });
}

/** Runs one case with a known registry URL and a fresh request count. */
async function check(currentVersion, { url = registryUrl } = {}) {
	process.env.COZYCLAY_REGISTRY_URL = url;
	registry.requests = 0;
	return await checkForUpdate(currentVersion, stateDir);
}

try {
	/* --------------------------------------------------- compareVersions ---- */

	assert.equal(compareVersions("1.2.3", "1.2.4"), -1);
	assert.equal(compareVersions("1.2.4", "1.2.3"), 1);
	assert.equal(compareVersions("1.2.3", "1.2.3"), 0);
	assert.equal(compareVersions("2.0.0", "1.99.99"), 1);
	assert.equal(compareVersions("1.10.0", "1.9.0"), 1, "10 beats 9 numerically, not alphabetically");
	assert.equal(compareVersions("1.3", "1.3.0"), 0, "a missing patch reads as zero");
	assert.equal(compareVersions("1.3.1", "1.3"), 1);
	pass("compareVersions orders older, newer, and equal releases");

	assert.equal(compareVersions("1.4.0-beta.1", "1.4.0"), -1, "a prerelease loses to its own release");
	assert.equal(compareVersions("1.4.0", "1.4.0-beta.1"), 1);
	assert.equal(compareVersions("1.4.0-beta.1", "1.4.0-beta.1"), 0);
	assert.equal(compareVersions("1.4.0-alpha.1", "1.4.0-beta.1"), -1);
	assert.equal(compareVersions("1.4.0-beta.1", "1.3.9"), 1, "a prerelease still beats an older release");
	pass("compareVersions ranks prereleases below their release and against each other");

	assert.equal(compareVersions("", ""), 0);
	assert.equal(compareVersions("not-a-version", "0.0.0"), -1, "unparseable cores read as 0 and keep their prerelease tag");
	assert.equal(compareVersions("1.x.3", "1.0.3"), 0, "a garbage segment reads as zero rather than NaN");
	assert.equal(compareVersions(" 1.2.3 ", "1.2.3"), 0, "surrounding whitespace is trimmed");
	assert.equal(compareVersions(undefined, "0.0.0"), 0);
	assert.equal(compareVersions(null, "1.0.0"), -1);
	assert.ok(Number.isFinite(compareVersions({}, [])), "non-strings never produce NaN");
	pass("compareVersions survives malformed input without throwing or returning NaN");

	/* ---------------------------------------------------- checkForUpdate ---- */

	clearCache();
	registry.body = JSON.stringify({ version: "9.9.9" });
	assert.equal(await check("1.3.0"), "9.9.9", "a newer registry version is reported");
	assert.equal(registry.requests, 1);
	const written = JSON.parse(readFileSync(cacheFile, "utf8"));
	assert.equal(written.latest, "9.9.9");
	assert.ok(Number.isFinite(written.checkedAt));
	pass("checkForUpdate reports a newer published version and caches it");

	clearCache();
	registry.body = JSON.stringify({ version: "1.3.0" });
	assert.equal(await check("1.3.0"), null, "the same version is not news");
	assert.equal(registry.requests, 1);
	clearCache();
	registry.body = JSON.stringify({ version: "1.2.0" });
	assert.equal(await check("1.3.0"), null, "an older registry version is not news");
	pass("checkForUpdate stays quiet when the registry is level with or behind us");

	clearCache();
	registry.body = JSON.stringify({ version: "9.9.9" });
	await check("1.3.0");
	registry.body = JSON.stringify({ version: "1.0.0" });
	assert.equal(await check("1.3.0"), "9.9.9", "a fresh cache answers without asking the registry");
	assert.equal(registry.requests, 0, "no request within the TTL");
	pass("checkForUpdate serves a cache hit inside the 24h TTL without refetching");

	writeFileSync(cacheFile, JSON.stringify({ latest: "1.0.0", checkedAt: Date.now() - CACHE_TTL_MS - 1000 }));
	registry.body = JSON.stringify({ version: "9.9.9" });
	assert.equal(await check("1.3.0"), "9.9.9", "a stale cache is replaced by a live answer");
	assert.equal(registry.requests, 1);
	assert.equal(JSON.parse(readFileSync(cacheFile, "utf8")).latest, "9.9.9");
	pass("checkForUpdate refetches once the cached entry is older than the TTL");

	writeFileSync(cacheFile, "{ this is not json");
	registry.body = JSON.stringify({ version: "9.9.9" });
	assert.equal(await check("1.3.0"), "9.9.9");
	assert.equal(registry.requests, 1);
	writeFileSync(cacheFile, JSON.stringify({ latest: "9.9.9", checkedAt: "yesterday" }));
	registry.requests = 0;
	assert.equal(await check("1.3.0"), "9.9.9");
	assert.equal(registry.requests, 1, "a cache without a usable timestamp is refetched, not trusted");
	pass("checkForUpdate refetches through a corrupt or timestamp-less cache file");

	clearCache();
	assert.equal(await check("1.3.0", { url: deadUrl }), null, "an unreachable registry says nothing");
	pass("checkForUpdate returns null on an unreachable registry instead of throwing");

	clearCache();
	registry.status = 503;
	registry.body = "upstream is having a day";
	assert.equal(await check("1.3.0"), null);
	assert.equal(existsSync(cacheFile), false, "a failed check must not poison the cache");
	registry.status = 200;
	pass("checkForUpdate returns null on a registry error response and caches nothing");

	clearCache();
	registry.body = "<html>proxy login</html>";
	assert.equal(await check("1.3.0"), null, "an unparseable body is not a version");
	clearCache();
	registry.body = JSON.stringify({ name: "cozyclay" });
	assert.equal(await check("1.3.0"), null, "a payload with no version string is not a version");
	clearCache();
	registry.body = JSON.stringify({ version: 999 });
	assert.equal(await check("1.3.0"), null, "a non-string version is ignored");
	pass("checkForUpdate ignores junk, versionless, and non-string registry payloads");

	clearCache();
	registry.body = JSON.stringify({ version: "9.9.9" });
	assert.equal(await check("1.3.0", { url: "not a url" }), null);
	pass("checkForUpdate returns null when the registry URL itself is unusable");

	/* -------------------------------------------------- classifyNpmError ---- */

	const table = [
		["npm error code EACCES\nnpm error syscall mkdir", null, "permission"],
		["npm ERR! code EPERM", null, "permission"],
		["npm error code ENOTFOUND", null, "network"],
		["npm error code ETIMEDOUT", null, "network"],
		["npm error code ECONNREFUSED", null, "network"],
		["npm error code ECONNRESET", null, "network"],
		["npm error code EAI_AGAIN", null, "network"],
		["npm error code EBADENGINE", null, "node_version"],
		["npm error notsup Not compatible with your version of node/npm: cozyclay@3.9.9", null, "node_version"],
		["", { code: "ENOENT" }, "npm_missing"],
		["npm error code ENOENT\nnpm error syscall open", null, "other"],
		["npm error code E404", null, "other"],
		["something broke", null, "other"],
		["", null, "other"],
		["Error: EACCES: permission denied, mkdir '/usr/local/lib/node_modules'", null, "permission"],
		["", { code: "EACCES" }, "permission"],
		[undefined, undefined, "other"],
	];
	for (const [stderr, spawnError, expected] of table) {
		assert.equal(classifyNpmError(stderr, spawnError), expected, `${JSON.stringify(stderr)} / ${spawnError?.code}`);
	}
	pass(`classifyNpmError maps ${table.length} npm outputs onto the 5 classes`);

	/* ---------------------------------------------- cclay update --check ---- */

	const checkHome = mkdtempSync(join(tmpdir(), "cozyclay-update-cli-"));
	const runCheck = (url, args = ["update", "--check"], home = checkHome) => new Promise((resolve) => {
		execFile(process.execPath, [join(ROOT, "bin", "cozyclay.mjs"), ...args], {
			env: { ...process.env, COZYCLAY_REGISTRY_URL: url, XDG_CONFIG_HOME: home },
			timeout: 8000,
		}, (error, stdout, stderr) => resolve({ code: error ? error.code : 0, stdout, stderr }));
	});
	registry.body = JSON.stringify({ version: "9.9.9" });
	let cli = await runCheck(registryUrl);
	assert.equal(cli.code, 10, cli.stderr);
	assert.match(cli.stdout, new RegExp(`current: ${PACKAGE_VERSION.replaceAll(".", "\\.")}`));
	assert.match(cli.stdout, /latest: 9\.9\.9/);
	assert.match(cli.stdout, /kind: clone/, "a source checkout reports clone");
	assert.match(cli.stdout, /status: outdated/);
	registry.body = JSON.stringify({ version: PACKAGE_VERSION });
	cli = await runCheck(registryUrl);
	assert.equal(cli.code, 0, "--check asks the registry even inside the TTL");
	assert.match(cli.stdout, /status: latest/);
	rmSync(join(checkHome, "cozyclay"), { recursive: true, force: true });
	cli = await runCheck(deadUrl);
	assert.equal(cli.code, 11);
	assert.match(cli.stdout, /latest: unknown/);
	cli = await runCheck(registryUrl, ["update", "--check", "--help"]);
	assert.equal(cli.code, 1, "anything beyond --check is still refused");
	assert.match(cli.stderr, /takes at most one of --check, --off or --on/);
	cli = await runCheck(registryUrl, ["update", "--help"]);
	assert.equal(cli.code, 1);
	// A read-only config dir: the cache write fails, the fetched answer still decides the exit code.
	const readOnlyHome = join(checkHome, "read-only");
	mkdirSync(readOnlyHome);
	chmodSync(readOnlyHome, 0o555);
	registry.body = JSON.stringify({ version: "9.9.9" });
	try {
		cli = await runCheck(registryUrl, ["update", "--check"], readOnlyHome);
	} finally {
		chmodSync(readOnlyHome, 0o755);
	}
	assert.equal(cli.code, 10, `an unwritable cache must not turn a good fetch into unknown: ${cli.stdout}${cli.stderr}`);
	assert.match(cli.stdout, /latest: 9\.9\.9/);
	assert.equal(existsSync(join(readOnlyHome, "cozyclay")), false, "nothing could be written");
	rmSync(checkHome, { recursive: true, force: true });
	pass("cclay update --check exits 10 outdated, 0 latest, 11 unknown, keeps a good fetch when the config dir is read-only, and the guard still rejects other args");

	/* ------------------------------------------- cclay update --off|--on ---- */

	const offHome = mkdtempSync(join(tmpdir(), "cozyclay-update-off-"));
	const offDir = join(offHome, "cozyclay");
	const offState = join(offDir, "state.json");
	const readOffState = () => JSON.parse(readFileSync(offState, "utf8"));
	mkdirSync(offDir);
	writeFileSync(offState, JSON.stringify({ telemetryEnabled: false, starPrompted: true }));
	assert.equal(updateChecksOn(true, {}, offDir), true, "no updateNotice key reads as on");
	cli = await runCheck(registryUrl, ["update", "--off"], offHome);
	assert.equal(cli.code, 0, cli.stderr);
	assert.match(cli.stdout, /^Update notices are off\b.*Undo with `cclay update --on`\.\n$/);
	assert.deepEqual(readOffState(), { telemetryEnabled: false, starPrompted: true, updateNotice: false }, "other keys survive");
	assert.equal(updateChecksOn(true, {}, offDir), false, "the launch reads the switch: no line, no chip, no POST");
	registry.body = JSON.stringify({ version: "9.9.9" });
	cli = await runCheck(registryUrl, ["update", "--check"], offHome);
	assert.equal(cli.code, 10, "--check is an explicit command and still answers while notices are off");
	assert.match(cli.stdout, /latest: 9\.9\.9/);
	for (const args of [["--off", "--on"], ["--foo"], ["--check", "--off"], ["off"]]) {
		cli = await runCheck(registryUrl, ["update", ...args], offHome);
		assert.equal(cli.code, 1, args.join(" "));
		assert.match(cli.stderr, /takes at most one of --check, --off or --on/);
	}
	assert.equal(readOffState().updateNotice, false, "a refused command changes nothing");
	cli = await runCheck(registryUrl, ["update", "--on"], offHome);
	assert.equal(cli.code, 0, cli.stderr);
	assert.match(cli.stdout, /^Update notices are on\b.*Undo with `cclay update --off`\.\n$/);
	assert.equal(readOffState().updateNotice, true);
	assert.equal(updateChecksOn(true, {}, offDir), true, "--on restores the notice");
	assert.equal(updateChecksOn(true, { CI: "true" }, offDir), false, "CI still wins over --on");
	assert.equal(updateChecksOn(false, {}, offDir), false, "--no-update-check still wins over --on");
	writeFileSync(offState, "{not json");
	cli = await runCheck(registryUrl, ["update", "--off"], offHome);
	assert.equal(cli.code, 1, "a corrupt state file is not overwritten");
	assert.match(cli.stderr, /could not save the update setting/);
	assert.equal(readFileSync(offState, "utf8"), "{not json");
	assert.equal(updateChecksOn(true, {}, offDir), true, "a corrupt state file does not silence the notice");
	const freshHome = join(offHome, "fresh");
	cli = await runCheck(registryUrl, ["update", "--off"], freshHome);
	assert.equal(cli.code, 0, "--off creates the config dir");
	assert.deepEqual(JSON.parse(readFileSync(join(freshHome, "cozyclay", "state.json"), "utf8")), { updateNotice: false });
	rmSync(offHome, { recursive: true, force: true });
	pass("cclay update --off|--on toggle updateNotice in the state file, --check still answers, and the guard takes exactly one flag");

	/* ----------------------------------------------------- canSelfUpdate ---- */

	const npmHome = mkdtempSync(join(tmpdir(), "cozyclay-npm-root-"));
	const globalRoot = join(npmHome, "lib", "node_modules");
	mkdirSync(join(globalRoot, "cozyclay"), { recursive: true });
	const elsewhere = join(npmHome, "project", "node_modules", "cozyclay");
	mkdirSync(elsewhere, { recursive: true });
	const readOnlyRoot = join(npmHome, "ro", "node_modules");
	mkdirSync(join(readOnlyRoot, "cozyclay"), { recursive: true });
	chmodSync(join(readOnlyRoot, "cozyclay"), 0o555);
	process.env.COZYCLAY_NPM_BIN = FAKE_NPM;
	try {
		process.env.FAKE_NPM_ROOT = globalRoot;
		const inRoot = canSelfUpdate({ pkgRoot: join(globalRoot, "cozyclay"), platform: "darwin" });
		assert.equal(await inRoot, true, "the package npm root -g names, writable");
		assert.equal(canSelfUpdate({ pkgRoot: join(globalRoot, "cozyclay"), platform: "darwin" }), inRoot, "computed once, then cached");
		assert.equal(await canSelfUpdate({ pkgRoot: elsewhere, platform: "darwin" }), false, "a project-local install is not the global one");
		assert.equal(await canSelfUpdate({ pkgRoot: join(globalRoot, "cozyclay"), platform: "win32" }), false, "Windows is out of U1 scope");
		assert.equal(await canSelfUpdate({ pkgRoot: join(globalRoot, "cozyclay"), platform: "darwin", npmBin: join(npmHome, "no-npm") }), false, "no npm, no self-update");
		process.env.FAKE_NPM_ROOT = readOnlyRoot;
		// root ignores W_OK bits, so only a normal user can see the read-only case.
		if (process.getuid?.() !== 0) assert.equal(await canSelfUpdate({ pkgRoot: join(readOnlyRoot, "cozyclay"), platform: "darwin" }), false, "a read-only global folder needs the copied command");
	} finally {
		delete process.env.COZYCLAY_NPM_BIN;
		delete process.env.FAKE_NPM_ROOT;
		chmodSync(join(readOnlyRoot, "cozyclay"), 0o755);
		rmSync(npmHome, { recursive: true, force: true });
	}
	pass("canSelfUpdate is true only for a writable package at <npm root -g>/cozyclay off Windows");

	/* ------------------------------- a failed npm root -g is not kept (#1413) ---- */

	const coldHome = mkdtempSync(join(tmpdir(), "cozyclay-npm-cold-"));
	const coldRoot = join(coldHome, "lib", "node_modules");
	mkdirSync(join(coldRoot, "cozyclay"), { recursive: true });
	process.env.COZYCLAY_NPM_BIN = FAKE_NPM;
	try {
		// FAKE_NPM_ROOT empty: npm prints nothing, the way a lookup that failed or timed out reads.
		process.env.FAKE_NPM_ROOT = "";
		assert.equal(await canSelfUpdate({ pkgRoot: join(coldRoot, "cozyclay"), platform: "darwin" }), false, "no answer from npm: no one-click for now");
		assert.equal(await isGlobalPackage(join(coldRoot, "cozyclay"), "darwin"), null, "no answer is null, not false");
		process.env.FAKE_NPM_ROOT = coldRoot;
		assert.equal(await canSelfUpdate({ pkgRoot: join(coldRoot, "cozyclay"), platform: "darwin" }), true, "the next poll asks npm again and gets one-click");
		assert.equal(await isGlobalPackage(join(coldRoot, "cozyclay"), "darwin"), true);
		assert.equal(await isGlobalPackage(join(npmHome, "elsewhere"), "darwin"), false);
	} finally {
		delete process.env.COZYCLAY_NPM_BIN;
		delete process.env.FAKE_NPM_ROOT;
		rmSync(coldHome, { recursive: true, force: true });
	}
	assert.match(readFileSync(join(ROOT, "bin", "update-install.mjs"), "utf8"), /const ROOT_TIMEOUT_MS = 15_000;/, "npm root -g gets 15 s, enough for a cold npm start");
	pass("a failed npm root -g is not cached: the next canSelfUpdate asks again; the lookup timeout is 15 s");

	/* ---------------------------------------- install kind by path (#1413) ---- */

	const none = () => false;
	const kindOf = (pkgRoot, over = {}) => installKindOf(pkgRoot, { env: {}, platform: "darwin", execPath: "/usr/local/bin/node", exists: none, read: () => { throw new Error("ENOENT"); }, ...over });
	const project = (deps) => () => JSON.stringify({ name: "my-film", dependencies: deps });
	const kindRows = [
		["clone", "/home/a/src/CozyClay", { exists: (path) => path === "/home/a/src/CozyClay/.git" }, "clone"],
		["npx cache", "/home/a/.npm/_npx/0a1b2c/node_modules/cozyclay", {}, "npx"],
		["npx cache on Windows", "C:\\Users\\a\\AppData\\Local\\npm-cache\\_npx\\0a1b\\node_modules\\cozyclay", { platform: "win32", execPath: "C:\\Program Files\\nodejs\\node.exe" }, "npx"],
		["global next to this node", "/usr/local/lib/node_modules/cozyclay", {}, "global"],
		["global under npm's prefix env", "/home/a/.npm-global/lib/node_modules/cozyclay", { env: { npm_config_global_prefix: "/home/a/.npm-global" } }, "global"],
		["global on Windows", "C:\\Users\\a\\AppData\\Roaming\\npm\\node_modules\\cozyclay", { platform: "win32", execPath: "C:\\Program Files\\nodejs\\node.exe", env: { APPDATA: "C:\\Users\\a\\AppData\\Roaming" } }, "global"],
		["npm install -g lifecycle", "/opt/x/node_modules/cozyclay", { env: { npm_config_global: "true" } }, "global"],
		["project-local install", "/home/a/film/node_modules/cozyclay", { read: project({ cozyclay: "^3.3.0" }) }, "local"],
		["project-local devDependency", "/home/a/film/node_modules/cozyclay", { read: () => JSON.stringify({ devDependencies: { cozyclay: "3.3.5" } }) }, "local"],
		["node_modules whose project does not list it", "/home/a/film/node_modules/cozyclay", { read: project({ react: "19" }) }, "other"],
		["pnpm dlx", "/home/a/.cache/pnpm/dlx/abc/node_modules/.pnpm/cozyclay@3.3.5/node_modules/cozyclay", {}, "other"],
		["bunx", "/tmp/bunx-501-cozyclay@latest/node_modules/cozyclay", {}, "other"],
		["packaged copy (store)", "C:\\Program Files\\WindowsApps\\CozyClay_1.0_x64__id\\app\\node_modules\\cozyclay", { platform: "win32", execPath: "C:\\Program Files\\WindowsApps\\CozyClay_1.0_x64__id\\node\\node.exe" }, "other"],
		["a folder outside node_modules", "/opt/cozyclay", {}, "other"],
	];
	for (const [name, path, over, expected] of kindRows) assert.equal(kindOf(path, over), expected, name);
	assert.deepEqual(INSTALL_KINDS, ["clone", "npx", "global", "local", "other"]);
	// Telemetry keeps today's mapping: anything in node_modules that is not _npx reads as global.
	for (const [path, expected] of [
		["/home/a/.npm/_npx/0a1b2c/node_modules/cozyclay", "npx"], ["/usr/local/lib/node_modules/cozyclay", "global"], ["/home/a/film/node_modules/cozyclay", "global"],
		["/home/a/.cache/pnpm/dlx/abc/node_modules/.pnpm/cozyclay@3.3.5/node_modules/cozyclay", "global"], ["/opt/cozyclay", "npx"],
	]) assert.equal(telemetryKindOf(path, {}, false), expected, path);
	assert.equal(telemetryKindOf("/opt/cozyclay", {}, true), "clone");
	assert.deepEqual(["clone", "npx", "global"].map(installKindFromTelemetry), ["clone", "npx", "global"]);
	// "other" inside node_modules asks npm once; a failed answer is not kept.
	let asks = 0, answer = null;
	const isGlobal = async () => { asks += 1; return answer; };
	const brewPath = "/opt/homebrew/lib/node_modules/cozyclay";
	assert.equal(await resolveInstallKind(brewPath, { env: {}, platform: "darwin", execPath: "/opt/homebrew/Cellar/node/24.0.0/bin/node", exists: none, isGlobal }), "other", "npm did not answer");
	answer = true;
	assert.equal(await resolveInstallKind(brewPath, { env: {}, platform: "darwin", execPath: "/opt/homebrew/Cellar/node/24.0.0/bin/node", exists: none, isGlobal }), "global", "a prefix the path cannot show is global once npm root -g says so");
	assert.equal(await resolveInstallKind(brewPath, { isGlobal }), "global");
	assert.equal(asks, 2, "a good answer is kept");
	assert.equal(await resolveInstallKind("/home/b/.npm/_npx/1/node_modules/cozyclay", { isGlobal }), "npx");
	assert.equal(asks, 2, "a kind the path decides never runs npm");
	pass(`installKindOf tells ${kindRows.length} install paths apart (clone, npx, global, local, other); telemetry keeps {npx, global, clone}`);

	/* -------------------------------------- host hint and the launch line ---- */

	assert.equal(launchHostOf(["--via", "installer", "--no-open"], {}), "installer");
	assert.equal(launchHostOf(["--via=store"], {}), "store");
	assert.equal(launchHostOf(["--via", "INSTALLER"], {}), "installer");
	assert.equal(launchHostOf(["--via", "site"], {}), "none");
	assert.equal(launchHostOf([], {}), "none");
	assert.equal(launchHostOf(["--via", "installer"], { COZYCLAY_DESKTOP: "1" }), "desktop");
	assert.deepEqual(HOSTS, ["none", "installer", "desktop", "store"]);
	const line = (install, host) => launchNotice("9.9.9", "3.1.4", install, host);
	assert.equal(line("clone"), "cozyclay 9.9.9 is available (you have 3.1.4). Run: git pull", "a clone is told git pull, not npm install -g");
	assert.equal(line("global"), "cozyclay 9.9.9 is available (you have 3.1.4). Run: npm install -g cozyclay@latest");
	assert.equal(line("npx"), "cozyclay 9.9.9 is available (you have 3.1.4). Quit this one, then run: npx cozyclay@latest");
	assert.match(line("local"), /In the project folder that has CozyClay installed, run: npm update cozyclay$/);
	assert.match(line("other"), /Start CozyClay again the way you installed it, with cozyclay@latest in place of cozyclay\.$/);
	for (const host of ["installer", "desktop"]) assert.match(line("npx", host), /Close CozyClay and open it again to get it\.$/, `${host}: no terminal command`);
	assert.match(line("other", "store"), /Update CozyClay in the store you installed it from\.$/);
	for (const host of ["installer", "desktop", "store"]) assert.doesNotMatch(line("npx", host), /npm|npx/, host);
	assert.deepEqual(["clone", "npx", "global", "local", "other"].map((kind) => updateCommandOf(kind)), ["git pull", "npx cozyclay@latest", "npm install -g cozyclay@latest", "npm update cozyclay", null]);
	assert.equal(updateCommandOf("global", "installer"), null, "a host start has no command to copy");
	pass("host hint from --via installer|store and COZYCLAY_DESKTOP; the launch line names the step for each kind and host");

	console.log("all Cozy Clay update-check checks PASS");
} finally {
	delete process.env.COZYCLAY_REGISTRY_URL;
	await new Promise((resolve) => server.close(resolve));
	rmSync(stateDir, { recursive: true, force: true });
}
