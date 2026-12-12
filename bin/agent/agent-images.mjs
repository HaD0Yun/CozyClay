// Attached scene references (#167): identity sheets and the environment
// reference. Capped because every one of them is another full image the
// backend has to read, and a shot with seven of them is a prompt nobody wrote.
const IMAGE_REFERENCES_MAX = 6;

// Pictures pasted or dropped into the composer (#367) ride in the turn body,
// so the chat routes need room for them. Everything else about the small chat
// limit stays: this is exactly four attachments of the size the turn envelope
// admits, plus the envelope itself.
const ATTACHMENTS_MAX = 4;
const ATTACHMENT_MAX_CHARS = 6_000_000;
export const TURN_BODY_LIMIT = ATTACHMENTS_MAX * ATTACHMENT_MAX_CHARS + 64 * 1024;
/** Reject anything that is not a short list of inline {dataUrl, name?} images.
 * The Studio envelope validates its own copy; this is the legacy body's. */
export function validAttachments(attachments) {
	if (attachments === undefined) return true;
	if (!Array.isArray(attachments) || !attachments.length || attachments.length > ATTACHMENTS_MAX) return false;
	return attachments.every((entry) => entry && typeof entry === "object" && !Array.isArray(entry)
		&& typeof entry.dataUrl === "string" && entry.dataUrl.length <= ATTACHMENT_MAX_CHARS && /^data:image\/(png|jpeg|webp);base64,/.test(entry.dataUrl)
		&& (entry.name === undefined || (typeof entry.name === "string" && entry.name.length <= 120)));
}

/** Reject anything that is not a list of {role, name?, dataUrl} inline images. */
export function validReferences(references) {
	if (references === undefined) return true;
	if (!Array.isArray(references) || references.length > IMAGE_REFERENCES_MAX) return false;
	return references.every((entry) => entry && typeof entry === "object" && !Array.isArray(entry)
		&& typeof entry.role === "string" && entry.role
		&& (entry.name === undefined || typeof entry.name === "string")
		&& typeof entry.dataUrl === "string" && entry.dataUrl.startsWith("data:image/"));
}
