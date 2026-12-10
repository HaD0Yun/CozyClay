// Loading a finished lowvis clip into the Studio by name (the QA hook window.__cozyclay.showLowvisClip), and the
// camera frame that shows the whole clip. The clip check and the frame are the kernel's (crate cc-viewport
// lowvis_studio.rs: the viewer page's clip check of lowvis_viewer.rs, and clipFrame; src/kernel/lowvis-studio.js).
import { studio } from "../../kernel/lowvis-studio.js";

/** The clip of the motion run <name> (bin/agent/motion-files.mjs: public/lowvis/clips/pi/<name>.json in a checkout, the
 *  run's folder in an installed package, which bin/cozyclay.mjs serves at this address), or null when it is missing or not
 *  a usable lowvis clip. */
export async function loadLowvisClip(name) {
	const res = await fetch(`${import.meta.env.BASE_URL}lowvis/clips/pi/${encodeURIComponent(name)}.json`, { cache: "no-store" });
	if (!res.ok) return null;
	try {
		const clip = JSON.parse(await res.text());
		return studio("lowvis.clipUsable", { clip }) ? clip : null;
	} catch {
		return null;
	}
}

/** What a camera frames to see the whole clip over all its frames: { target: { x, y, z }, radius } in metres. */
export const clipFrame = clip => studio("lowvis.clipFrame", { clip });
