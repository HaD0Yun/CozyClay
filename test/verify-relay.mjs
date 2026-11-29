// The analytics relay (workers/relay, #1406) forwards to PostHog US Cloud unchanged: SDK files from
// the asset host, everything else from the API host; cookies dropped, the caller's IP passed on.
import assert from "node:assert/strict";
import { upstreamHeaders, upstreamUrl } from "../workers/relay/src/index.js";

assert.equal(upstreamUrl(new URL("https://r.cozyclay.org/e/?ip=0&ver=1")), "https://us.i.posthog.com/e/?ip=0&ver=1");
assert.equal(upstreamUrl(new URL("https://r.cozyclay.org/array/phc_x/config")), "https://us.i.posthog.com/array/phc_x/config");
assert.equal(upstreamUrl(new URL("https://r.cozyclay.org/static/array.js")), "https://us-assets.i.posthog.com/static/array.js");

const headers = upstreamHeaders(new Request("https://r.cozyclay.org/e/", {
	method: "POST", headers: { cookie: "a=b", "CF-Connecting-IP": "203.0.113.7", "content-type": "application/json" },
}));
assert.equal(headers.get("cookie"), null);
assert.equal(headers.get("x-forwarded-for"), "203.0.113.7");
assert.equal(headers.get("content-type"), "application/json");
console.log("PASS analytics relay forwards to PostHog US with the caller IP and no cookies");
