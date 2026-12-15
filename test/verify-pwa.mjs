import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const pass = (message) => {
	console.log(`PASS ${message}`);
};

const manifest = JSON.parse(readFileSync("public/manifest.webmanifest", "utf8"));
assert.equal(manifest.name, "Cozy Clay");
assert.equal(manifest.start_url, "/app/");
assert.equal(manifest.scope, "/app/");
assert.equal(manifest.display, "standalone");
assert.equal(manifest.lang, "en");
pass("manifest launches the Cozy Clay studio at /app/");
const iconsBySize = new Map(manifest.icons.map((icon) => [icon.sizes, icon]));
assert.equal(iconsBySize.get("192x192")?.type, "image/png");
assert.equal(iconsBySize.get("512x512")?.type, "image/png");
assert.ok(manifest.icons.some((icon) => icon.sizes === "512x512" && icon.purpose === "any"));
assert.ok(manifest.icons.some((icon) => icon.purpose === "maskable"));
for (const icon of manifest.icons) {
	const path = `public/${icon.src.replace(/^\.\//, "")}`;
	assert.ok(existsSync(path), `${icon.src} is missing`);
	const bytes = readFileSync(path);
	assert.equal(bytes.toString("ascii", 1, 4), "PNG", `${icon.src} is not a PNG`);
	const [width, height] = icon.sizes.split("x").map(Number);
	assert.equal(bytes.readUInt32BE(16), width, `${icon.src} width`);
	assert.equal(bytes.readUInt32BE(20), height, `${icon.src} height`);
}
pass("manifest exposes installable 192px, 512px and maskable PNG icons");
const index = readFileSync("dist/site/app/index.html", "utf8");
// #972: browser page translation crashes the React tree (NotFoundError); the
// studio has its own en / ko / zh UI, the landing page stays translatable.
assert.match(index, /<html[^>]*\btranslate="no"/);
assert.match(index, /<meta name="google" content="notranslate" \/>/);
assert.doesNotMatch(readFileSync("index.html", "utf8"), /notranslate|translate="no"/);
assert.equal(index, readFileSync("dist/site/scene/index.html", "utf8"));
assert.ok(existsSync("dist/site/scene/content.js"));
assert.ok(!existsSync("dist/site/models"));
assert.ok(!existsSync("dist/site/lowvis"));
assert.ok(!existsSync("dist/site/workflow"));
assert.ok(!readFileSync("dist/scene-node/scene/index.html", "utf8").includes("register-sw.js"));
pass("studio opts out of browser page translation; landing does not");
assert.match(index, /<html lang="ko"[ >]/);
assert.match(index, /rel="manifest" href="\/manifest\.webmanifest"/);
assert.match(index, /name="theme-color" content="#0a0a0a"/);
assert.match(index, /rel="apple-touch-icon"/);
pass("document metadata advertises the manifest, theme and Apple icon");
assert.ok(index.includes("/register-sw.js"));
assert.ok(readFileSync("dist/site/register-sw.js", "utf8").includes("serviceWorker.register("));
const worker = readFileSync("dist/site/sw.js", "utf8");
assert.ok(!worker.includes("__SCENE_REVISION__"));
for (const text of ['addEventListener("install"', 'addEventListener("activate"', 'addEventListener("fetch"', "SKIP_WAITING", 'request.headers.has("range")']) {
	assert.ok(worker.includes(text), `sw.js lacks ${text}`);
}
assert.match(worker, /status:\s*206/);
pass("service worker registers install, activation, offline fetch, range requests and update handling");

function simulateWorkerInstall(missingPath = null) {
	const listeners = new Map();
	const scope = {
		location: new URL("https://example.test/sw.js"),
		clients: { claim: async () => {} },
		skipWaiting: async () => {},
		addEventListener(type, handler) {
			listeners.set(type, handler);
		},
	};
	const cache = { put: async () => {} };
	runInNewContext(worker, {
		self: scope,
		caches: {
			open: async () => cache,
			keys: async () => [],
			delete: async () => true,
			match: async () => null,
		},
		fetch: async (input) => {
			const url = new URL(String(input), scope.location.href);
			if (missingPath && url.pathname.endsWith(missingPath)) return new Response("missing", { status: 404 });
			if (url.pathname === "/app/" || url.pathname === "/app/index.html") {
				return new Response('<link rel="manifest" href="/manifest.webmanifest"><script src="/assets/app.js"></script>');
			}
			return new Response("asset");
		},
		Response,
		URL,
		console,
	});
	let installed = null;
	listeners.get("install")({
		waitUntil(promise) {
			installed = promise;
		},
	});
	return installed;
}

await assert.doesNotReject(simulateWorkerInstall());
await assert.rejects(simulateWorkerInstall("fonts/inter-latin.woff2"), /Required offline asset failed/);
await assert.rejects(simulateWorkerInstall("scene/content.js"), /Required offline asset failed/);
pass("installation fails fast when a required offline asset is missing");
const vite = readFileSync("vite.config.js", "utf8");
assert.match(vite, /base:\s*"\/"/);
pass("root Vite base keeps studio assets reachable from /app/");
console.log("all Cozy Clay PWA checks PASS");
