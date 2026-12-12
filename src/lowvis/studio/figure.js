// The launch is shared with Node callers that do not need the viewport module.
import { LAUNCHED, FIGURE, lookEnvironment } from "./figure-launch.js";
export { FIGURE, figureOf, workerName } from "./figure-launch.js";
import { moduleOf } from "../../kernel/lowvis-studio.js";

const figure = moduleOf("lowvis.figure");
// what the body reads read of a character or a take's source, so a row that holds a take is not sent whole
const bodyOf = c => (c && typeof c === "object" ? { model: c.model, scale: c.scale } : c);
const rawOf = source => (source?.spec?.raw ? { spec: { raw: { scale: source.spec.raw.scale } } } : null);

/** Why no motion is made for the Studio page whose describe answer is `read`, or null: the page draws rig characters in
 *  another look (read.figure, "block" for the block look) than the launch environment `env` names. A page that says no
 *  look (a build before it did) is not checked. */
export const lookClash = (read, env) => figure("lookClash", read, lookEnvironment(env));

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
export function carriedOver(row, stored, look = LAUNCHED) {
	const body = figure("carriedOver", bodyOf(row), stored, look);
	return body?.scale === row?.scale ? row : { ...row, scale: body.scale };
}
