#!/usr/bin/env node
// The viewport canvas (src/kernel/view-canvas.js): the session is drawn into the canvas's own WebGPU context
// (`present`, nothing read back) at the main pane's corner, again in a pixel reader's task (`presentNow`), and a canvas that gives no WebGPU context shows the
// read-back picture on a 2D context as before. Runs with a stand-in DOM and kernel (no browser).
import assert from "node:assert/strict";
import { kernelCanvas } from "../src/kernel/view-canvas.js";

function dom() {
	const made = [];
	globalThis.devicePixelRatio = 2;
	globalThis.ImageData = class { constructor(data, width, height) { Object.assign(this, { data, width, height }); } };
	globalThis.document = {
		createElement: () => {
			const puts = [];
			const canvas = { dataset: {}, style: {}, width: 0, height: 0, puts, removed: false, getBoundingClientRect: () => ({ x: 10, y: 20, width: 300, height: 200 }), getContext: kind => (kind === "2d" ? { putImageData: (image, x, y) => puts.push({ image, x, y }) } : null), remove() { this.removed = true; } };
			made.push(canvas);
			return canvas;
		},
	};
	globalThis.__cozyclay = { mainPane: { getBoundingClientRect: () => ({ x: 40, y: 30, width: 200, height: 150 }) } };
	return { made, host: { appendChild() {} } };
}

const record = { sign: "kernel-viewport-paint", width: 400, height: 300, report: {}, skipped: {} };

// a kernel with a stage context: present, at the pane's corner on the drawing buffer, nothing read back
{
	const { host } = dom();
	const calls = [];
	const kernel = {
		attach: (view, canvas) => { calls.push(["attach", view, canvas.width, canvas.height]); return { format: "Bgra8Unorm" }; },
		present: (view, x, y, canvas) => { calls.push(["present", view, x, y, canvas.width, canvas.height]); return record; },
		paint: async () => { throw new Error("the live stage must not read back"); },
		detach: view => calls.push(["detach", view]),
	};
	const painter = kernelCanvas({ kernel, view: "main-1", host });
	assert.deepEqual([painter.canvas.width, painter.canvas.height], [600, 400], "drawing buffer = box x dpr");
	assert.equal(painter.stage(), null, "no context before the first paint");
	const info = await painter.paintNow();
	assert.equal(info.failed, null);
	assert.deepEqual(info.last, record);
	assert.equal(painter.stage(), "webgpu");
	// (40 - 10) x 2, (30 - 20) x 2
	assert.deepEqual(calls, [["attach", "main-1", 600, 400], ["present", "main-1", 60, 20, 600, 400]]);
	await painter.paintNow();
	assert.equal(calls.filter(c => c[0] === "attach").length, 1, "attached once");
	// a reader of the canvas's pixels draws it again in its own task (synchronously)
	assert.equal(painter.presentNow(), true);
	assert.deepEqual(calls.at(-1), ["present", "main-1", 60, 20, 600, 400]);
	assert.equal(painter.info().paints, 3);
	painter.remove();
	assert.deepEqual(calls.at(-1), ["detach", "main-1"]);
}

// a canvas without a WebGPU context: the picture read back and put at the same corner
{
	const { host } = dom();
	const rgba = new Uint8Array(400 * 300 * 4);
	const kernel = {
		attach: () => { throw new Error("no webgpu context"); },
		present: () => { throw new Error("not attached"); },
		paint: async () => ({ rgba, ...record }),
	};
	const warn = console.warn;
	console.warn = () => {};
	const painter = kernelCanvas({ kernel, view: "main-2", host });
	const info = await painter.paintNow();
	console.warn = warn;
	assert.equal(info.failed, null);
	assert.equal(painter.stage(), "2d");
	assert.deepEqual(info.last, record, "the record without its pixels");
	assert.equal(painter.canvas.puts.length, 1);
	assert.deepEqual([painter.canvas.puts[0].x, painter.canvas.puts[0].y, painter.canvas.puts[0].image.width], [60, 20, 400]);
	assert.equal(painter.presentNow(), false, "a 2D canvas keeps its pixels");
}

console.log("view canvas: present path and read-back fallback pass");
