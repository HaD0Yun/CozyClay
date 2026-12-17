import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { cameraBrowser, savedScene } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
const roots = `(${savedScene}?.objects ?? []).filter(o => o.assetId)`;
const rows = () => b.evaluate(roots);
const formats = ["glb", "obj", "fbx"];
const files = formats.map(ext => [ext, readFileSync(new URL("./fixtures/unit-cube." + ext, import.meta.url)).toString("base64")]);
const ready = "window.__cozyclay?.editorCam && document.querySelector('.viewport')";
const waitFor = (count, clay = false) =>
	b.sample(roots, `value.length === ${count} && (!${clay} || value.at(-1).clay)`);

try {
	await b.waitFor(ready);
	const accepted = await b.evaluate(`(async () => {
		const d = new DataTransfer(), canvas = document.createElement("canvas");
		canvas.width = 40;
		canvas.height = 20;
		canvas.getContext("2d").fillRect(0, 0, 40, 20);
		const image = await new Promise(resolve => canvas.toBlob(resolve));
		d.items.add(new File([image], "Backdrop.png", {type:"image/png"}));
		for (const [ext, data] of ${JSON.stringify(files)}) {
			const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0));
			d.items.add(new File([bytes], "Model-" + ext + "." + ext));
		}
		const viewport = document.querySelector(".viewport");
		for (const type of ["dragenter", "dragover", "drop"]) {
			const e = new DragEvent(type, { dataTransfer: d, bubbles: true, cancelable: true });
			if (viewport.dispatchEvent(e)) return type;
		}
		return "accepted";
	})()`);
	assert.equal(accepted, "accepted");
	await waitFor(4);
	const original = await rows();
	assert.deepEqual(original.map(o => o.name), ["Backdrop", ...formats.map(ext => "Model-" + ext)]);
	assert.deepEqual(original.map(o => o.renderer), ["cutout", "mesh", "mesh", "mesh"]);
	assert.equal(original[0].aspect, 2);
	assert.equal(new Set(original.map(o => o.id)).size, 4);
	assert.equal(new Set(original.map(o => o.assetId)).size, 4);
	for (const o of original) {
		assert.ok(o.height > 0, o.name);
		if (o.renderer === "mesh") assert.ok(o.footprint.width > 0 && o.footprint.depth > 0, o.name);
		assert.ok([o.x, o.y, o.z].every(Number.isFinite));
	}
	const last = original.at(-1);
	const node = `[data-node-id="object:${last.id}"] .hierarchy-row`;
	await b.click(node);
	await b.waitFor("document.querySelector('[data-field=mesh-height]')");
	assert.equal(await b.evaluate("document.querySelector('[data-field=mesh-height]').valueAsNumber"), last.height);
	await b.click("[data-field=mesh-clay]");
	await waitFor(4, true);
	// Older builds could leave the library hidden behind a removed expand control.
	await b.evaluate("localStorage.setItem('cozyclay.dock.content-collapsed.v1', '1')");
	await b.navigate(b.base);
	await b.waitFor(ready);
	await waitFor(4);
	assert.deepEqual((await rows()).map(o => o.assetId), original.map(o => o.assetId));
	assert.equal((await rows()).at(-1).clay, true);
	const ids = await b.evaluate(`new Promise((resolve,reject) => {
		const request = indexedDB.open('cozyclay.assets');
		request.onsuccess = () => {
			const db = request.result;
			const stored = db.transaction('images').objectStore('images').getAllKeys();
			stored.onsuccess = () => { db.close(); resolve(stored.result); };
			stored.onerror = () => reject(stored.error);
		};
		request.onerror = () => reject(request.error);
	})`);
	assert.ok(original.every(o => ids.includes(o.assetId)));
	console.log("PASS viewport PNG, GLB, OBJ, FBX drop, inspector edits and asset references after reload");
	assert.equal(await b.evaluate("!!document.querySelector('.dock-tabs,.assets-pane,[data-asset-key]')"), false);
	await b.click("[data-testid=viewport-add]");
	await b.waitFor("document.querySelector('[data-add=import-character]')");
	assert.equal(await b.evaluate("!!document.querySelector('[data-add=character],[data-add=capsule],.add-object-swatch.cube')"), false);
	assert.ok(await b.evaluate("document.querySelector('.bottom-timeline').offsetHeight > 0"));
	console.log("PASS timeline and file imports without preset tiles");
} finally { b.close(); }
