// The JS original of EditorCamSeed's camera (stage-canvas-rigs.jsx): editorFrameForSubject (stage-startup-defaults.js)
// over bodyScale (figure.js, the launched look) and aimAt (controls.jsx), then the YXZ rotation three.js sets, run in
// Node on generated subjects: none, the stage centre, rig and other models, scales at and past the clamp's ends,
// missing and zero scales. Prints { cases: [{ subject, position, quaternion }] }.
// Usage: node seed.mjs <repo root>
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = process.argv[2];
const THREE = await import(pathToFileURL(path.join(root, "node_modules/three/build/three.module.js")).href);
const { bodyScale } = await import(pathToFileURL(path.join(root, "src/lowvis/studio/figure.js")).href);
// editorFrameForSubject alone (the module's other imports reach the page): its source with THREE given
const defaults = readFileSync(path.join(root, "src/stage-startup-defaults.js"), "utf8");
const frameSource = defaults.slice(defaults.indexOf("export function editorFrameForSubject"), defaults.indexOf("export const DEFAULT_CAMERA_POSITION")).replace(/^export /gm, "");
const editorFrameForSubject = new Function("THREE", `${frameSource}; return editorFrameForSubject;`)(THREE);
const controls = readFileSync(path.join(root, "src/controls.jsx"), "utf8");
const aimSource = controls.slice(controls.indexOf("export function aimAt"), controls.indexOf("\n}\n", controls.indexOf("export function aimAt")) + 2).replace(/^export /gm, "");
const aimAt = new Function(`${aimSource}; return aimAt;`)();

const subjects = [null, {}, { x: 0, z: 0 }];
let seed = 7;
const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
for (const model of ["x-bot-tpose", "proxy-figure", undefined]) {
	for (const scale of [undefined, 0, -1, 0.2, 0.5, 0.72, 0.9, 1, 1.25, 1.3, 2, 6]) {
		const subject = { x: rand() * 20 - 10, z: rand() * 20 - 10 };
		if (model) subject.model = model;
		if (scale !== undefined) subject.scale = scale;
		subjects.push(subject);
	}
}
subjects.push({ x: 3, model: "x-bot-tpose", scale: 1 }, { z: -2, y: 4 });
const cases = subjects.map((subject) => {
	const cam = new THREE.PerspectiveCamera(50, 16 / 9, 0.05, 500);
	const { target, position } = editorFrameForSubject(subject && { ...subject, scale: bodyScale(subject) });
	cam.position.set(position.x, position.y, position.z);
	const angles = aimAt(cam.position, target);
	cam.rotation.order = "YXZ";
	cam.rotation.set(angles.pitch, angles.yaw, 0);
	return { subject, position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), yaw: angles.yaw, pitch: angles.pitch };
});
console.log(JSON.stringify({ cases }));
