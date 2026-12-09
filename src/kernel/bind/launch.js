// The launch look's hand-over to the viewport module (figure.js): what the page was launched with, as `view.launch`'s
// params. view-shadow.js hands it to the view's session before it opens and export.js to the export module when it
// loads, so the view, exports and captures draw rig characters in one look. Only figure.js is imported, so a page that
// loads export.js alone (a tool's blank page) loads nothing else.
import { launchValue } from "../../lowvis/studio/figure.js";

/**
 * The launch values the page was handed (figure.js: a page served by bin/cozyclay.mjs gets window.__COZYCLAY_FIGURE__
 * and __COZYCLAY_MOTION_ENGINE__, a dev server's page the value baked in at its start) and the look `?figure=` names
 * in the page's address: `view.launch`'s params.
 */
export function launchValues() {
	const w = globalThis.window;
	const handed = typeof w?.__COZYCLAY_FIGURE__ === "string" ? launchValue({ COZYCLAY_FIGURE: w.__COZYCLAY_FIGURE__, COZYCLAY_MOTION_ENGINE: w.__COZYCLAY_MOTION_ENGINE__ }) : undefined;
	const baked = import.meta.env?.VITE_COZYCLAY_FIGURE;
	const figure = typeof handed === "string" ? handed : typeof baked === "string" ? baked : "";
	const page = typeof globalThis.location === "undefined" ? null : new URLSearchParams(globalThis.location.search).get("figure");
	return { figure, motionEngine: "", page: page || null };
}
