// The look rig characters are drawn in, and the body that look stands for. The one home of the default: DEFAULT_LOOK.
// COZYCLAY_FIGURE given at launch (COZYCLAY_FIGURE=block npx cozyclay) names the look in the page
// and in the agent sidecar alike, both through launchValue and launchLook: the sidecar reads its own environment (figureOf),
// the page what the server that serves it hands over of the same environment (bin/cozyclay.mjs writes COZYCLAY_FIGURE
// into the page as window.__COZYCLAY_FIGURE__; a dev server bakes launchValue in at its start, vite.config.js). Nothing
// given: DEFAULT_LOOK; "block": the block look.
// ?figure=<look> in the page's address only draws that look, over the launched look's body; the page says the look it
// draws in its describe answer (App.jsx), and the sidecar makes no motion for a page of another look than its own (lookClash).
// The launch is read here (the environment, the page's handed value, the worker's name); the bodies, heights and scales of
// the looks are the kernel's (crate cc-viewport lowvis_studio.rs over cc-told's port of this module, studio/figure.rs;
// src/kernel/lowvis-studio.js), asked with the look this page or process was launched in. The kernel is loaded when this
// file is first imported; where it does not load (the dev server's config, which reads only launchValue) the launch
// reads still answer and a body read throws.
import { moduleOf } from "../../kernel/lowvis-studio.js";

const figure = moduleOf("lowvis.figure");
// what the body reads read of a character or a take's source, so a row that holds a take is not sent whole
const bodyOf = c => (c && typeof c === "object" ? { model: c.model, scale: c.scale } : c);
const rawOf = source => (source?.spec?.raw ? { spec: { raw: { scale: source.spec.raw.scale } } } : null);

/** The look rig characters are drawn in when the launch names none. */
const DEFAULT_LOOK = "cube";
/** The look a launch value names, or null for the block look: nothing (unset or empty) is DEFAULT_LOOK. */
const launchLook = value => { const name = typeof value === "string" ? value.trim() : ""; return !name ? DEFAULT_LOOK : name === "block" ? null : name; };
/** The launch value of an environment: its COZYCLAY_FIGURE (trimmed), "" when it names none. */
export const launchValue = (env = globalThis.process?.env) => (typeof env?.COZYCLAY_FIGURE === "string" ? env.COZYCLAY_FIGURE.trim() : "");
/** The look of a launch environment (launchValue): what the sidecar draws and builds bodies in. */
export const figureOf = (env = globalThis.process?.env) => launchLook(launchValue(env));
/** Why no motion is made for the Studio page whose describe answer is `read`, or null: the page draws rig characters in
 *  another look (read.figure, "block" for the block look) than the launch environment `env` names. A page that says no
 *  look (a build before it did) is not checked. */
export const lookClash = (read, env) => figure("lookClash", read, env === undefined ? { COZYCLAY_FIGURE: globalThis.process?.env?.COZYCLAY_FIGURE } : env);
// the page served by bin/cozyclay.mjs: the launch value of what it was started with; a worker that page starts: the same
// value, in the worker's name (workerName: a worker has no window); a dev server's page and its workers: the value baked in at its start
const NAMED = "|figure=", own = typeof self === "undefined" || typeof self.name !== "string" ? -1 : self.name.indexOf(NAMED);
const page = typeof window !== "undefined" && typeof window.__COZYCLAY_FIGURE__ === "string" ? launchValue({ COZYCLAY_FIGURE: window.__COZYCLAY_FIGURE__ }) : undefined;
const handed = page ?? (typeof window === "undefined" && own >= 0 ? self.name.slice(own + NAMED.length) : undefined), baked = import.meta.env?.VITE_COZYCLAY_FIGURE;
/** The name for a worker this page starts, carrying the look the page was handed, so the worker reads the page's look. */
export const workerName = base => (typeof handed === "string" ? `${base}${NAMED}${handed}` : base);
const LAUNCHED = typeof handed === "string" ? launchLook(handed) : typeof baked === "string" ? launchLook(baked) : figureOf();
/** The look this page draws rig characters in, or null for the block look. */
export const FIGURE = (typeof location === "undefined" ? null : new URLSearchParams(location.search).get("figure")) || LAUNCHED;

/** The body of the look given at launch (or `look`), as a share of the rig's own body: 1 but for the cube look. */
export const lookBody = (look = LAUNCHED) => figure("lookBody", look);

/** How large a character stands in the world, as a share of its model's own body: its scale times its look's body
 *  (only a character of the rig the looks are drawn over has one). */
export const bodyScale = (character, look = LAUNCHED) => figure("bodyScale", bodyOf(character), look);

/** How tall `character` stands with the arms down, in metres (to the millimetre), drawn in the look `drawn` (this page's;
 *  skin.jsx draws an unknown look as the block look); by default a character of the rig at scale 1. null for a
 *  character of another model (no look draws it). */
export const standingHeight = (character = undefined, drawn = FIGURE) => figure("standingHeight", bodyOf(character), drawn, LAUNCHED);

/** The scales a stored row may hold: the Studio's limits of a character's scale ({ min, max }), and for a character of
 *  the rig the looks are drawn over as far up as the largest body any look's limit allows, so a row carried over from a
 *  look of a larger body (carriedOver) keeps its size up to that limit. Under the rig's own body: the limits themselves. */
export const scaleRoom = (room, model, look = LAUNCHED) => figure("scaleRoom", room, model, look);

/** A size the engine built (a share of the rig's own body) as a character's scale of the look's body `body`: the size
 *  itself for the rig's own body, else to six decimals (0.943 x 0.9 / 0.943 is 0.9). */
export const scaleOf = (size, body = 1) => figure("scaleOf", size, body);

/** The character scale a take was made for, or null: a raw take (source.spec.raw, src/kernel/raw-track.js) is of one
 *  body size, and played on a body of another scale it plays scaled about the character's place (the panel says so). */
export const takeScaleOf = (source, model, look = LAUNCHED) => figure("takeScaleOf", rawOf(source), model, look);

/** A stored character row whose scale is of the body `stored` (a stage's figureBody, scenes.js; 1 when not given) as a
 *  row of this page's look: a character of the rig the looks are drawn over gets the scale that stands it as large as
 *  before; any other row, or one of the same body, is the row itself. */
export const carriedOver = (row, stored, look = LAUNCHED) => figure("carriedOver", row, stored, look);
