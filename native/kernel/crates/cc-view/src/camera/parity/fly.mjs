// The JS original of the editor navigation (controls.jsx FlyControls: its listeners and its useFrame), run in Node
// with three.js and a stand-in for the page (an element, window and document that keep listeners; React's hooks
// called once): WASD walking and the crane during a right-drag fly at fixed frame steps, Shift, the wheel's fly
// speed, and a look, pan, orbit and dolly between them. Prints { scenarios: [{ events, frames: [camera...] }] }.
// Usage: node fly.mjs <repo root>
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = process.argv[2];
const THREE = await import(pathToFileURL(path.join(root, "node_modules/three/build/three.module.js")).href);
const { stepFlySpeed } = await import(pathToFileURL(path.join(root, "src/fly-speed.js")).href);
// controls.jsx with its imports given by this stand-in (it has no JSX: the component returns null)
const source = readFileSync(path.join(root, "src/controls.jsx"), "utf8").replace(/^import .*$/gm, "").replace(/^export /gm, "");

const makeTarget = () => {
	const listeners = new Map();
	return {
		listeners,
		addEventListener: (type, fn, capture) => { const key = `${type}:${capture === true ? "capture" : "bubble"}`; if (!listeners.has(key)) listeners.set(key, []); listeners.get(key).push(fn); },
		removeEventListener: () => {},
		fire(type, event) { for (const phase of ["capture", "bubble"]) for (const fn of listeners.get(`${type}:${phase}`) ?? []) fn(event); },
	};
};

function run(events) {
	const element = Object.assign(makeTarget(), { style: {}, tabIndex: -1, focus() {}, setPointerCapture() {}, hasPointerCapture: () => false, releasePointerCapture() {} });
	const win = makeTarget();
	const doc = Object.assign(makeTarget(), { pointerLockElement: null, activeElement: null });
	let frameFn = null;
	const effects = [];
	const scope = {
		useEffect: (fn) => effects.push(fn), useRef: (v) => ({ current: v }), useFrame: (fn) => { frameFn = fn; },
		useThree: () => ({ gl: { domElement: element }, invalidate() {} }), THREE, noteCameraGesture() {}, announceNav() {}, stepFlySpeed,
		window: win, document: doc, requestAnimationFrame: () => 1, cancelAnimationFrame() {},
	};
	const FlyControls = new Function(...Object.keys(scope), `${source}; return FlyControls;`)(...Object.values(scope));
	const cam = new THREE.PerspectiveCamera(55, 16 / 9, 0.1, 100);
	cam.position.set(1.5, 1.7, 4);
	const look = { current: { yaw: 0.3, pitch: -0.2 } };
	let speed = 1;
	FlyControls({ enabled: true, camRef: { current: cam }, look, getPivot: () => ({ x: 0, y: 1, z: 0 }), speed, onSpeedChange: (f) => { speed = f(speed); } });
	for (const fn of effects) fn();
	const frames = [];
	const pointer = (type, e) => {
		const ev = { pointerId: 1, pointerType: "mouse", altKey: false, movementX: 0, movementY: 0, preventDefault() {}, stopPropagation() {}, type, ...e };
		element.fire(type, ev);
		if (type === "pointerup") win.fire(type, ev);
	};
	for (const e of events) {
		if (e.t === "down") pointer("pointerdown", { button: e.button, clientX: e.x, clientY: e.y, altKey: !!e.alt });
		else if (e.t === "move") pointer("pointermove", { button: -1, clientX: e.x, clientY: e.y });
		else if (e.t === "up") pointer("pointerup", { button: e.button, clientX: e.x, clientY: e.y });
		else if (e.t === "wheel") element.fire("wheel", { deltaY: e.dy, preventDefault() {} });
		else if (e.t === "keydown") win.fire("keydown", { code: e.code, key: e.key ?? e.code, preventDefault() {}, stopPropagation() {} });
		else if (e.t === "keyup") win.fire("keyup", { code: e.code, key: e.key ?? e.code });
		else if (e.t === "frame") {
			frameFn(null, e.dt);
			cam.updateMatrixWorld();
			frames.push({ position: cam.position.toArray(), quaternion: cam.quaternion.toArray() });
		}
	}
	return frames;
}

const f = (dt) => ({ t: "frame", dt });
const scenarios = [
	[{ t: "down", button: 2, x: 400, y: 300 }, { t: "keydown", code: "KeyW" }, f(1 / 60), f(1 / 60), f(0.25), { t: "keydown", code: "KeyD" }, f(1 / 30), { t: "keyup", code: "KeyW" }, f(1 / 60), { t: "up", button: 2, x: 400, y: 300 }, f(1 / 60)],
	[{ t: "down", button: 2, x: 400, y: 300 }, { t: "move", x: 430, y: 280 }, f(1 / 60), { t: "keydown", code: "ShiftLeft" }, { t: "keydown", code: "KeyS" }, f(1 / 60), { t: "keydown", code: "KeyE" }, f(0.05), { t: "keyup", code: "ShiftLeft" }, { t: "keydown", code: "KeyQ" }, f(0.02), { t: "keydown", code: "KeyA" }, f(1 / 60), { t: "up", button: 2, x: 430, y: 280 }, f(1 / 60)],
	[{ t: "down", button: 2, x: 400, y: 300 }, { t: "wheel", dy: 100 }, { t: "wheel", dy: 100 }, { t: "keydown", code: "KeyW" }, f(1 / 60), { t: "wheel", dy: -100 }, f(1 / 60), { t: "keydown", code: "Escape", key: "Escape" }, { t: "keydown", code: "KeyW" }, f(1 / 60)],
	[{ t: "keydown", code: "KeyW" }, f(1 / 60), { t: "down", button: 1, x: 300, y: 300 }, { t: "move", x: 320, y: 310 }, f(1 / 60), { t: "up", button: 1, x: 320, y: 310 }, { t: "down", button: 0, x: 300, y: 300, alt: true }, { t: "move", x: 260, y: 320 }, f(1 / 60), { t: "up", button: 0, x: 260, y: 320 }, { t: "wheel", dy: -240 }, f(1 / 60)],
	[{ t: "down", button: 2, x: 0, y: 0 }, { t: "keydown", code: "KeyQ" }, ...Array.from({ length: 30 }, () => f(0.2)), { t: "keydown", code: "KeyW" }, f(0.5), { t: "keydown", code: "ShiftRight" }, f(0.01), { t: "up", button: 2, x: 0, y: 0 }],
];
process.stdout.write(JSON.stringify({ scenarios: scenarios.map((events) => ({ events, frames: run(events) })) }));
