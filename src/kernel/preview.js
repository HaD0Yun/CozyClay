// Shared lifecycle for verification images. The page's renderer can draw a
// preview before the user exports anything. If it loses its device, retry
// with an independent export device. Never reset the stage itself.
import { loadPictureModule, pageDocument } from "./bind/export.js";

export async function withPreview(document, work) {
	const module = await loadPictureModule();
	const source = document ?? await pageDocument();
	const handle = module.export_open(typeof source === "string" ? source : JSON.stringify(source));
	try {
		return await work(module, handle);
	} finally {
		module.export_close(handle);
	}
}

function emptyPicture(bytes) {
	for (let i = 3; i < bytes.length; i += 4) if (bytes[i]) return false;
	return true;
}

export async function previewPixels(module, draw, counts) {
	const attempt = () => draw().catch(error => { throw error instanceof Error ? error : new Error(String(error)); });
	const bytes = await attempt().catch(() => null);
	if (bytes && !emptyPicture(bytes)) return bytes;
	counts.redrawn++;
	module.export_reset();
	await module.export_start();
	const retry = await attempt();
	if (emptyPicture(retry)) throw new Error("The kernel's renderer drew an empty frame");
	return retry;
}
