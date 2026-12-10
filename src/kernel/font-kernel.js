// Tile labels on RGBA pictures, drawn by the kernel: the viewport module's `paint_label` (crate cc-viewport web.rs and
// lowvis_studio.rs over cc-told font.rs, a built-in 5x7 bitmap font, so every host draws the same pixels with no canvas
// and no font file). Characters: 0-9 a-z A-Z space : - / . _ #; any other character draws as a hollow box. The module is
// loaded when this file is first imported (Node reads it from disk).
import { loadViewWasm } from "./view-wasm.js";
import { paint_label as modulePaintLabel } from "./viewport/cc_viewport.js";

await loadViewWasm();

/**
 * Paint `text` on an RGBA buffer (changed in place) on a dark strip whose top-left corner is pixel (x, y), counted from
 * the image's top row; options { scale = 2, pad = 2, color = [255, 255, 255], background = [16, 16, 16], alpha = 0.72,
 * bottomUp = true } (bottomUp: the buffer's rows run bottom-up). Nothing outside the strip changes. Answers the strip
 * { x, y, width, height }, clipped to the image.
 */
export function paintLabel(data, width, height, x, y, text, options = {}) {
	return JSON.parse(modulePaintLabel(data, width, height, x, y, String(text), JSON.stringify(options ?? {})));
}
