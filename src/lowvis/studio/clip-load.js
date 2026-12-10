// Loading a finished lowvis clip into the Studio by name (the QA hook window.__cozyclay.showLowvisClip), and the
// camera frame that shows the whole clip.
import { Vector3 } from "../../kernel/facts-kernel.js";
import { JOINT_COUNT } from "../rig17.js";

/** lowvis_viewer.rs clip_usable (the viewer page's, cc-viewport): a lowvis clip whose every character has a place and a turn per joint per frame. */
function clipUsable(clip) {
	return clip?.schema === "lowvis.clip.v1" && Number.isInteger(clip.frameCount) && clip.frameCount > 0 && clip.characters?.length > 0
		&& clip.characters.every(c => c.pos?.length === clip.frameCount * JOINT_COUNT * 3 && c.quat?.length === clip.frameCount * JOINT_COUNT * 4);
}

/** lowvis_viewer.rs bounds_of (the viewer page's, cc-viewport): the box round every joint of every frame and each prop's sphere (not below the floor),
 *  as { min, max } (empty: min above max). */
function clipBounds(clip) {
	const min = new Vector3(Infinity, Infinity, Infinity), max = new Vector3(-Infinity, -Infinity, -Infinity);
	const expand = p => { min.min(p); max.max(p); };
	for (const c of clip.characters) {
		for (let i = 0; i < c.pos.length; i += 3) expand(new Vector3(c.pos[i], c.pos[i + 1], c.pos[i + 2]));
	}
	for (const p of clip.props ?? []) {
		const r = Math.hypot(...p.size) / 2;
		for (let i = 0; i < p.pos.length; i += 3) {
			expand(new Vector3(p.pos[i] - r, Math.max(0, p.pos[i + 1] - r), p.pos[i + 2] - r));
			expand(new Vector3(p.pos[i] + r, p.pos[i + 1] + r, p.pos[i + 2] + r));
		}
	}
	return { min, max, isEmpty: () => max.x < min.x || max.y < min.y || max.z < min.z };
}

/** The clip of the motion run <name> (bin/agent/motion-files.mjs: public/lowvis/clips/pi/<name>.json in a checkout, the
 *  run's folder in an installed package, which bin/cozyclay.mjs serves at this address), or null when it is missing or not
 *  a usable lowvis clip. */
export async function loadLowvisClip(name) {
	const res = await fetch(`${import.meta.env.BASE_URL}lowvis/clips/pi/${encodeURIComponent(name)}.json`, { cache: "no-store" });
	if (!res.ok) return null;
	try {
		const clip = JSON.parse(await res.text());
		return clipUsable(clip) ? clip : null;
	} catch {
		return null;
	}
}

/** What a camera frames to see the whole clip over all its frames: { target: { x, y, z }, radius } in metres. */
export function clipFrame(clip) {
	const box = clipBounds(clip), empty = box.isEmpty();
	const centre = empty ? new Vector3() : new Vector3().copy(box.min).add(box.max).multiplyScalar(0.5);
	const size = empty ? new Vector3() : new Vector3().subVectors(box.max, box.min);
	return { target: { x: centre.x, y: centre.y, z: centre.z }, radius: Math.max(1, size.length() / 2) };
}
