// Exercise the user-facing File menu, the production encoder, and both sides
// of a cut. Only the browser's final download click is intercepted.
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

function twoCuts({ THREE: T }) {
	const scene = new T.Scene(), camera = new T.PerspectiveCamera(40, 16 / 9, 0.1, 1450);
	scene.background = new T.Color(0x070707);
	for (const [x, z, color] of [[0, 3, 0xde140a], [12, -3, 0x0ee213]]) {
		const cube = new T.Mesh(new T.BoxGeometry(2, 2, 1), new T.MeshBasicMaterial({ color }));
		cube.name = x ? "Far" : "Near";
		cube.position.set(x, 0, z);
		scene.add(cube);
	}
	// Two facades at 90 m and 400 m flank the subject across both cuts.
	const towers = new T.InstancedMesh(new T.BoxGeometry(), new T.MeshBasicMaterial(), 2);
	towers.setMatrixAt(0, new T.Matrix4().makeScale(22, 36, 1).setPosition(-36, 0, -83));
	towers.setMatrixAt(1, new T.Matrix4().makeScale(95, 160, 1).setPosition(160, 0, -393));
	scene.add(towers);
	return {
		id: "two-cuts", scene, camera, frames: 24, fps: 24, poster: 4,
		// An off-cycle cut makes a missing mosaic reset observable.
		cuts: [{ name: "Near", start: 0 }, { name: "Far", start: 10 }],
		cameraFrame(frame, cut) {
			camera.position.set(12 * cut, 0, 7);
			camera.lookAt(12 * cut, 0, 0);
		},
	};
}

function watchDownloads() {
	const click = HTMLAnchorElement.prototype.click;
	window.downloads = [];
	HTMLAnchorElement.prototype.click = function () {
		if (!this.download.endsWith(".mp4")) return click.call(this);
		window.downloads.push(fetch(this.href).then(response => response.blob()));
		window.dispatchEvent(new Event("qa:camera-state"));
	};
}

// Read the actual MP4, including all frames, independently from the editor.
async function inspect(index) {
	const url = await b.evaluate(`window.downloads[${index}].then(blob => new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(reader.result);
		reader.onerror = () => reject(reader.error);
		reader.readAsDataURL(blob);
	}))`);
	const path = join(root, index + ".mp4");
	const data = Buffer.from(url.split(",")[1], "base64");
	writeFileSync(path, data);
	const { streams: [video] } = JSON.parse(execFileSync("ffprobe", [
		"-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,duration", "-of", "json", path,
	]));
	const pixels = execFileSync("ffmpeg", ["-v", "error", "-i", path, "-vf", "scale=32:18:flags=area", "-vsync", "0", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]);
	assert.equal(pixels.length, 24 * 32 * 18 * 3, "all 24 frames decode");
	const at = (frame, x, y) => (frame * 32 * 18 + y * 32 + x) * 3;
	const samples = Array.from({ length: 24 }, (_, frame) => [...pixels.subarray(at(frame, 16, 9), at(frame, 16, 9) + 3)]);
	const background = frame => [pixels[at(frame, 4, 9)], pixels[at(frame, 25, 9)], pixels[at(frame, 4, 1)]];
	return { ...video, path, bytes: data.length, first: samples[0], second: samples[10], samples, background };
}

// Inspect the decoded clip at its native resolution. Mosaic frames retain
// sharp cell boundaries. Blurred frames spread every transition over many pixels.
function checkReference({ path, width, height, samples }) {
	assert.deepEqual([width, height], [1280, 720]);
	const rows = execFileSync("ffmpeg", ["-v", "error", "-i", path, "-vf", "crop=iw:2:0:ih/2", "-pix_fmt", "gray", "-f", "rawvideo", "-"]);
	assert.equal(rows.length, 24 * width * 2);
	const mosaic = [];
	for (const [frame, [red, green]] of samples.entries()) {
		assert.ok(frame < 10 ? red > green + 60 : green > red + 60, "reference follows cut at " + frame);
		const start = frame * width * 2;
		let edge = 0;
		for (let i = start + 1; i < start + width; i++) edge = Math.max(edge, Math.abs(rows[i] - rows[i - 1]));
		if (edge > 12) mosaic.push(frame);
	}
	assert.deepEqual(mosaic, [0, 4, 8, 10, 14, 18, 22], "one mosaic frame, three blurred frames, restart on cut");
}

const root = mkdtempSync(join(tmpdir(), "scene-export-"));
const file = join(root, "two.js");
writeFileSync(file, "export default " + twoCuts.toString());
const b = await cameraBrowser();
const server = await serveScene({ file, port: 0 });
try {
	await b.send("Page.addScriptToEvaluateOnNewDocument", { source: "(" + watchDownloads.toString() + ")()" });
	await b.navigate("http://127.0.0.1:" + server.address().port + "/scene/");
	await b.waitFor("window.__cozyclay?.editorCam && document.querySelectorAll('.tl-shot-block').length === 2");
	const initial = await b.evaluate("window.__cozyclay.tlFrame");
	const render = async (selector, index) => {
		await b.click("[data-testid=menu-file]");
		await b.click("[data-testid=topbar-export]");
		await b.arm("window.downloads.length > " + index, 40000);
		await b.click("[data-testid=" + selector + "]");
		await b.settled();
		const result = await inspect(index);
		assert.ok(result.bytes > 1000 && Math.abs(result.duration - 1) < 0.01, JSON.stringify(result));
		assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), initial, "export preserves playhead");
		console.log("PASS", selector, result.width, result.height, result.duration, result.bytes, result.first, result.second);
		return result;
	};
	const color = await render("export-video", 0);
	for (const [frame, [red, green]] of color.samples.entries()) {
		assert.ok(frame < 10 ? red > green + 60 : green > red + 60, "unexpected color at " + frame);
	}
	const depth = await render("export-depth-video", 1);
	assert.deepEqual([depth.width, depth.height], [color.width, color.height]);
	for (const [frame, pixel] of depth.samples.entries()) {
		assert.ok(Math.max(...pixel) - Math.min(...pixel) < 6);
		assert.ok(Math.abs(pixel[0] - (frame < 10 ? depth.first : depth.second)[0]) < 5);
		const [middle, distant, sky] = depth.background(frame);
		assert.ok(pixel[0] > middle + 10 && middle > distant + 10 && distant > sky + 5 && sky < 5,
			`depth at frame ${frame} (subject, 90 m, 400 m, sky) = ${[pixel[0], middle, distant, sky]}`);
	}
	assert.ok(Math.abs(depth.first[0] - depth.second[0]) > 5, "both depth planes are present");
	checkReference(await render("export-ai-reference", 2));
} catch (error) {
	console.error(await b.evaluate("document.body.innerText.slice(-380)").catch(() => ""));
	throw error;
} finally {
	b.close();
	server.closeAllConnections();
	server.close();
	rmSync(root, { recursive: true, force: true });
}
