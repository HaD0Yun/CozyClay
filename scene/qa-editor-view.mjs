// node tools/run-qa.mjs --scene scene/qa-editor-view.mjs
// The big view of a module that names no editor view stands where its shot camera stands, also while an agent saves
// one revision after another, until the user moves the view: from then on it is the user's.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-view-")), host = openSceneHost();
// A shelf stands where the editor's own first view would be.
const revision = (name, x, cuts = "[]") => `export default function build({ THREE: T }) {
	const scene = new T.Scene(), camera = new T.PerspectiveCamera(40, 16 / 9, 0.1, 300);
	scene.background = new T.Color(0x9fb4c8);
	camera.position.set(${x}, 1.6, -6);
	camera.lookAt(0, 1, 0);
	const part = (name, color, size, at) => {
		const mesh = new T.Mesh(new T.BoxGeometry(...size), new T.MeshStandardMaterial({ color }));
		mesh.name = name; mesh.userData.cozyId = name.toLowerCase(); mesh.position.set(...at); scene.add(mesh);
	};
	part("${name}", 0xc0392b, [0.6, 1.8, 0.4], [0, 0.9, 0]);
	part("Shelf", 0x6b4a2b, [4, 4, 1.4], [2.2, 2, 2.8]);
	scene.add(new T.HemisphereLight(0xffffff, 0x888888, 3));
	return { id: "main", title: "Lobby", scene, camera, frames: 120, fps: 24, cuts: ${cuts} };
}
`;
const b = await cameraBrowser();
let server, url;
const stop = () => { server?.close(); server?.closeAllConnections(); };
const shows = name => b.waitFor(`[...document.querySelectorAll('.hierarchy-row')].some(row => row.textContent.includes('${name}'))`);
// How far the big view is from the shot camera: metres, and how much their directions differ.
const apart = `(() => {
	const { editorCam: view, shotCam: shot } = window.__cozyclay ?? {};
	return view && shot ? view.position.distanceTo(shot.position) + 1 - Math.abs(view.quaternion.dot(shot.quaternion)) : 99;
})()`;
const picture = async name => {
	if (!process.env.QA_SHOTS) return;
	await b.afterPaint();
	const { data } = await b.send("Page.captureScreenshot", { format: "png" });
	writeFileSync(join(process.env.QA_SHOTS, name + ".png"), Buffer.from(data, "base64"));
};
const open = async () => { await b.navigate(url); await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')"); };
const stands = (at, x) => Math.abs(at.pos.x - x) < 0.01 && Math.abs(at.pos.z + 6) < 0.01;
try {
	for (const [width, height] of [[1440, 900], [788, 598]]) {
		await b.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
		const file = join(folder, String(width), "content.js");
		mkdirSync(join(folder, String(width)));
		host.ensureScene(file);
		stop();
		server = await serveScene({ port: 0, file });
		url = `http://127.0.0.1:${server.address().port}/scene/`;
		await open();
		await b.sample("window.__cozyclay.editorCam.position.toArray().map(v => +v.toFixed(2)).join()", "value === '3.6,2.6,4.8'");

		// The agent's saves: the view goes to the new shot, twice.
		writeFileSync(file, revision("First", -2));
		await shows("First");
		await picture(`first-${width}`);
		await b.sample(apart, "value < 0.01");
		// No shot covers the frame: the card reads the module camera's own lens, not the prime nearest to it (28).
		await b.sample("document.querySelector('.dock-lens-scrub').textContent", "value.includes('27.8')");
		writeFileSync(file, revision("Second", 3));
		await shows("Second");
		await b.sample("window.__cozyclay.shotCam.position.x", "Math.abs(value - 3) < 0.01");
		await b.sample(apart, "value < 0.01");
		assert.ok(stands(await b.pose("editorCam"), 3), "the view is at the second revision's camera");
		await picture(`second-${width}`);
		// The camera drawn at the view's own eye is not in the way of a click on what the user sees.
		const spot = await b.evaluate(`(() => {
			const cam = window.__cozyclay.editorCam, box = document.querySelector('#stage canvas').getBoundingClientRect();
			const at = cam.position.clone().set(0, 1, 0).project(cam);
			return { x: box.left + (at.x + 1) / 2 * box.width, y: box.top + (1 - at.y) / 2 * box.height };
		})()`);
		for (const type of ["mousePressed", "mouseReleased"]) await b.mouse(type, { ...spot, button: "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
		await b.waitFor("document.querySelector('[data-node-id][aria-selected=true]')?.textContent.includes('Second')");

		// A save made while the scene is closed is seen from its shot too, with cuts as well.
		await b.navigate("about:blank");
		writeFileSync(file, revision("Third", -3, '[{ name: "One", start: 0 }, { name: "Two", start: 60 }]'));
		await open();
		await shows("Third");
		await b.sample(apart, "value < 0.01");
		// The shot's picture stays on its card while the big view looks through it.
		await b.click(".dock-shot-look");
		await b.waitFor("document.querySelector('.app').dataset.shotLook && document.querySelector('.vp-shot-preview').offsetWidth > 60");
		await picture(`look-${width}`);
		await b.click(".dock-shot-look");
		await b.waitFor("!document.querySelector('.app').dataset.shotLook");

		// The user moves the view: it stays there through a save and a reload.
		const { x, y } = await b.centre("#stage");
		await b.mouse("mouseMoved", { x, y });
		await b.mouse("mousePressed", { x, y, button: "middle", buttons: 4, clickCount: 1 });
		for (let i = 1; i <= 6; i++) await b.mouse("mouseMoved", { x: x + 20 * i, y: y + 8 * i, button: "middle", buttons: 4 });
		await b.mouse("mouseReleased", { x: x + 120, y: y + 48, button: "middle", buttons: 0, clickCount: 1 });
		await b.sample(apart, "value > 0.1");
		await b.afterPaint();
		const mine = await b.pose("editorCam");
		await picture(`moved-${width}`);
		writeFileSync(file, revision("Fourth", 1));
		await shows("Fourth");
		await b.afterPaint();
		const same = (now, words) => assert.ok(Math.hypot(now.pos.x - mine.pos.x, now.pos.y - mine.pos.y, now.pos.z - mine.pos.z) < 1e-3 && Math.abs(now.yaw - mine.yaw) < 1e-3, words);
		same(await b.pose("editorCam"), "a save leaves the user's view alone");
		await open();
		await b.afterPaint();
		same(await b.pose("editorCam"), "and so does a reload");
	}
	console.log("PASS the big view follows the shot of an agent's saves until the user moves it");
} finally {
	b.close();
	stop();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
