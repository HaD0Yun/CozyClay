// A v6 project embeds the single module the editor actually mounted. Reading
// the envelope (including recents and summaries) must never evaluate it.
const maxSourceBytes = 4 * 1024 * 1024;
const encoder = new TextEncoder();
const validId = (id, prefix) => typeof id === "string" && id.startsWith(prefix) && id.length > prefix.length;

export function normalizeSceneSource(value) {
	if (!value || !validId(value.id, "source-") || !Array.isArray(value.roots)) return null;
	const { code, sha256, id } = value;
	if (typeof code !== "string" || !code.trim() || code.length > maxSourceBytes ||
		encoder.encode(code).length > maxSourceBytes || typeof sha256 !== "string" || !/^[0-9a-f]{64}$/.test(sha256)) return null;
	const names = new Set(), ids = new Set(), roots = [];
	for (const row of value.roots) {
		if (!validId(row?.id, "three-") || typeof row.name !== "string" || !row.name ||
			ids.has(row.id) || names.has(row.name)) return null;
		names.add(row.name);
		ids.add(row.id);
		roots.push({ name: row.name, id: row.id });
	}
	return { id, code, sha256, roots };
}

export async function sourceDigest(code) {
	const bytes = await crypto.subtle.digest("SHA-256", encoder.encode(code));
	return Array.from(new Uint8Array(bytes), byte => byte.toString(16).padStart(2, "0")).join("");
}
