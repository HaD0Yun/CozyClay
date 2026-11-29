// Analytics relay (#1406). Same contract as PostHog's managed proxy: every path is forwarded to
// PostHog US Cloud as is. Static SDK files come from the asset host. Cookies are dropped and the
// caller's IP is passed on so PostHog can still resolve the country, as it did through the old proxy.
const API_HOST = "us.i.posthog.com";
const ASSET_HOST = "us-assets.i.posthog.com";

export function upstreamUrl(url) {
	const host = url.pathname.startsWith("/static/") ? ASSET_HOST : API_HOST;
	return `https://${host}${url.pathname}${url.search}`;
}

export function upstreamHeaders(request) {
	const headers = new Headers(request.headers);
	headers.delete("cookie");
	headers.delete("host");
	const ip = request.headers.get("CF-Connecting-IP");
	if (ip) headers.set("X-Forwarded-For", ip);
	return headers;
}

export default {
	async fetch(request, env, ctx) {
		const url = new URL(request.url);
		if (url.pathname === "/") return new Response("ok", { headers: { "content-type": "text/plain" } });
		const init = { method: request.method, headers: upstreamHeaders(request), redirect: "manual" };
		if (request.method !== "GET" && request.method !== "HEAD") init.body = request.body;
		const target = upstreamUrl(url);
		if (url.pathname.startsWith("/static/") && request.method === "GET") {
			const cache = caches.default, hit = await cache.match(request);
			if (hit) return hit;
			const response = await fetch(target, init);
			if (response.ok) ctx.waitUntil(cache.put(request, response.clone()));
			return response;
		}
		return fetch(target, init);
	},
};
