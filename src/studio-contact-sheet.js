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

/** One snapshot per sheet. Standalone ports can reuse their read-back,
 * so preserve each tile after painting its overlays, before the next draw. */
function withRenderers(ports, work) {
	const draw = (render, copy) => async (cells, paint) => {
		const tiles = [];
		for (const cell of cells) {
			const tile = await paint(cell, render);
			tiles.push(copy ? { ...tile, data: Uint8Array.from(tile.data) } : tile);
		}
		return tiles;
	};
	if (ports.withFrameBuffers) return ports.withFrameBuffers((render, batch) => work(draw(render, false), batch));
	return work(draw((...args) => ports.renderFrameBuffer(...args), true));
}

export async function drawSheetTiles(ports, cells, paint) {
	return withRenderers(ports, draw => draw(cells, paint));
}

/** One snapshot and one compact read-back for the shot camera. Ports without
 * sheet support and devices that decline it use the same layout on the CPU. */
export async function renderShotSheet(ports, frames, grid) {
	return withRenderers(ports, async (draw, renderSheet) => {
		const bytes = grid.maxSide === undefined && await renderSheet?.(frames, grid);
		if (bytes) return sized(bytes);
		const tiles = await draw(frames, (frame, render) => render(frame));
		return buildContactSheet(tiles, null, grid);
	});
}

/** Concatenate the stable read-backs once for the kernel's binary interface. */
export function packTiles(tiles) {
	const pixels = new Uint8Array(tiles.reduce((n, s) => n + s.data.length, 0));
	const shots = [];
	let at = 0;
	for (const { data, width, height } of tiles) {
		pixels.set(data, at);
		at += data.length;
		shots.push({ width, height });
	}
	return { pixels, shots };
}

/** Render each frame synchronously or use the tiles already owned by the sheet. */
export function buildContactSheet(frames, render, { maxSide = 1600, columns = 3, rows = 2 } = {}) {
	const tiles = render ? frames.map(frame => {
		const { data, width, height } = render(frame);
		return { data: Uint8Array.from(data), width, height };
	}) : frames;
	const { pixels, shots } = packTiles(tiles);
	return sized(moduleSheet(pixels, JSON.stringify({ shots, maxSide, columns, rows })));
}
