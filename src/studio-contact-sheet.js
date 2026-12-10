// verify_result's contact sheet, laid out by the kernel: which frames of the range it shows, its grid, how each shot
// render shrinks and where it lands on the one image the agent sees (viewport module, crate cc-viewport
// contact_sheet.rs, with v4_sheet.rs's box filter, dots and tiling). Each export keeps the name and arguments of the
// JS it replaced and is one call of the kernel; App.jsx supplies the render and the encoder.
import { loadViewWasm } from "./kernel/view-wasm.js";
import { contact_sheet as moduleSheet, sheet_dots as moduleDots } from "./kernel/viewport/cc_viewport.js";

const kernel = await loadViewWasm();
const sized = out => {
	const head = new DataView(out.buffer, out.byteOffset, 8);
	return { data: out.subarray(8), width: head.getUint32(0, true), height: head.getUint32(4, true) };
};

/** Up to 6 frames spread evenly over a half-open range, first and last included; "whole_clip" (or no range) is
 * timeline frames 0..frameCount-1. */
export const sampleContactSheetFrames = (range, frameCount, count) => kernel.view("sheet.frames", { range: range ?? null, frameCount, ...(count === undefined ? {} : { count }) });

/** The grid of a sheet: { columns, rows, layout }. */
export const sheetGrid = (frameCount, viewCount = 0) => kernel.view("sheet.grid", { frameCount, viewCount });

export const CONTACT_SHEET_LAYOUT = sheetGrid(6).layout;

/** Square tile side for a grid of own-camera views (the sheet stays within 1600x900). */
export const viewTileSide = (grid, maxSide) => kernel.view("sheet.tileSide", { grid: { columns: grid.columns, rows: grid.rows }, ...(maxSide === undefined ? {} : { maxSide }) });

/** Paint dots on a bottom-up RGBA buffer, in place: { x, y (from the bottom row), r, color [r,g,b], alpha 0..1, ring }. */
export function paintDots(data, width, height, dots) {
	moduleDots(data, width, height, JSON.stringify(dots));
	return data;
}

/** Render each frame (render(frame) -> { data, width, height }, rows bottom-up), and let the kernel shrink and tile
 * them (3x2 unless columns and rows say) into one bottom-up buffer whose longest side is at most maxSide. */
export function buildContactSheet(frames, render, { maxSide = 1600, columns = 3, rows = 2 } = {}) {
	const shots = [], sizes = [];
	for (const frame of frames) {
		const shot = render(frame);
		// a copy: the renderer may reuse its read-back buffer
		shots.push(Uint8Array.from(shot.data));
		sizes.push({ width: shot.width, height: shot.height });
	}
	const pixels = new Uint8Array(shots.reduce((n, s) => n + s.length, 0));
	shots.reduce((at, s) => (pixels.set(s, at), at + s.length), 0);
	return sized(moduleSheet(pixels, JSON.stringify({ shots: sizes, maxSide, columns, rows })));
}
