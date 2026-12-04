// A host app that starts the Studio may lock it to itself (#1490). The Origin checks keep browsers out, but any other
// local program can send the Studio's own Origin. With COZYCLAY_HOST_SECRET_FILE the launcher reads a per-launch
// secret from that file, deletes the file and drops the variable (a file, not the environment: `ps eww` shows another
// process's environment). From then on the Studio's HTTP server answers only a request that carries the secret: the
// header x-cozyclay-host (the host's own requests) or the cookie cozyclay_host (the host sets it in its Studio view, so
// the page and everything it loads carry it). Without the variable nothing changes. The live hub's port is not locked.
import { readFileSync, rmSync } from "node:fs";
import { timingSafeEqual } from "node:crypto";

const HOST_SECRET_HEADER = "x-cozyclay-host";
const HOST_SECRET_COOKIE = "cozyclay_host";
const SECRET = /^[A-Za-z0-9_-]{32,256}$/;

/** The secret a host handed over, or null when none was asked for. A file that is named but unusable throws. */
export function takeHostSecret(env = process.env) {
	const file = env.COZYCLAY_HOST_SECRET_FILE;
	if (file === undefined || file === "") return null;
	delete env.COZYCLAY_HOST_SECRET_FILE;
	let secret;
	try { secret = readFileSync(file, "utf8").trim(); } finally { rmSync(file, { force: true }); }
	if (!SECRET.test(secret)) throw new Error("COZYCLAY_HOST_SECRET_FILE holds no usable secret (32 to 256 URL-safe characters)");
	return secret;
}

function cookie(header, name) {
	for (const part of String(header ?? "").split(";")) {
		const at = part.indexOf("=");
		if (at > 0 && part.slice(0, at).trim() === name) return part.slice(at + 1).trim();
	}
	return null;
}

/** (req) => whether the request may reach the Studio: always without a secret, else only with it. */
export function createHostGate(secret) {
	if (!secret) return () => true;
	const expected = Buffer.from(secret);
	const same = (value) => {
		if (typeof value !== "string") return false;
		const given = Buffer.from(value);
		return given.length === expected.length && timingSafeEqual(given, expected);
	};
	return (req) => same(req.headers[HOST_SECRET_HEADER]) || same(cookie(req.headers.cookie, HOST_SECRET_COOKIE));
}
