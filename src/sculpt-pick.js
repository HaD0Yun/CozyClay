// Sculpt mode's part list and its Escape rule (#740 S7). Pure: no React. The pick
// of a part under the pointer was ported to crate cc-view (handles/sculpt_pick.rs);
// the page selects a part from this list only.

/**
 * The recipe's authored parts as an indented tree, parents before children
 * in recipe order: `{ id, shape, depth, parent, mirror }`. `mirror` is true
 * when the part is drawn twice, by its own flag or a mirrored ancestor's.
 */
export function sculptPartTree(recipe) {
	const parts = Array.isArray(recipe?.parts) ? recipe.parts : [];
	const rows = [];
	const visit = (parent, depth, mirrored) => {
		for (const part of parts) {
			if ((part.parent ?? null) !== parent) continue;
			const mirror = mirrored || part.mirror === true;
			rows.push({ id: part.id, shape: part.shape, depth, parent, mirror, cutter: Boolean(part.op) });
			visit(part.id, depth + 1, mirror);
		}
	};
	visit(null, 0, false);
	return rows;
}

/** An open menu or modal dialog owns Escape: the part selection waits until it has closed. */
export function overlayOwnsEscape(root = globalThis.document) {
	return Boolean(root?.querySelector?.('[role="menu"], [role="dialog"][aria-modal="true"], dialog[open]'));
}
