/**
 * The one line the update notice says about a newer release (#1438): the
 * first sentence of its GitHub release text, as plain text. Fetched by the
 * launcher only while the notice has a newer version to show, once per
 * version (cached in update-summary.json beside update-check.json), with no
 * cookies and nothing about this machine in the request. Any failure is null:
 * the notice then shows the version alone.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const RELEASE_URL = "https://api.github.com/repos/HaD0Yun/CozyClay/releases/tags/v{version}";
const FETCH_TIMEOUT_MS = 2000;
const MAX_CHARS = 120;
const VERSION = /^\d+\.\d+\.\d+$/;

/** The first paragraph's first sentence, markdown stripped, at most 120 characters. */
export function summarizeRelease(body) {
	if (typeof body !== "string") return null;
	const paragraph = body.replace(/\r/g, "").split(/\n\s*\n/).map((part) => part.trim()).find((part) => part && !part.startsWith("#"));
	if (!paragraph) return null;
	const plain = paragraph
		.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
		.replace(/\s*\(#\d+(?:,\s*#\d+)*\)/g, "")
		.replace(/[`*_>#]/g, "")
		.replace(/\s+/g, " ")
		.trim();
	// Control characters and anything that is not printable text never reach the page.
	const clean = [...plain].filter((ch) => ch.charCodeAt(0) >= 32 && ch.charCodeAt(0) !== 127).join("");
	const sentence = clean.match(/^.*?[.!?](?=\s|$)/)?.[0] ?? clean;
	if (!sentence) return null;
	return sentence.length > MAX_CHARS ? `${sentence.slice(0, MAX_CHARS - 1).trimEnd()}…` : sentence;
}

/**
 * `(version) => Promise<string|null>`. COZYCLAY_RELEASE_URL (with `{version}`)
 * points it at a mock in tests; the in-process map stands in for a read-only home.
 */
export function createReleaseSummary({ stateDir, fetchImpl = globalThis.fetch, env = process.env } = {}) {
	const memory = new Map();
	const cacheFile = stateDir ? join(stateDir, "update-summary.json") : null;
	const readDisk = () => {
		try { const parsed = JSON.parse(readFileSync(cacheFile, "utf8")); return parsed && typeof parsed === "object" ? parsed : null; } catch { return null; }
	};
	return async function releaseSummary(version) {
		if (!VERSION.test(version ?? "")) return null;
		if (memory.has(version)) return memory.get(version);
		const disk = cacheFile ? readDisk() : null;
		if (disk?.version === version && (typeof disk.summary === "string" || disk.summary === null)) {
			memory.set(version, disk.summary);
			return disk.summary;
		}
		let summary;
		try {
			const url = (env.COZYCLAY_RELEASE_URL || RELEASE_URL).replace("{version}", version);
			const res = await fetchImpl(url, { headers: { accept: "application/vnd.github+json" }, signal: AbortSignal.timeout(FETCH_TIMEOUT_MS) });
			if (!res.ok) return null;
			summary = summarizeRelease((await res.json())?.body);
		} catch {
			return null;
		}
		memory.set(version, summary);
		try {
			mkdirSync(stateDir, { recursive: true });
			writeFileSync(cacheFile, JSON.stringify({ version, summary }, null, "\t"));
		} catch { /* the in-process answer stands */ }
		return summary;
	};
}
