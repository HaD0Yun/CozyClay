// node tools/run-qa.mjs --scene scene/qa-habits.mjs
// A page of plain three.js as a scene: add-ons, an environment made by the renderer, a loop and passes. It looks the same
// when the page is opened again and in a film, and a save that never ends leaves the scene before it in place.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const page = glow => `import * as THREE from "three";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { ShaderPass } from "three/addons/postprocessing/ShaderPass.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { GUI } from "three/addons/libs/lil-gui.module.min.js";
new GUI().add({ glow: 1 }, "glow");
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
document.body.appendChild(renderer.domElement);
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(40, innerWidth / innerHeight, 0.1, 50);
scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment(), 0.04).texture;
const ball = new THREE.Mesh(new THREE.SphereGeometry(1, 64, 32), new THREE.MeshStandardMaterial({ color: "#f00", metalness: 1, roughness: 0.3 }));
ball.name = "Ball";
scene.add(ball);
const composer = new EffectComposer(renderer);
composer.addPass(new RenderPass(scene, camera));
${glow ? `composer.addPass(new ShaderPass({ uniforms: { tDiffuse: { value: null } }, vertexShader: "varying vec2 at;void main(){at=uv;gl_Position=vec4(position.xy,0.,1.);}", fragmentShader: "uniform sampler2D tDiffuse;varying vec2 at;void main(){gl_FragColor=texture2D(tDiffuse,at).grba;}" }));` : ""}
composer.addPass(new OutputPass());
renderer.setAnimationLoop(time => { camera.position.set(Math.sin(time / 9000), 0, 4); camera.lookAt(0, 0, 0); composer.render(); });`;
const folder = mkdtempSync(join(tmpdir(), "qa-habits-")), file = join(folder, "content.js"), host = openSceneHost(), tools = host.openTools();
const b = await cameraBrowser();
host.ensureScene(file);
const server = await serveScene({ port: 0, file, sceneId: "qa-habits" }), port = server.address().port, url = `http://127.0.0.1:${port}/scene/`;
const tool = (name, args = {}) => tools({ file, port }, "scene_" + name, args);
const open = async () => { await b.navigate(url); await b.waitFor("window.__cozyclay?.shotCam"); };
const pixel = (input, ...select) => [...execFileSync("ffmpeg", ["-v", "error", ...(typeof input === "string" ? ["-i", input] : ["-f", "mjpeg", "-i", "-"]), "-vf", [...select, "crop=8:8:(iw-8)/2:(ih-8)/2,scale=1:1"].join(","), "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], { input: typeof input === "string" ? undefined : input })];
const look = async frame => Buffer.from((await tool("capture", { frame })).image, "base64");
try {
	await open();
	const plain = await tool("write", { source: page(false), frames: [0] });
	assert.equal(plain.preview.error ?? plain.preview.captureError, undefined);
	assert.deepEqual(plain.preview.objects.map(row => row.name), ["Ball"]);
	const [r, g] = pixel(await look(0));
	assert.ok(r > 60 && g < r / 3, "metal shows the environment the renderer made: " + [r, g]);
	await tool("write", { source: page(true), revision: plain.revision });
	const passed = await look(60), [r2, g2] = pixel(passed);
	assert.ok(g2 > 60 && r2 < g2 / 3, "the scene's own passes are in the picture: " + [r2, g2]);
	const film = await tool("export", { height: 360 }), filmed = pixel(film.file, "select=eq(n\\,60)");
	assert.ok(filmed.every((value, i) => Math.abs(value - pixel(passed)[i]) < 14), "and in the film: " + filmed);
	assert.equal(await b.evaluate("document.body.querySelectorAll(':scope > canvas, .lil-gui').length"), 0, "neither the scene's canvas nor an add-on's panel is on the editor's page");

	await open();
	assert.ok((await look(60)).equals(passed), "a page opened anew shows the same");
	const began = Date.now(), { revision } = await tool("read");
	await assert.rejects(tool("write", { source: "const all=[];for(;;)all.push(new T.BoxGeometry(1,1,1,20,20,20))", revision, frames: [0] }), /Restored the previous file\. The scene (did not finish|filled the memory).* a loop does not end.*for\(;;\)/s);
	assert.ok(Date.now() - began < 16000, "within the time an answer is waited for");
	assert.ok((await look(60)).equals(passed), "the scene before is still there");

	// The browser takes the canvas away and gives another.
	await b.evaluate("(window.before = document.querySelector('.stage canvas'), window.lost = window.before.getContext('webgl2').getExtension('WEBGL_lose_context'), window.lost.loseContext(), setTimeout(() => window.lost.restoreContext(), 300), 0)");
	await b.waitFor("document.querySelector('.stage canvas') && document.querySelector('.stage canvas') !== window.before", 20000);
	// The scene is built again for it, which a slow page takes its time for.
	let r3, g3;
	for (const until = Date.now() + 30000; !(g3 > 60) && Date.now() < until;) {
		await new Promise(resolve => setTimeout(resolve, 500));
		const picture = await look(60).catch(() => null);
		if (picture) [r3, g3] = pixel(picture);
	}
	assert.ok(g3 > 60 && r3 < g3 / 3, "a new canvas gets its environment again: " + [r3, g3]);
	console.log("PASS a page of plain three.js is a scene, opened again and filmed too");
} finally {
	await b.close?.();
	server.close();
	server.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
