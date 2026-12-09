// A take spec's id: what a document read answers for a take instead of its whole source (commands/elements/take-read.js).
// The same id the spec store of the old motion tool gave (motion3/spec-store.js specIdOf, kept as it was).

/** Canonical JSON: object keys sorted at every level (arrays keep their order). */
const canonical = v => (Array.isArray(v) ? `[${v.map(canonical).join(",")}]`
	: v && typeof v === "object" ? `{${Object.keys(v).sort().filter(k => v[k] !== undefined).map(k => `${JSON.stringify(k)}:${canonical(v[k])}`).join(",")}}`
		: JSON.stringify(v) ?? "null");

/** "spec-" + the first 12 hex digits of the FNV-1a 64-bit hash of the spec's canonical JSON. */
export function specIdOf(spec) {
	let h = 0xcbf29ce484222325n;
	for (const byte of new TextEncoder().encode(canonical(spec))) h = BigInt.asUintN(64, (h ^ BigInt(byte)) * 0x100000001b3n);
	return `spec-${h.toString(16).padStart(16, "0").slice(0, 12)}`;
}
