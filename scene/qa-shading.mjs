import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveScene } from "../bin/scene/serve.mjs";
import { runTool } from "../bin/scene/tools.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

// One change per frame, viewed far outside a stock directional shadow box.
function build({ THREE: T, material, shadows, contactShadow }) {
	const scene = new T.Scene(), camera = new T.PerspectiveCamera(40, 16 / 9, .1, 200);
	camera.position.set(36, 3.5, 6);
	camera.lookAt(36, .65, 0);
	scene.background = new T.Color(0x8792ad);
	scene.fog = new T.Fog(0x8792ad, 4, 35);
	const sun = new T.DirectionalLight(0xffffff, 2.5);
	sun.position.set(-7, 7, 3);
	const group = new T.Group();
	group.name = "Test";
	group.position.x = 36;
	const floor = new T.Mesh(new T.PlaneGeometry(30, 30), material(0xeeeeee));
	floor.rotation.x = -Math.PI / 2;
	const color = 0xb7725c;
	const plain = material(color), grain = material(color, { grain: 1 });
	const soft = material(color, { soft: true });
	const ball = new T.Mesh(new T.SphereGeometry(.85, 40, 24), plain);
	ball.position.y = .85;
	group.add(floor, ball);
	scene.add(group, sun, new T.AmbientLight(0xffffff, .4));
	shadows(sun, ball, floor);
	const pad = contactShadow(group, .95, .7, .8);
	return {
		scene, camera, frames: 24,
		frame(f) {
			ball.castShadow = f === 1;
			ball.material = f === 2 ? grain : f === 3 ? soft : plain;
			pad.visible = f === 4 || f === 5;
			pad.position.x = f === 4 ? -2 : 2;
		},
	};
}

// The rear block's centre sorts ahead of the front one from just one
// camera angle. Both views still see the same opaque face at the centre.
function masonry({ THREE: T, scene, mesh, material }) {
	const shape = new T.BoxGeometry(4, 1.5, .2);
	mesh(scene, shape, material(0xff2222, { grain: .32, soft: .022 }), -1, 0, .25);
	mesh(scene, shape, material(0x2222ff, { grain: .32, soft: .025 }), 1, 0, 0);
	scene.add(new T.AmbientLight(0xffffff, 2));
	return { shot: f => [f ? 1.7 : -1.7, 0, 5, 0, 0, .25, 42] };
}

function highlights({ THREE: T, scene, studio, orbit, mesh, material, tube, track }) {
	scene.background = new T.Color(0x090909);
	const finish = material(0xffe0ad, { mottle: 0x90c3ef, grain: .3, grainScale: [3, .6, 1], roughness: .22, metalness: .87 });
	mesh(scene, new T.SphereGeometry(.72, 64, 32), finish);
	const shape = tube([[-1, 0, 0], [-1, 1, 0]], t => .14 * (1 - t));
	mesh(scene, shape, finish);
	return {
		shot: () => orbit([0, 0, 0], 2),
		frame(f) {
			studio(track(f, [[0, 0], [1, 4.2]]), f === 2 ? 2 : 0);
			shape.update([[-1, -.5, 0], [-.9, .5, f * .12]]);
		},
	};
}

function backdrop({ THREE: T, scene, sky, mesh, span }) {
	sky(0x888888, 0x0033ff, 0xff3300);
	const bar = mesh(scene, new T.BoxGeometry(), new T.MeshBasicMaterial({ color: 0xffffff }), 0, 0, 0, .12);
	return {
		shot: () => [0, 0, 4, 0, 0, 0, 50],
		frame(f) { span(bar, [0, -.8, 0], [f ? -1 : 1, .8, 0]); },
	};
}

