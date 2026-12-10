// The Top View the Studio agent reads (verify_result visual "plan", capture_plan_png): the kernel's plan diagram
// (crate cc-viewport, shots.rs `plan_picture` over tool_picture/plan_diagram.rs), drawn on the CPU from the editor
// state the page hands it: grid, footprints, cast, every shot camera, the current shot's action line and the blocked
// sight lines (measured on the scene the viewport session holds). The kernel draws the shapes and answers where each
// text goes; the page writes the texts with the browser's font, so every script it has letters for is drawn. The
// module is loaded when this file is first imported (the same instance the viewport uses).
import { loadViewWasm } from "./view-wasm.js";
import { plan_picture as modulePlanPicture, plan_texts as modulePlanTexts } from "./viewport/cc_viewport.js";

let reason = null;

try {
	await loadViewWasm();
} catch (error) {
	reason = `the kernel's plan picture did not load: ${error?.message ?? error}`;
}

/**
 * The plan: `rgba` rows top first (`width` x `height`) without its texts, and `texts` { font, legend: [x, y, w, h],
 * labels: [{ text, x, y, align, colour, halo, characterId, legend }] }. `request` is { frame, frameCount, objects,
 * characters, shots, camera: { position, lookAt } | null, width, height, currentShotId, aspect, figure }.
 */
export function planPicture(request) {
	if (reason) throw new Error(reason);
	const rgba = modulePlanPicture(JSON.stringify(request));
	return { rgba, texts: JSON.parse(modulePlanTexts()) };
}

/** A label cut to 24 UTF-16 units: 23 and an ellipsis (the kernel cuts its own texts the same way). */
const cut = (label) => (label.length > 24 ? `${label.slice(0, 23)}…` : label);

/**
 * Writes the plan's texts on `ctx` (a 2D context holding the kernel's picture). `nameOf(characterId)` answers a cast
 * row's display name in the page's language, or null to keep the kernel's. The legend's rows go over everything, as
 * the legend box covered what lay under it.
 */
export function writePlanTexts(ctx, texts, nameOf) {
	ctx.font = texts.font;
	ctx.textBaseline = "middle";
	const [lx, ly, lw, lh] = texts.legend;
	const write = (label) => {
		const name = label.characterId == null ? null : nameOf(label.characterId);
		const value = name == null ? label.text : cut(name);
		ctx.textAlign = label.align;
		if (label.halo) {
			ctx.lineWidth = 3;
			ctx.strokeStyle = "rgba(250, 248, 242, 0.9)";
			ctx.strokeText(value, label.x, label.y);
		}
		ctx.fillStyle = label.colour;
		ctx.fillText(value, label.x, label.y);
	};
	ctx.save();
	ctx.beginPath();
	ctx.rect(0, 0, ctx.canvas.width, ctx.canvas.height);
	ctx.rect(lx, ly, lw, lh);
	ctx.clip("evenodd");
	for (const label of texts.labels) if (!label.legend) write(label);
	ctx.restore();
	for (const label of texts.labels) if (label.legend) write(label);
}
