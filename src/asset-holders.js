// Stored asset ids that something other than the scenes still needs: a made card (made-shelf.js) points at the
// pictures and meshes of its records, and those bytes must stay while the card is kept, even when no scene names
// them any more. Manage storage never offers a held id as unused (scene-assets.js unreachableAssetIds).
//
// A holder is a function that answers the ids it holds now, or null while it does not know yet (its store is not
// read): then nothing at all is offered as unused, since anything could be held.

const holders = new Set();

/** Register `read` (() => Iterable<id> | null); answers the function that removes it. */
export function holdAssetIds(read) {
	holders.add(read);
	return () => holders.delete(read);
}

/** Every id the holders hold, or null when one of them does not know yet. */
export function heldAssetIds() {
	const ids = new Set();
	for (const read of holders) {
		const held = read();
		if (held == null) return null;
		for (const id of held) ids.add(id);
	}
	return ids;
}
