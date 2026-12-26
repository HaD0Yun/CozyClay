import { sourceDigest } from "../project-source.js";

const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

/** Read and verify one scene revision before evaluating its trusted module. */
export async function readSceneSource(url, revision, fetchImpl = globalThis.fetch) {
	const response = await fetchImpl(url);
	if (!response.ok) throw new Error("Cannot read scene module (" + response.status + ")");
	const code = decoder.decode(await response.arrayBuffer());
	const sha256 = await sourceDigest(code);
	if (revision && revision !== sha256) throw new Error("Scene changed during load.");
	return { code, sha256 };
}

/** Fetch once, then evaluate the exact verified bytes through the supplied importer. */
export async function loadSceneSource(url, revision, { fetchImpl = globalThis.fetch, importSource } = {}) {
	if (typeof importSource !== "function") throw new TypeError("loadSceneSource needs an importSource function");
	const source = await readSceneSource(url, revision, fetchImpl);
	const factory = await importSource(source.code, revision);
	return { ...source, factory };
}