const temp = mkdtempSync(join(tmpdir(), "cozy-shading-"));
const file = join(temp, "content.js");
writeFileSync(file, "export default " + build.toString());
const server = await serveScene({ file, port: 0 });
const options = { file, port: server.address().port };
const b = await cameraBrowser();
try {
	await b.navigate("http://127.0.0.1:" + options.port + "/scene/");
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.shot-filmstrip canvas[data-frame]')");
	const frames = [0, 1, 2, 3, 4, 5, 0];
	const sheet = await runTool(options, "scene_capture", { frames });
	// JPEG blocks start at the same offset in every tile. Compare the
	// displaced shadow, surface and contact regions against the first tile.
	const tile = ({ columns, stepX, stepY, tileWidth: w, tileHeight: h, image }) => (async () => {
		const img = new Image();
		img.src = "data:image/jpeg;base64," + image;
		await img.decode();
		const ctx = Object.assign(document.createElement("canvas"), { width: img.width, height: img.height }).getContext("2d");
		ctx.drawImage(img, 0, 0);
		const pixels = i => ctx.getImageData(i % columns * stepX, Math.floor(i / columns) * stepY, w, h).data;
		const base = pixels(0);
		return [1, 2, 3, 4, 5, 6].map(i => {
			const frame = pixels(i);
			let left = 0, right = 0, brighter = 0, darker = 0, changed = 0;
			for (let p = 0; p < frame.length; p += 4) {
				const delta = frame[p + 1] - base[p + 1];
				if (Math.abs(delta) < 10) continue;
				changed++;
				if (delta > 0) brighter++;
				else darker++;
				if ((p / 4) % w < w / 2) left++;
				else right++;
			}
			return { left, right, brighter, darker, changed };
		});
	})();
	const changes = await b.evaluate("(" + tile.toString() + ")(" + JSON.stringify(sheet) + ")");
	const [cast, grain, soft, left, right, reset] = changes;
	const detail = JSON.stringify(changes);
	assert.ok(cast.darker > 300 && cast.right > cast.left, detail);
	assert.ok(grain.darker > 50 && grain.brighter > 50, detail);
	assert.ok(soft.brighter > 300, detail);
	assert.ok(left.left > 300 && left.right === 0, detail);
	assert.ok(right.right > 300 && right.left === 0, detail);
	assert.equal(reset.changed, 0, detail);
	console.log("PASS live captures show directional shadows, grain, soft edges and moving contacts with stable seeks");

	// Capture across intensity changes without a single display frame between
	// samples. A stale stage would show the same brightness at every time.
	const light = await runTool(options, "scene_write", {
		revision: sheet.revision, source: "export default " + highlights.toString(), frames: [0, 1, 0, 2, 1, 2, 0],
	});
	assert.ok(light.image, light.preview.error || light.preview.captureError);
	const sample = { ...light.preview.sheet, image: light.image };
	const levels = await b.evaluate("(" + tile.toString() + ")(" + JSON.stringify(sample) + ")");
	const [on, off, rotated, again, turned, last] = levels;
	assert.ok(on.brighter > 5000 && rotated.brighter > 5000, JSON.stringify(levels));
	assert.deepEqual([off.changed, last.changed], [0, 0]);
	assert.deepEqual(on, again);
	assert.deepEqual(rotated, turned);
	assert.notDeepEqual(on, rotated);
	console.log("PASS animated light intensity and rotation follow out-of-order captures and repeated seeks");

	const test = await runTool(options, "scene_write", {
		revision: light.revision, source: "export default " + backdrop.toString(), frames: [0, 1, 0, 1, 1, 0, 0],
	});
	assert.ok(test.image, test.preview.error || test.preview.captureError);
	const skySheet = { ...test.preview.sheet, image: test.image };
	const [flip, restore] = await b.evaluate("(" + tile.toString() + ")(" + JSON.stringify(skySheet) + ")");
	assert.ok(flip.changed > 500 && restore.changed === 0, JSON.stringify(flip));
	const gradient = ({ tileHeight, tileWidth, image }) => (async () => {
		const img = new Image();
		img.src = "data:image/jpeg;base64," + image;
		await img.decode();
		const ctx = Object.assign(document.createElement("canvas"), { width: img.width, height: img.height }).getContext("2d");
		ctx.drawImage(img, 0, 0);
		const sample = y => ctx.getImageData(tileWidth / 4, y, 1, 1).data;
		const top = sample(tileHeight * .1), bottom = sample(tileHeight * .9);
		return top[2] - top[0] > 25 && bottom[0] - bottom[2] > 25;
	})();
	assert.ok(await b.evaluate("(" + gradient.toString() + ")(" + JSON.stringify(skySheet) + ")"));
	console.log("PASS sky follows camera latitude and native parts fit contacts on repeated seeks");
	const blocks = await runTool(options, "scene_write", {
		revision: test.revision, source: "export default " + masonry.toString(), frames: [0, 1, 0],
	});
	assert.ok(blocks.image, blocks.preview.error || blocks.preview.captureError);
	const faces = ({ stepX, stepY, columns, tileWidth, tileHeight, image }) => (async () => {
		const img = new Image();
		img.src = "data:image/jpeg;base64," + image;
		await img.decode();
		const ctx = Object.assign(document.createElement("canvas"), { width: img.width, height: img.height }).getContext("2d");
		ctx.drawImage(img, 0, 0);
		return [0, 1, 2].map(i => {
			const x = i % columns * stepX + tileWidth / 2, y = Math.floor(i / columns) * stepY + tileHeight / 2;
			const [red, , blue] = ctx.getImageData(x, y, 1, 1).data;
			return red - blue;
		});
	})();
	const centers = await b.evaluate("(" + faces.toString() + ")(" + JSON.stringify({ ...blocks.preview.sheet, image: blocks.image }) + ")");
	assert.ok(centers.every(value => value > 80), JSON.stringify(centers));
	console.log("PASS overlapping solid blocks keep the front face across both sort orders");
	// Runtime errors point into the rejected source, never the restored file.
	const rejected = "export default ({ THREE: T, scene, mesh }) => {\r\n" +
		"  const paint = new T.MeshBasicMaterial(); const shape = new T.BoxGeometry();\r\n" +
		"  mesh(scene, paint, shape);\r\n}";
	await assert.rejects(runTool(options, "scene_write", { revision: blocks.revision, source: rejected }),
		error => /Geometry and material are reversed/.test(error.message) &&
			/Scene 3:3 near .*mesh\(scene, paint, shape\)/.test(error.message) && !error.message.includes("http://"));
	const restored = await runTool(options, "scene_read");
	assert.equal(restored.revision, blocks.revision);
	const capture = await runTool(options, "scene_write", {
		revision: restored.revision, frames: [0, 91],
		source: "export default () => ({ shot:()=>[0,0,4,0,0,0],\n frame(f){ if(f===91) throw Error('at contact') } })",
	});
	assert.match(capture.preview.captureError, /at contact.*Scene 2:\d+ near .*f===91/);
	assert.equal((await runTool(options, "scene_read")).revision, capture.revision);
	console.log("PASS diagnostics locate the rejected build and the failing capture without exposing the browser stack");
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	rmSync(temp, { recursive: true, force: true });
}
