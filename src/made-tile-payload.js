// What a made card's Content tile (made-shelf-tiles.jsx) carries and how the pane's search finds it. Pure, so the
// node tests read it without React.

/** The tile key the pane's selection holds for a card. */
export const madeTileKey = (id) => `made:${id}`;

/** The grab / double-click payload: the card's records ride along, so a drop needs no store read (asset-drop.js). */
export function madePayload(card) {
	return { kind: "made", id: card.id, label: card.name, name: card.name, records: card.records, thumb: card.thumb ?? null };
}

/** The pane's query (already trimmed and lower-cased) against the card's name and note. */
export function madeCardMatches(card, query) {
	if (!query) return true;
	return `${card.name ?? ""}\n${card.note ?? ""}`.toLowerCase().includes(query);
}
