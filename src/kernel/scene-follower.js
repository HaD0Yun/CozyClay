import { applyDelta } from "./kernel-doc.js";

/** A link given as { session, request(method, params) } (the Session API asked of the owner) as the bridge uses one. */
export const asLink = link => !link || link.patch ? link : {
	get session() { return link.session; }, set session(name) { link.session = name; },
	patch: ({ ops, base }) => link.request("patch", { ops, base }),
	catchUp: since => link.request("delta", { since }),
	whole: () => link.request("doc", {}),
	tx: params => link.request("tx", params),
};

/** A patch refused by a connected owner is followed by its true document. A timed-out owner yields control. */
export function sendToOwner(link, patch, { accept, lost, notify, catchUp }) {
	return link.patch(patch).then(accept, error => {
		if (error.code === "TIMEOUT") return lost();
		notify(error.message);
		return catchUp();
	}).catch(error => console.warn("scene kernel: the owner's document was not read again", error));
}

/** Resolve any gap in the owner's revisions before the page resumes editing. */
export async function catchUpToOwner(link, document, revision) {
	const answer = await link.catchUp(revision);
	const next = answer.revision ?? answer.to ?? revision;
	if (answer.document) return { document: answer.document, revision: next };
	try { return { document: applyDelta(document, answer, revision), revision: next }; }
	catch { return link.whole(); }
}
