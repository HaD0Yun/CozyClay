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
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	rmSync(temp, { recursive: true, force: true });
}
