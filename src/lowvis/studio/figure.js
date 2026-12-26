// Display overrides change the skin only. Stored character dimensions and
// camera targets use the same default body for every preview and export.
const DEFAULT_LOOK = "cube";
export const FIGURE = (typeof location === "undefined" ? null : new URLSearchParams(location.search).get("figure")) || DEFAULT_LOOK;
const LOOK_RIG = "x-bot-tpose";
const BODY = { cube: 0.943 };

export const lookBody = (look = DEFAULT_LOOK) => BODY[look] ?? 1;

/** How large a character stands in the world, as a share of its model's own body: its scale times its look's body
 *  (only a character of the rig the looks are drawn over has one). */
export const bodyScale = (character, look = DEFAULT_LOOK) => (Number.isFinite(character?.scale) ? character.scale : 1) * (character?.model === LOOK_RIG ? lookBody(look) : 1);

/** The scales a stored row may hold: the Studio's limits of a character's scale ({ min, max }), and for a character of
 *  the rig the looks are drawn over as far up as the largest body any look's limit allows, so a row carried over from a
 *  look of a larger body (carriedOver) keeps its size up to that limit. Under the rig's own body: the limits themselves. */
export function scaleRoom({ min, max }, model, look = DEFAULT_LOOK) {
	if (model !== LOOK_RIG) return { min, max };
	return { min, max: Math.max(max, max * Math.max(1, ...Object.values(BODY)) / lookBody(look)) }; // as carriedOver multiplies
}

/** A size the engine built (a share of the rig's own body) as a character's scale of the look's body `body`: the size
 *  itself for the rig's own body, else to six decimals (0.943 x 0.9 / 0.943 is 0.9). */
const scaleOf = (size, body = 1) => (body === 1 ? size : Math.round(size / body * 1e6) / 1e6);

/** The character scale a take was made for, or null: a saved raw take (source.spec.raw) is of one
 *  body size, and played on a body of another scale it plays scaled about the character's place (the panel says so). */
export const takeScaleOf = (source, model, look = DEFAULT_LOOK) => (source?.spec?.raw ? scaleOf(source.spec.raw.scale ?? 1, model === LOOK_RIG ? lookBody(look) : 1) : null);

/** A stored character row whose scale is of the body `stored` (a stage's figureBody, scenes.js; 1 when not given) as a
 *  row of this page's look: a character of the rig the looks are drawn over gets the scale that stands it as large as
 *  before; any other row, or one of the same body, is the row itself. */
export function carriedOver(row, stored, look = DEFAULT_LOOK) {
	const from = Number.isFinite(stored) && stored > 0 ? stored : 1, to = lookBody(look);
	return from === to || row?.model !== LOOK_RIG ? row : { ...row, scale: (Number.isFinite(row.scale) ? row.scale : 1) * from / to };
}
