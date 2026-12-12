// The look rig characters are drawn in, and the body that look stands for. The one home of the default: DEFAULT_LOOK.
// COZYCLAY_FIGURE given at launch (COZYCLAY_FIGURE=block npx cozyclay) names the look in the page
// and in the agent sidecar alike, both through launchValue and launchLook: the sidecar reads its own environment (figureOf),
// the page what the server that serves it hands over of the same environment (bin/cozyclay.mjs writes COZYCLAY_FIGURE
// into the page as window.__COZYCLAY_FIGURE__; a dev server bakes launchValue in at its start, vite.config.js). Nothing
// given: DEFAULT_LOOK; "block": the block look.
// ?figure=<look> in the page's address only draws that look, over the launched look's body; the page says the look it
// draws in its describe answer (App.jsx), and the sidecar makes no motion for a page of another look than its own (lookClash).
/** The look rig characters are drawn in when the launch names none. */
const DEFAULT_LOOK = "cube";
/** The look a launch value names, or null for the block look: nothing (unset or empty) is DEFAULT_LOOK. */
const launchLook = value => { const name = typeof value === "string" ? value.trim() : ""; return !name ? DEFAULT_LOOK : name === "block" ? null : name; };
/** The launch value of an environment: its COZYCLAY_FIGURE (trimmed), "" when it names none. */
export const launchValue = (env = globalThis.process?.env) => (typeof env?.COZYCLAY_FIGURE === "string" ? env.COZYCLAY_FIGURE.trim() : "");
/** The look of a launch environment (launchValue): what the sidecar draws and builds bodies in. */
export const figureOf = (env = globalThis.process?.env) => launchLook(launchValue(env));
// the page served by bin/cozyclay.mjs: the launch value of what it was started with; a worker that page starts: the same
// value, in the worker's name (workerName: a worker has no window); a dev server's page and its workers: the value baked in at its start
const NAMED = "|figure=", own = typeof self === "undefined" || typeof self.name !== "string" ? -1 : self.name.indexOf(NAMED);
const page = typeof window !== "undefined" && typeof window.__COZYCLAY_FIGURE__ === "string" ? launchValue({ COZYCLAY_FIGURE: window.__COZYCLAY_FIGURE__ }) : undefined;
const handed = page ?? (typeof window === "undefined" && own >= 0 ? self.name.slice(own + NAMED.length) : undefined), baked = import.meta.env?.VITE_COZYCLAY_FIGURE;
/** The name for a worker this page starts, carrying the look the page was handed, so the worker reads the page's look. */
export const workerName = base => (typeof handed === "string" ? `${base}${NAMED}${handed}` : base);
export const LAUNCHED = typeof handed === "string" ? launchLook(handed) : typeof baked === "string" ? launchLook(baked) : figureOf();
/** The look this page draws rig characters in, or null for the block look. */
const selected = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("figure");
export const FIGURE = selected || LAUNCHED;
export const launchValues = () => ({ figure: handed ?? baked ?? launchValue(), page: selected || null });
export const lookEnvironment = env => ({ COZYCLAY_FIGURE: launchValue(env) });
