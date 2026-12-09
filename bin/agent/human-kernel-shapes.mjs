// The host's side of a whole recipe in a human project on the scene kernel (CONTRACT-HUMAN.md 14): what the Studio's
// agent reads of the Studio's sculpt tool, taken from the Studio's own texts at run time and changed only where a tool
// name or a way of calling differs on the kernel (root rule 2: no advice of its own), and where a sentence would claim
// what the kernel arm does not do (rule 7: no close-up picture is drawn here). The recipe itself is made by the kernel
// (`prepare { make: true }`, crate cc-shape: native/kernel/crates/cc-kernel/src/shapes.rs).
import { readFile } from "node:fs/promises";
import { GUIDES } from "./studio-guides.mjs";

/** Whether a need of the kernel's `prepare` is a whole recipe (sculpt / edits), not parts the script wrote. */
export const isSculptNeed = need => typeof need?.recipe?.sculpt === "string";

// [from, to]: each found once in the Studio's text, or the text changed under it and this throws at first use
const swap = (text, edits, what) => edits.reduce((out, [from, to]) => {
	if (!out.includes(from)) throw new Error(`human-kernel-shapes: the ${what} no longer has ${JSON.stringify(from)}`);
	return out.replace(from, to);
}, text);

// The build guide (studio-guides.mjs GUIDES.build) with the kernel's way of calling; the close-up picture is not
// drawn on the kernel arm, so the sentence on it says only what is (rule 7).
const GUIDE_EDITS = [
	["Build it as ONE object.sculpt recipe", "Build it as ONE sculpt() recipe"],
	["Call object.sculpt with run_action, directly or in a script, several kinds in one turn: each call carries a box check and a close-up picture (three views beside a figure of a scale-1 character; a script returns 8 at most).", "Call sculpt() in an eval, several kinds in one turn: each carries a box check."],
	["with object.sculpt { id, edits } instead of resending the whole recipe", "with name | edits('[...]') instead of resending the whole recipe"],
	["Place the rest with ONE object.duplicate { objectId, copies: [{ x, z, rot, scale }] } per kind", "Place the rest as copies, each by its own name, copy = sculpt(name, at=(x, z), turn=deg, scale=s), per kind"],
];
export const BUILD_GUIDE = swap(GUIDES.build, GUIDE_EDITS, "build guide");

// The tool's own description (src/commands/objects.js object.sculpt) with the kernel's way of calling.
const TOOL_EDITS = [
	["Create a sculpt (or re-sculpt by id; any other object id: sculpted in place) from a recipe, or patch a sculpt by id with edits [{ set: partId, ...fields } | { add: part } | { remove: partId }].", "sculpt(recipe) makes a thing from a recipe written as a text; name | edits('[...]') patches one with edits [{ set: partId, ...fields } | { add: part } | { remove: partId }]."],
	["When you read the close-up, name what a photo of the real thing shows that yours lacks and add the biggest one. ", ""],
];
/**
 * The description of object.sculpt as src/commands/objects.js declares it, read from that file's text: importing the
 * file would bring the page's renderer into the sidecar (test/verify-package-agent-imports.mjs). Throws when the
 * declaration is no longer written as one quoted text after its id.
 */
export function sculptToolDescription(source) {
	const at = source.indexOf("mutation('object.sculpt'"), open = at < 0 ? -1 : source.indexOf("description: '", at);
	if (open < 0) throw new Error("human-kernel-shapes: src/commands/objects.js no longer declares object.sculpt's description as a quoted text");
	let text = "", i = open + "description: '".length;
	for (; i < source.length && source[i] !== "'"; i++) text += source[i] === "\\" ? source[++i] : source[i];
	if (i >= source.length) throw new Error("human-kernel-shapes: object.sculpt's description is not closed");
	return text;
}
let vocabulary = null;
/** What inspect("sculpt") answers: the Studio's description of its sculpt tool, then the build guide. */
export async function sculptVocabulary() {
	vocabulary ??= readFile(new URL("../../src/commands/objects.js", import.meta.url), "utf8").then(source => `${swap(sculptToolDescription(source), TOOL_EDITS, "sculpt tool's description")}\nGuide (build): ${BUILD_GUIDE}`);
	return vocabulary;
}
