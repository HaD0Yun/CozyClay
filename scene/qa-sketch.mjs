// QA_URL=http://127.0.0.1:5196/scene/ QA_FIRST_OPEN=1 node tools/qa-browser.mjs -- node scene/qa-sketch.mjs
import assert from "node:assert/strict";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
const trigger = "[data-testid=shading-trigger]";
const sketch = "[data-testid=shading-sketch]";
const width = ".sketch-width input";
const paint = ".sketch-paint input";
const gate = ".scene-shot-frame";
const tile = "document.querySelector('.shot-filmstrip canvas[data-frame]')";
const exists = selector => `document.querySelector('${selector}')`;
const { waitFor } = b;
const open = () => b.change(exists(sketch), () => b.click(trigger));
const enter = () => b.change(exists(gate), () => b.click(".dock-shot-look"));
// Check actual capture bytes, so a white error frame or a desaturated,
// fully shaded picture cannot pass as clean black lines on white paper.
const pixels = `(() => {
	const canvas = ${tile};
	if (!canvas) return {};
	const data = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
	let ink = 0, white = 0, chroma = 0;
	for (let i = 0; i < data.length; i += 4) {
		const [r, g, b] = [data[i], data[i + 1], data[i + 2]];
		if (r !== g || r !== b) chroma++;
		if (r === 255 && g === 255 && b === 255) white++;
		if (r < 200) ink++;
	}
	return { ink, paper: white * 4 / data.length, chroma };
})()`;

try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1563, height: 1099, deviceScaleFactor: 1, mobile: false });
	await waitFor(tile);
	assert.equal(await b.evaluate("document.querySelectorAll('.vp-mode-toolbar, .vp-mode-key').length"), 0);
	await enter();
	await open();
	assert.equal(await b.evaluate(`${exists(sketch)}.ariaChecked`), "false");
	// The thumbnail uses the same offscreen colour pass as the video.
	// Keep the original bytes in the browser to compare the identical frame.
	await b.evaluate(`window.initialTile = ${tile}.toDataURL()`);
	const frame = await b.evaluate("window.__cozyclay.tlFrame");
	await b.change(exists(width), () => b.click(sketch));
	await waitFor(`${tile} && ${tile}.toDataURL() !== window.initialTile`);
	assert.equal(await b.evaluate(`${exists(paint)}.valueAsNumber`), 0);
	const drawing = await b.evaluate(pixels);
	assert.equal(drawing.chroma, 0);
	assert.ok(drawing.paper > .5 && drawing.ink > 0, JSON.stringify(drawing));
	await b.change(`${pixels}.chroma > 0`, () => b.click(paint));
	const amount = await b.evaluate(`${exists(paint)}.valueAsNumber`);
	assert.ok(amount > 0 && amount < 1);
	await b.change(`!${exists(width)}`, b.escape);
	assert.ok(await b.evaluate(`!!${exists(gate)}`), "Escape closes shading without exiting the camera");
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), frame);
	await open();
	await b.change(`${exists(width)}.valueAsNumber > 1`, () => b.click(width));
	const chosen = await b.evaluate(`${exists(width)}.valueAsNumber`);
	await b.navigate(b.base);
	await waitFor(tile);
	await open();
	assert.equal(await b.evaluate(`${exists(sketch)}.ariaChecked`), "true");
	assert.equal(await b.evaluate(`${exists(width)}.valueAsNumber`), chosen);
	assert.equal(await b.evaluate(`${exists(paint)}.valueAsNumber`), amount);
	await b.change(`${pixels}.chroma === 0`, async () => {
		await b.evaluate(`${exists(paint)}.focus()`);
		for (const type of ["keyDown", "keyUp"]) {
			await b.send("Input.dispatchKeyEvent", { type, key: "Home", code: "Home", windowsVirtualKeyCode: 36 });
		}
	});
	assert.equal(await b.evaluate(`${exists(paint)}.valueAsNumber`), 0);
	await b.change(`!${exists(sketch)}`, () => b.click('[data-vp-menu="shading"] [role=menuitemradio]'));
	await open();
	assert.equal(await b.evaluate(`${exists(sketch)}.ariaChecked`), "false");
	assert.equal(await b.evaluate(`!!${exists(width)}`), false);
	console.log("PASS Sketch uses black lines on white, restores colour on demand, keeps camera, playhead and line settings");
} finally {
	b.close();
}
