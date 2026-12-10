// The v4 render sheet (the live query v4_render), laid out by the kernel: the viewport module's `v4.sheetCheck` and
// `v4_sheet` (crate cc-viewport v4_sheet.rs: the checks, the box filter, the dots, the tile labels in the built-in
// bitmap font and the tiling). One render per cell from the cell's own camera through the page's renderFrameBuffer
// (App.jsx: the kernel's capture, rows bottom first); the PNG is the page's encoder's (ports.encodePng). It answers the
// live query directly, not through an action receipt, so no 8 KiB cap applies.
import { loadViewWasm } from "./view-wasm.js";
import { v4_sheet as moduleSheet } from "./viewport/cc_viewport.js";

const now = () => globalThis.performance?.now?.() ?? Date.now();

/**
 * renderV4Sheet({ tile: { width, height }, columns, cells }, ports) -> { dataUrl, width, height, cells, ms }
 * cells: [{ frame, eye, quaternion, fovDeg, label?, fade?, dots? } | null], at most 32, row-major;
 * null is an empty tile. Throws when the sheet would pass 2576 px on a side.
 */
export async function renderV4Sheet(args, ports) {
	const t0 = now(), kernel = await loadViewWasm();
	kernel.view("v4.sheetCheck", { args: args ?? null });
	const { tile, cells } = args;
	const shots = [], sizes = [];
	for (const cell of cells) {
		if (cell === null) continue;
		const shot = await ports.renderFrameBuffer(cell.frame, { eye: cell.eye, quaternion: cell.quaternion, fovDeg: cell.fovDeg, output: { width: tile.width, height: tile.height }, fade: cell.fade ?? [] });
		if (!shot?.data) throw new Error(`v4_render: the renderer gave no pixels for frame ${cell.frame}.`);
		// a copy: the renderer may reuse its read-back buffer
		shots.push(Uint8Array.from(shot.data));
		sizes.push({ width: shot.width, height: shot.height });
	}
	const pixels = new Uint8Array(shots.reduce((n, s) => n + s.length, 0));
	shots.reduce((at, s) => (pixels.set(s, at), at + s.length), 0);
	const out = moduleSheet(pixels, JSON.stringify({ args, shots: sizes })), head = new DataView(out.buffer, out.byteOffset, 8);
	const sheet = { data: out.subarray(8), width: head.getUint32(0, true), height: head.getUint32(4, true) };
	const dataUrl = ports.encodePng(sheet.data, sheet);
	return { dataUrl, width: sheet.width, height: sheet.height, cells: cells.filter(Boolean).length, ms: Math.round(now() - t0) };
}
