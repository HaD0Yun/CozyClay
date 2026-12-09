// The flat heights an object offers, sampled from what the stage draws: rays straight down over its footprint, the
// first hit of each grouped by height; and the parts it draws, one box per drawn mesh. No object kinds: only the geometry
// and the names the meshes carry. Measured by the kernel on the scene the page's viewport session draws (crate
// cc-measure page.rs over cc-told's port of objectTops and objectParts; src/kernel/measure-kernel.js).
//   withTops(describe) -> describe(args): the describe query answering `tops` on each solid object row when asked
//                         with { tops: true }, and `parts` when asked with { parts: true }
//   drawn() -> a promise that resolves once the page has drawn its next frames
import { measureKernel } from "../../kernel/measure-kernel.js";

const SOLID = new Set(["cube", "sphere", "capsule", "cylinder", "cone", "sculpt", "mesh"]);

/** Resolves once the page has drawn two more frames, or after 250 ms where it draws none (a hidden tab; at once outside a page). */
export const drawn = () => new Promise(done => {
	const frame = globalThis.requestAnimationFrame;
	if (typeof frame !== "function") { done(); return; }
	const late = setTimeout(done, 250);
	frame(() => frame(() => { clearTimeout(late); done(); }));
});

/**
 * The editor's describe query with the tops and parts flags: withTops(describe)(args) is describe() and, when
 * args.tops is true, each visible solid object row gains `tops` (the flat heights of its group as the stage draws it
 * now, in its own frame: [{ y, x0, z0, x1, z1 }], largest first; [] when the stage does not draw it), and when
 * args.parts is true `parts` (one box per drawn mesh: [{ name, at, size, turn? }], merged to parts.js MAX_PARTS).
 * Asked for parts it answers a promise, after the page has drawn (drawn): an object changed just before (a stand-in
 * given its look) is measured as the stage draws it now, not as it drew it before the change. Asked with drawn: true
 * (and tops), it answers after the page has drawn too: an object just edited is measured as drawn
 * (bin/agent/motion-fit.mjs turnFitView); with topsOf (ids) only those rows gain tops.
 */
export function withTops(describe) {
	const measured = args => {
		const answer = describe(args), tops = args?.tops === true, parts = args?.parts === true;
		if (!(tops || parts) || !Array.isArray(answer?.objects)) return answer;
		// topsOf: the ids whose tops are asked (a reader of a few rows); the other rows answer without tops
		const only = Array.isArray(args?.topsOf) ? new Set(args.topsOf) : null, topped = row => tops && (!only || only.has(row.id));
		const asked = answer.objects.filter(row => row && !row.hidden && SOLID.has(row.renderer) && (topped(row) || parts));
		const kernel = asked.length ? measureKernel("measure.tops", { ids: asked.map(row => [row.id, topped(row), parts]) }) : [];
		const of = new Map((kernel ?? []).map((m, i) => [asked[i], m]));
		return { ...answer, objects: answer.objects.map(row => asked.includes(row) ? { ...row, ...(topped(row) ? { tops: of.get(row)?.tops ?? [] } : {}), ...(parts ? { parts: of.get(row)?.parts ?? [] } : {}) } : row) };
	};
	return (args = {}) => (args?.parts === true || args?.drawn === true ? drawn().then(() => measured(args)) : measured(args));
}
