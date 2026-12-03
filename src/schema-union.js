// A union of the Studio's closed JSON Schema subset (studio-agent-protocol.js validateStudioSchema) tried in a cheaper
// order with the same answer: a branch the value surely fails at its first test (its type, its constant, or, of a closed
// object, a required constant field such as a variant's kind or status) cannot match, so the others are tried first.
// When exactly one matches (or, of anyOf, the first that matches) that is the union's answer; when none or several
// match, the caller tries every branch in order as before, so its refusal and its message are the ones it always gave.
const record = value => value !== null && typeof value === "object" && !Array.isArray(value);
export function surelyFails(branch, value) {
	if (branch.oneOf || branch.anyOf) return false;
	if (Object.hasOwn(branch, "const")) return value !== branch.const;
	switch (branch.type) {
		case "null": return value !== null;
		case "string": return typeof value !== "string";
		case "boolean": return typeof value !== "boolean";
		case "number": case "integer": return typeof value !== "number";
		case "array": return !Array.isArray(value);
		case "object": return !record(value) || (branch.additionalProperties !== true && branch.required.some(key => Object.hasOwn(branch.properties[key], "const") && value[key] !== branch.properties[key].const));
		default: return false;
	}
}
/** { value } of the one branch that matches among those the value does not surely fail, or null (try them all).
 * validate(branch) throws a ProtocolError where the branch does not match; any other error goes through. */
export function firstLikely(branches, value, validate, ProtocolError, any = false) {
	const likely = branches.filter(branch => !surelyFails(branch, value));
	if (likely.length === branches.length) return null;
	const matches = [];
	for (const branch of likely) {
		try { matches.push(validate(branch)); } catch (error) { if (!(error instanceof ProtocolError)) throw error; }
	}
	return matches.length === 1 || (any && matches.length) ? { value: matches[0] } : null;
}
