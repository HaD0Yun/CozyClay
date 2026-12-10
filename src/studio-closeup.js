// verify_result visual "closeup": one picture of up to 4 objects from three cameras of its own (the kernel's: cc-view
// camera/closeup_framing.rs), so the agent can judge the thing it just made close up. One pass at the playhead (renderFrameBuffer with a `within`
// view: App.jsx hands it to the kernel, src/kernel/r-close.js, crate cc-viewport r_close.rs): every other object and
// the cast are left out, the stage floor, sky and lights stay, and a plain stand-in as tall as a character at scale 1
// (figure.js standingHeight) is drawn beside it for scale. The kernel draws the page's document as it stands; the
// scene, the shot camera and the user's view are not touched, nothing is authored, so the revision and the undo history
// do not move. The panes are laid side by side, turned to rows top first and divided by the kernel (cc-viewport
// contact_sheet.rs `closeup`); only the labels are drawn here, as canvas text in the browser's font.
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { CLOSEUP_PANE, closeupCameras, closeupTargets, figureSpot } from "./kernel/camera-kernel.js";
import { closeup_sheet as closeupSheet } from "./kernel/viewport/cc_viewport.js";
import { loadViewWasm } from "./kernel/view-wasm.js";
import { standingHeight } from "./lowvis/studio/figure.js";

const JPEG_QUALITY = 0.82, LABEL = { "three-quarter": "three-quarter", front: "front", side: "side (from +x)", top: "top (front down)" };

/** The kernel's sheet (rows top first) into a JPEG data URL, each pane labelled in the browser's font. */
function encode(sheet, names, height) {
	const canvas = document.createElement("canvas");
	canvas.width = sheet.width; canvas.height = sheet.height;
	const ctx = canvas.getContext("2d"), image = ctx.createImageData(sheet.width, sheet.height);
	image.data.set(sheet.data);
	ctx.putImageData(image, 0, 0);
	// the label's box is as wide as the text in the browser's font (measureText), so the label stays canvas text
	ctx.font = "600 13px system-ui, sans-serif";
	names.forEach((name, i) => {
		const x = i * CLOSEUP_PANE.width, text = LABEL[name] + (name === "top" ? "" : `, figure ${height.toFixed(2)} m`);
		ctx.fillStyle = "rgba(0,0,0,0.55)"; ctx.fillRect(x + 6, 6, ctx.measureText(text).width + 12, 20);
		ctx.fillStyle = "#fff"; ctx.fillText(text, x + 12, 21);
	});
	return canvas.toDataURL("image/jpeg", JPEG_QUALITY);
}

/** The closeup image and its visualRefs entry: a promise of [image, ref]. */
export async function studioCloseup(args, { s, receipt, ports }) {
	await loadViewWasm();
	let chosen;
	// the kernel answers a refusal with the protocol's code and words (src/kernel/camera-kernel.js)
	try { chosen = closeupTargets(args, s, receipt); } catch (error) { throw error?.refusal ? new StudioProtocolError(error.refusal, error.message) : error; }
	const { targets, ids } = chosen, figureHeightM = standingHeight();
	if (typeof ports.renderFrameBuffer !== "function") throw new StudioProtocolError("CAPABILITY_MISSING", "This editor cannot render a closeup.");
	let cameras = null, box = null, refused = null;
	// the pass rewraps what its render throws, so a refusal is kept here and thrown as itself
	const refuse = message => { refused = new StudioProtocolError("TARGET_NOT_READY", `visual "closeup": ${message}`); throw refused; };
	// stage.box(ids): the drawn box of the records (the kernel draws each sculpt from its recipe in the document, so the
	// rig's "still being drawn" refusal has no case); stage.shoot(camera, staged): one pane, the records `ids` alone of
	// the document's records with no figure, the stand-in at its spot (not shown in the top view)
	const within = async stage => {
		box = stage.box(ids);
		if (!box) refuse(`${targets.join(", ")} has nothing drawn yet.`);
		cameras = closeupCameras(box, { figureHeight: figureHeightM });
		const panes = [];
		for (const cam of cameras) panes.push((await stage.shoot(cam, { only: ids, standIn: { height: figureHeightM, at: figureSpot(box, cam.name), shown: cam.name !== "top" } })).slice());
		const pixels = new Uint8Array(panes.reduce((n, p) => n + p.length, 0));
		panes.reduce((at, p) => (pixels.set(p, at), at + p.length), 0);
		return closeupSheet(pixels, CLOSEUP_PANE.width, CLOSEUP_PANE.height, panes.length);
	};
	let sheet;
	try { sheet = (await ports.renderFrameBuffer(s.view.frame, { output: CLOSEUP_PANE, within })).data; } catch (error) { throw refused ?? error; }
	const names = cameras.map(c => c.name), round = v => v.map(n => Math.round(n * 100) / 100);
	const width = CLOSEUP_PANE.width * names.length, height = CLOSEUP_PANE.height;
	return [{ dataUrl: encode({ data: sheet, width, height }, names, figureHeightM), width, height, kind: "closeup", views: names, frames: [s.view.frame] },
		{ kind: "closeup", targets, drawn: ids, views: names, layout: `${names.length}x1, left to right`, frame: s.view.frame,
			bounds: { min: round(box.min), max: round(box.max), size: round(box.max.map((v, i) => v - box.min[i])) },
			figure: { heightM: figureHeightM, at: Object.fromEntries(names.filter(n => n !== "top").map(n => [n, round(figureSpot(box, n))])) } }];
}
