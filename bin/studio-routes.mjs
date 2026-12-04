/**
 * The launcher's own /__cozyclay/* routes, kept out of bin/cozyclay.mjs:
 * the telemetry toggle the Studio's privacy setting posts to (and a host reads), the update
 * routes behind the Studio's update chip, the clip of a motion run, which
 * lives outside the package (agent/motion-files.mjs) at the address the page
 * fetches it from (src/lowvis/studio/clip-load.js), and the host contract a
 * host app reads (bin/host-contract.mjs).
 */
import { existsSync, readFileSync } from "node:fs";
import { runFiles } from "./agent/motion-files.mjs";
import { hostContract } from "./host-contract.mjs";
import { markTelemetryFirstLaunch, readTelemetryState, setTelemetryEnabled } from "./telemetry-state.mjs";
import { lookupLatest } from "./update-check.mjs";
import { canSelfUpdate, createInstaller } from "./update-install.mjs";
import { resolveInstallKind } from "./update-kind.mjs";
import { createRestarter } from "./update-restart.mjs";
import { createUpdateRoutes } from "./update-routes.mjs";
import { createReleaseSummary } from "./update-summary.mjs";

/**
 * Returns a handler that answers a /__cozyclay/* request and returns true, or
 * returns false for any other path. `takeRuntime` re-reads the runtime
 * telemetry config after a change; `update` names this launch's version,
 * state dir, telemetry install kind, host (bin/update-kind.mjs), package
 * root and whether update checks are on;
 * `restart` ({ getServer, closeHub, hostSecret }) is what the supervised restart closes, and the lock it keeps.
 */
export function createStudioRoutes({ port, stateFile, takeRuntime, update: { currentVersion, stateDir, kind, host, enabled, pkgRoot }, restart }) {
	const updateRoute = createUpdateRoutes({
		currentVersion,
		kind,
		install: () => resolveInstallKind(pkgRoot),
		host,
		enabled,
		port,
		checkLatest: (options) => lookupLatest(currentVersion, stateDir, options),
		canSelfUpdate: () => canSelfUpdate({ pkgRoot }),
		installer: createInstaller(),
		restarter: restart ? createRestarter({ port, ...restart }) : null,
		releaseSummary: createReleaseSummary({ stateDir }),
	});
	// GET only, from the Studio page or a local process without an Origin (the
	// host app's own fetch), like GET /__cozyclay/update.
	const sendContract = (req, res) => {
		const send = (status, body, headers = {}) => {
			res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", ...headers });
			res.end(JSON.stringify(body));
		};
		if (req.method !== "GET") return send(405, { error: "method not allowed" }, { allow: "GET" });
		if (!loopbackRead(req)) return send(403, { error: "forbidden origin" });
		send(200, hostContract(currentVersion));
	};
	const loopbackRead = (req) => (req.headers.origin === undefined
		? [`127.0.0.1:${port}`, `localhost:${port}`].includes(req.headers.host)
		: [`http://127.0.0.1:${port}`, `http://${"local" + "host"}:${port}`].includes(req.headers.origin));
	return function handleStudioRoute(req, res, url) {
		const run = /^\/lowvis\/clips\/pi\/([A-Za-z0-9_-]+)\.json$/.exec(url.pathname), clip = run && runFiles(run[1]).clipFile;
		if (clip && req.method === "GET" && existsSync(clip)) {
			res.writeHead(200, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
			res.end(readFileSync(clip));
			return true;
		}
		if (url.pathname === "/__cozyclay/update" || url.pathname === "/__cozyclay/update/restart") {
			void updateRoute(req, res);
			return true;
		}
		if (url.pathname === "/__cozyclay/contract") {
			sendContract(req, res);
			return true;
		}
		if (url.pathname === "/__cozyclay/first-launch") {
			// The Studio page posts here once install:first_launch went out (src/first-launch-ack.js, #1408).
			const ok = req.method === "POST" && [`http://127.0.0.1:${port}`, `http://${"local" + "host"}:${port}`].includes(req.headers.origin);
			if (ok) markTelemetryFirstLaunch(stateFile);
			res.writeHead(ok ? 204 : 403, { "cache-control": "no-store" });
			res.end();
			return true;
		}
		if (url.pathname !== "/__cozyclay/telemetry") return false;
		if (req.method === "POST") {
			const origin = req.headers.origin;
			const expectedOrigin = `http://127.0.0.1:${port}`;
			if (origin !== expectedOrigin) {
				res.writeHead(403, { "content-type": "application/json; charset=utf-8" });
				res.end(JSON.stringify({ error: "forbidden origin" }));
				return true;
			}
			let body = "";
			req.setEncoding("utf8");
			req.on("data", (chunk) => {
				body += chunk;
				if (body.length > 1024) req.destroy();
			});
			req.on("end", () => {
				try {
					const value = JSON.parse(body);
					if (typeof value.enabled !== "boolean") throw new TypeError("enabled must be boolean");
					setTelemetryEnabled(stateFile, value.enabled);
					const runtimeTelemetry = takeRuntime();
					res.writeHead(200, {
						"content-type": "application/json; charset=utf-8",
						"cache-control": "no-store",
					});
					res.end(JSON.stringify(runtimeTelemetry));
				} catch {
					res.writeHead(400, { "content-type": "application/json; charset=utf-8" });
					res.end(JSON.stringify({ error: "invalid telemetry setting" }));
				}
			});
			return true;
		}
		// GET: the privacy setting as a host shows it (contract capability "telemetry-setting"): enabled is the user's
		// choice, active whether this launch sends anything (an environment opt-out or an unofficial copy turns it off).
		if (req.method === "GET") {
			const ok = loopbackRead(req);
			res.writeHead(ok ? 200 : 403, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
			res.end(JSON.stringify(ok ? { enabled: readTelemetryState(stateFile).telemetryEnabled, active: takeRuntime().telemetryEnabled === true } : { error: "forbidden origin" }));
			return true;
		}
		res.writeHead(405, { allow: "GET, POST", "content-type": "application/json; charset=utf-8" });
		res.end(JSON.stringify({ error: "method not allowed" }));
		return true;
	};
}
