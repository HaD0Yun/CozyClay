const CACHE_PREFIX = "cozyclay-pwa-";
// Bump on any change to what CORE_ASSETS resolves to. The icons are cached
// here, so a client on an older cache keeps serving the previous favicon from
// disk no matter what the server sends.
// v3: app shell moved from "/" to "/app/".
// v4: icons redrawn from the CozyClay mark.
// v5: tab icons cut to a circle so they stop reading as a sticker.
// v6: Google-sized frog set — 192 PNG first, ico frames 48/96/192.
// v6 also: hosted demo and ticket pages are network-only; never freeze queue state.
// v7: force-refresh the asset cache — v6 clients were holding a stale app shell
// (the html-flex crash-screen regression) and never re-fetching it.
// v8: CozyClay 3 drops the shipped walk clip (motion is compiled in the studio).
// v9: start-screen template thumbnails (public/thumbs, tools/render-start-thumbs.mjs).
// v10: the City Block starter and its thumbnails are removed.
// v11: the rig character model is made in the page; its two model files are gone.
// v12: the favicon, app icons and site mark are replaced by the rendered frog at the same URLs.
const CACHE_NAME = `${CACHE_PREFIX}v12`;
// The installable app is the studio, not the landing page.
const APP_SHELL = "/app/";
const CORE_ASSETS = [
	APP_SHELL,
	"/app/index.html",
	"./manifest.webmanifest",
	"./icons/icon-192.png",
	"./icons/icon-512.png",
	"./icons/icon-maskable-512.png",
	"./icons/apple-touch-icon.png",
	"./favicon.ico",
	"./fonts/inter-latin.woff2",
	"./thumbs/blank-stage-light.webp",
	"./thumbs/blank-stage-dark.webp",
];

// A precached asset must arrive whole; a broken install is better than an
// offline studio that is missing a file.
function cacheRequired(cache, request, response) {
	if (!response.ok || response.type === "opaque") {
		return Promise.reject(new Error(`Required offline asset failed: ${request.url || request}`));
	}
	return cache.put(request, response.clone()).then(() => response);
}

// Cache the scripts and styles the app shell points at (their names carry a build hash).
async function cacheBuiltAssets(cache) {
	const response = await fetch(APP_SHELL, { cache: "reload" });
	if (!response.ok) throw new Error("Required offline app shell failed");
	await cache.put(APP_SHELL, response.clone());
	const html = await response.text();
	const urls = new Set();
	for (const match of html.matchAll(/\b(?:src|href)="([^"]+)"/g)) {
		const url = new URL(match[1], self.location.href);
		if (url.origin === self.location.origin) urls.add(url.href);
	}
	await Promise.all([...urls].map(async (href) => cacheRequired(cache, href, await fetch(href, { cache: "reload" }))));
}

self.addEventListener("install", (event) => {
	event.waitUntil((async () => {
		const cache = await caches.open(CACHE_NAME);
		await Promise.all(CORE_ASSETS.map(async (asset) => cacheRequired(cache, asset, await fetch(asset, { cache: "reload" }))));
		await cacheBuiltAssets(cache);
	})());
});

self.addEventListener("activate", (event) => {
	event.waitUntil((async () => {
		const names = await caches.keys();
		await Promise.all(names.filter((name) => name.startsWith(CACHE_PREFIX) && name !== CACHE_NAME).map((name) => caches.delete(name)));
		await self.clients.claim();
	})());
});

// The page asks for the waiting worker to take over once the user accepts the update.
self.addEventListener("message", (event) => {
	if (event.data?.type === "SKIP_WAITING") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
	const request = event.request;
	const url = new URL(request.url);
	// Landing-page playground presets are edited in place (a cache-first hit would pin the first version a visitor saw).
	// Model weights have their own hash-checked cache; a copy here doubles the storage and turns a 404 into "offline".
	if (url.pathname.startsWith("/scenes/") || url.pathname.endsWith(".onnx")) return;
	if (request.method !== "GET") return;
	if (url.origin !== self.location.origin) return;
	// Media elements ask for byte ranges; answer them from the network, or slice the cached copy offline.
	if (request.headers.has("range")) {
		event.respondWith((async () => {
			try {
				return await fetch(request);
			} catch {
				const cached = await caches.match(url.href);
				if (!cached) return new Response(null, { status: 504 });
				const range = /^bytes=(\d+)-(\d*)$/.exec(request.headers.get("range") || "");
				if (!range) return cached;
				const bytes = new Uint8Array(await cached.arrayBuffer());
				const total = bytes.length;
				const start = Number(range[1]);
				const end = range[2] ? Math.min(Number(range[2]), total - 1) : total - 1;
				const body = bytes.slice(start, end + 1);
				return new Response(body, {
					status: 206,
					headers: {
						"accept-ranges": "bytes",
						"content-length": String(body.length),
						"content-range": `bytes ${start}-${end}/${total}`,
						"content-type": cached.headers.get("content-type") || "application/octet-stream",
					},
				});
			}
		})());
		return;
	}
	// Pages are network-first so a deploy shows up on the next load; the cache covers offline.
	if (request.mode === "navigate") {
		event.respondWith((async () => {
			const cache = await caches.open(CACHE_NAME);
			try {
				return await cacheRequired(cache, request, await fetch(request));
			} catch {
				return (await cache.match(request)) || (await cache.match(APP_SHELL)) || (await cache.match("/app/index.html"));
			}
		})());
		return;
	}
	// Everything else of this origin is cache-first.
	event.respondWith((async () => {
		const cached = await caches.match(request);
		if (cached) return cached;
		const cache = await caches.open(CACHE_NAME);
		return cacheRequired(cache, request, await fetch(request));
	})());
});
