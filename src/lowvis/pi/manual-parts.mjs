// The manual's parts told on use (prompt.mjs manualPart): the always-read text names each such word and marks it
// (detail on use); its detail is told once in a run, with the request when the scene or the motion the writer starts
// from already has that thing (harness.mjs), else in the answer to the first call whose scene or spec has it
// (compile-tool.mjs), a rejected or placed call too.
//   partsUsed({ scene, spec, bodies, feature }) -> [names]: what a scene and spec have of the parts, in PARTS order
//   partLines(names, variant, off) -> one line per part: "detail of <name> (said once): <text>"
import { isLine } from "../engine-simple/line.js";
import { manualPart } from "./prompt.mjs";

/** The parts, in the order they are told. */
const PARTS = Object.freeze(["line", "launch", "mass", "tilt", "body"]);
const isObject = v => v !== null && typeof v === "object" && !Array.isArray(v);
const TILT = ["tilt", "about", "shift"];

/** The names of PARTS that a scene and spec have: a line prop; a launch of a body; a prop with a mass; a pose with tilt,
 *  about or shift (feature tilt); a character with a scale or a tint, or one the Studio already gives one (bodies; feature body). */
export function partsUsed({ scene = null, spec = null, bodies = {}, feature = {} }) {
	const props = Array.isArray(scene?.props) ? scene.props : [], characters = Array.isArray(scene?.characters) ? scene.characters : [], propIds = new Set(props.map(p => p?.id));
	const used = new Set();
	if (props.some(isLine)) used.add("line");
	if (props.some(p => isObject(p) && p.mass !== undefined)) used.add("mass");
	if (feature.body && (characters.some(c => isObject(c) && (c.scale !== undefined || c.tint !== undefined)) || Object.values(bodies ?? {}).some(b => (b?.scale ?? 1) !== 1 || b?.tint))) used.add("body");
	for (const [key, acts] of Object.entries(isObject(spec) ? spec : {})) {
		if (key === "demo" || !Array.isArray(acts)) continue;
		for (const a of acts) {
			if (!Array.isArray(a)) continue;
			if (a[1] === "launch" && !propIds.has(key)) used.add("launch");
			if (feature.tilt && a[1] === "pose" && isObject(a[2]) && TILT.some(k => k in a[2])) used.add("tilt");
		}
	}
	return PARTS.filter(name => used.has(name));
}

/** The told lines of these parts (those the variant has: manualPart null leaves one out). */
export const partLines = (names, variant, off) => names.map(name => [name, manualPart(name, variant, off)]).filter(([, text]) => text).map(([name, text]) => `detail of ${name} (said once): ${text}`);
