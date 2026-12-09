// The JS reference for the page's camera modes (lane page-modes), recorded in Node over the screen corpus:
//   - the Sculpt turntable's camera: three-stdlib's OrbitControls as sculpt-stage.jsx mounted it (props, the grab,
//     the refit effect, each drawn frame: the controls' update, fitVisiblePane, the render's world matrix) for every
//     sculpt of every project, driven by the recorded gestures of the case (mouse drags, wheel, Shift/Ctrl, cancel),
//     run busy toggles, view buttons and a dock over the pane;
//   - the navigation pointer lock of controls.jsx FlyControls: the page's own component (mounted with stand-ins for
//     React and react-three-fiber, modes-hooks.mjs) driven by the case's pointer and key events, under browser lock
//     answers drawn from a seeded generator (granted, refused, granted late, thrown, lost capture, the lock taken away).
// No request text is read: projects give their sculpt objects, cases their input events.
//   node modes-record.mjs <screen corpus dir (projects/, cases/)> <out dir> [repeats]
// CC_JS_ROOT: the tree whose src/controls.jsx and node_modules are the reference (default: this tree).
// Writes <out>/orbit.jsonl, <out>/navlock.jsonl ({ doc, fn, args, out }) and <out>/count.json.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { register } from "node:module";
import { pathToFileURL } from "node:url";

const [corpus, outDir, repeatsArg] = process.argv.slice(2);
if (!corpus || !outDir) throw new Error("usage: node modes-record.mjs <screen corpus dir> <out dir> [repeats]");
const REPEATS = Number(repeatsArg ?? 3);
const ROOT = resolve(process.env.CC_JS_ROOT ?? join(import.meta.dirname, "../../../../.."));
register("./modes-hooks.mjs", import.meta.url);
const req = (p) => import(pathToFileURL(join(ROOT, p)).href);
const THREE = await req("node_modules/three/build/three.module.js");
const { OrbitControls } = await req("node_modules/three-stdlib/controls/OrbitControls.js");
const { sculptFraming } = await req("src/sculpt-mode.js");
const { objectSize } = await req("src/object-size.js");
mkdirSync(outDir, { recursive: true });

// a seeded generator (mulberry32), so two runs write the same file
function rng(seed) {
	let a = seed >>> 0;
	return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const hash = (text) => { let h = 2166136261; for (const c of text) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return h >>> 0; };

// ---- the Sculpt turntable (sculpt-stage.jsx at 22cbeb65^: SculptTurntable's camera parts) ----

/** sculpt-stage.jsx `fitVisiblePane(camera)`, the pane and the dock given instead of read from the DOM. */
function fitVisiblePane(camera, pane, dock) {
	if (!pane || pane.height < 2 || pane.width < 2) return;
	const covered = dock && dock.left < pane.right && dock.right > pane.left && dock.top < pane.bottom
		? Math.max(0, pane.bottom - dock.top) : 0;
	const height = pane.height, width = pane.width;
	const visible = Math.max(height * 0.4, height - covered);
	if (visible >= height - 1) {
		if (camera.view?.enabled) camera.clearViewOffset();
		camera.fov = 35;
		return;
	}
	const fullHeight = 2 * height - visible;
	const fullWidth = (width * fullHeight) / height;
	camera.fov = (2 * Math.atan(Math.tan(((35 / 2) * Math.PI) / 180) * (fullHeight / visible)) * 180) / Math.PI;
	camera.setViewOffset(fullWidth, fullHeight, (fullWidth - width) / 2, height - visible, width, height);
}
const rect = ([left, top, width, height]) => ({ left, top, width, height, right: left + width, bottom: top + height });

/** A canvas element and its document as the controls listen on them. */
function fakeCanvas(clientHeight) {
	const on = { element: new Map(), document: new Map() };
	const add = (where) => (type, f) => { if (!on[where].has(type)) on[where].set(type, []); on[where].get(type).push(f); };
	const remove = (where) => (type, f) => { const l = on[where].get(type) ?? []; const i = l.indexOf(f); if (i >= 0) l.splice(i, 1); };
	const document = { addEventListener: add("document"), removeEventListener: remove("document") };
	const element = { clientHeight, clientWidth: clientHeight * 1.6, style: {}, ownerDocument: document, addEventListener: add("element"), removeEventListener: remove("element"), releasePointerCapture() {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: clientHeight * 1.6, height: clientHeight }) };
	const fire = (where, type, event) => { for (const f of [...(on[where].get(type) ?? [])]) f({ type, preventDefault() {}, ...event }); };
	return { element, fire };
}

/** The turntable: camera, controls with the component's props, the grab, the frame. */
function turntable({ clientHeight, aspect, busy }) {
	const camera = new THREE.PerspectiveCamera(35, aspect, 0.05, 100);
	const controls = new OrbitControls(camera);
	const canvas = fakeCanvas(clientHeight);
	controls.connect(canvas.element);
	const events = [];
	// the grab reaches the controls' props after the input (React renders the new `autoRotate` once the handler returns)
	controls.addEventListener("start", () => { events.push("start"); grabbed = true; });
	controls.addEventListener("change", () => events.push("change"));
	controls.addEventListener("end", () => events.push("end"));
	controls.enableDamping = false; controls.minDistance = 0.3; controls.maxDistance = 40; controls.autoRotateSpeed = 1.4;
	let grabbed = false, busyNow = false;
	const setBusy = (b) => { if (b !== busyNow) { busyNow = b; if (b) grabbed = false; } controls.autoRotate = busyNow && !grabbed; };
	setBusy(busy);
	const state = () => {
		const out = { camera: { position: camera.position.toArray(), quaternion: camera.quaternion.toArray(), fov: camera.fov, aspect: camera.aspect, projection: [...camera.projectionMatrix.elements], view: camera.view?.enabled ? [camera.view.fullWidth, camera.view.fullHeight, camera.view.offsetX, camera.view.offsetY, camera.view.width, camera.view.height] : null }, target: controls.target.toArray(), grabbed, spinning: busyNow && !grabbed, events: events.splice(0) };
		return out;
	};
	return {
		step(s) {
			if (s.op === "busy") setBusy(s.busy);
			else if (s.op === "place") { camera.position.set(...s.position); controls.target.set(...s.target); controls.update(); }
			else if (s.op === "input") {
				const e = s.event, base = { pointerId: e.pointerId ?? 1, pointerType: "mouse", clientX: e.clientX, clientY: e.clientY, button: e.button, ctrlKey: Boolean(e.modified), metaKey: false, shiftKey: false, deltaY: e.deltaY };
				if (e.type === "pointerdown" || e.type === "pointercancel" || e.type === "wheel") canvas.fire("element", e.type, base);
				else canvas.fire("document", e.type, base);
				controls.autoRotate = busyNow && !grabbed;
			} else if (s.op === "frame") {
				if (controls.enabled) controls.update();
				const pane = rect(s.pane);
				if (pane.width >= 2 && pane.height >= 2) camera.aspect = pane.width / pane.height;
				fitVisiblePane(camera, pane, s.dock ? rect(s.dock) : null);
				camera.updateProjectionMatrix();
				camera.updateMatrixWorld();
			}
			return state();
		},
	};
}

// the case's mouse gestures as turntable inputs (OrbitControls' buttons: left rotates, middle dollies, right pans)
function orbitSteps(inputs, framing, rand) {
	const pane = [[320, 56, 960, 700], [0, 0, 1600, 1000], [280, 48, 1040, 760]][Math.floor(rand() * 3)];
	const dock = rand() < 0.5 ? [pane[0], pane[1] + pane[3] - 80 - Math.floor(rand() * 300), pane[2], 400] : null;
	const steps = [{ op: "place", position: framing.position, target: framing.target }, { op: "frame", pane, dock }];
	let held = null;
	for (const input of inputs) {
		for (const e of input.events ?? []) {
			if (e.type === "mousePressed") {
				const button = { left: 0, middle: 1, right: 2 }[e.button] ?? 0;
				held = button;
				steps.push({ op: "input", event: { type: "pointerdown", pointerId: 1, button, clientX: e.x, clientY: e.y, modified: Boolean(e.modifiers & 10) } });
			} else if (e.type === "mouseMoved") {
				steps.push({ op: "input", event: { type: "pointermove", pointerId: 1, clientX: e.x, clientY: e.y } });
				if (rand() < 0.3) steps.push({ op: "frame", pane, dock });
			} else if (e.type === "mouseReleased") {
				steps.push({ op: "input", event: { type: rand() < 0.1 ? "pointercancel" : "pointerup", pointerId: 1, button: held ?? 0, clientX: e.x, clientY: e.y } });
				held = null;
			} else if (e.type === "mouseWheel") {
				steps.push({ op: "input", event: { type: "wheel", deltaY: e.deltaY ?? 0, clientX: e.x, clientY: e.y } });
			}
		}
		if (rand() < 0.15) steps.push({ op: "input", event: { type: "wheel", deltaY: rand() < 0.5 ? -100 : 100, clientX: 700, clientY: 400 } });
		if (rand() < 0.1) steps.push({ op: "busy", busy: rand() < 0.6 });
		const frames = 1 + Math.floor(rand() * 4);
		for (let k = 0; k < frames; k++) steps.push({ op: "frame", pane, dock });
	}
	return steps;
}

// ---- the navigation pointer lock (controls.jsx FlyControls) ----

function mountFlyControls(FlyControls) {
	const on = { element: new Map(), window: new Map(), document: new Map() };
	const add = (where) => (type, f, capture) => { if (!on[where].has(type)) on[where].set(type, []); on[where].get(type).push({ f, capture: Boolean(capture) }); };
	const remove = (where) => (type, f) => { const l = on[where].get(type) ?? []; const i = l.findIndex((x) => x.f === f); if (i >= 0) l.splice(i, 1); };
	const browser = { locked: false, asked: null, throwNext: false, requests: 0, exits: 0 };
	const element = {
		tabIndex: -1, style: {}, focus() {}, setPointerCapture() {}, releasePointerCapture() {}, hasPointerCapture: () => false,
		addEventListener: add("element"), removeEventListener: remove("element"),
		requestPointerLock() {
			browser.requests++;
			if (browser.throwNext) { browser.throwNext = false; throw new Error("refused"); }
			let settle;
			const promise = new Promise((ok, no) => { settle = { ok, no }; });
			browser.asked = settle;
			return promise;
		},
	};
	const document = { activeElement: null, addEventListener: add("document"), removeEventListener: remove("document"), get pointerLockElement() { return browser.locked ? element : null; }, exitPointerLock() { browser.exits++; browser.locked = false; } };
	const window = { addEventListener: add("window"), removeEventListener: remove("window"), dispatchEvent() {}, __cozyclayCameraGesture: false };
	globalThis.window = window; globalThis.document = document; globalThis.CustomEvent ??= class { constructor(type, init) { this.type = type; this.detail = init?.detail; } };
	globalThis.requestAnimationFrame = () => 1; globalThis.cancelAnimationFrame = () => {};
	const cleanups = [];
	globalThis.__modesReact = {
		useRef: (v) => ({ current: v }),
		useEffect: (f) => { const c = f(); if (typeof c === "function") cleanups.push(c); },
		useThree: () => ({ gl: { domElement: element }, invalidate() {} }),
	};
	FlyControls({ enabled: true, cameraLocked: false, camRef: { current: new THREE.PerspectiveCamera(50, 1.6, 0.1, 100) }, look: { current: { yaw: 0, pitch: 0 } }, getPivot: () => null, onFlyStateChange() {}, onCameraChange() {}, speed: 1, onSpeedChange() {} });
	const fire = (where, type, event, phase = "both") => {
		let stopped = false;
		const e = { type, preventDefault() {}, stopPropagation() { stopped = true; }, ...event };
		const list = [...(on[where].get(type) ?? [])];
		// the window's capture listeners before its others, as the DOM delivers at the target
		for (const { f } of list.filter((x) => x.capture)) if (phase !== "bubble") f(e);
		for (const { f } of list.filter((x) => !x.capture)) if (phase !== "capture") f(e);
		return stopped;
	};
	const flush = () => new Promise((r) => setTimeout(r, 0));
	return {
		async step(s) {
			const r0 = browser.requests, x0 = browser.exits;
			let stop = false, skipped = false;
			const pe = { pointerId: s.pointerId ?? 1, pointerType: s.pointerType ?? "mouse", button: s.button ?? 0, altKey: Boolean(s.alt), clientX: 100, clientY: 100, movementX: 1, movementY: 1 };
			switch (s.op) {
				case "down": fire("element", "pointerdown", pe); break;
				case "move": fire("element", "pointermove", pe); break;
				case "up": fire("element", "pointerup", pe); fire("window", "pointerup", pe); break;
				case "cancel": fire("element", "pointercancel", pe); fire("window", "pointercancel", pe); break;
				case "lost": fire("element", "lostpointercapture", pe); break;
				case "grant": if (!browser.asked) { skipped = true; break; } browser.locked = true; browser.asked.ok(); browser.asked = null; fire("document", "pointerlockchange", {}); await flush(); break;
				case "unlock": browser.locked = false; fire("document", "pointerlockchange", {}); break;
				case "error": browser.asked = null; fire("document", "pointerlockerror", {}); break;
				case "reject": { const a = browser.asked; browser.asked = null; a?.no(new Error("refused")); await flush(); break; }
				case "escape": stop = fire("window", "keydown", { key: "Escape", code: "Escape" }); break;
				case "blur": fire("window", "blur", {}); break;
				case "throwNext": browser.throwNext = true; break;
				case "unmount": for (const c of cleanups.splice(0)) c(); break;
			}
			if (skipped) return null;
			return { request: browser.requests - r0, exit: browser.exits - x0, held: Boolean(window.__cozyclayCameraGesture), stop, locked: browser.locked };
		},
		asked: () => Boolean(browser.asked),
		locked: () => browser.locked,
	};
}

// the case's pointer and key events as lock steps, the browser's answers drawn from `rand`
function lockSteps(inputs, rand, policy) {
	const steps = [];
	let outstanding = false, requests = 0;
	const answer = () => {
		if (!outstanding) return;
		const r = rand();
		if (policy === "grant" || (policy === "late" && r < 0.3) || (policy === "retry" && requests > 1) || (policy === "mixed" && r < 0.4)) { steps.push({ op: "grant" }); outstanding = false; }
		else if (policy === "deny" || (policy === "retry" && requests === 1) || (policy === "mixed" && r < 0.7)) { if (rand() < 0.5) steps.push({ op: "error" }); steps.push({ op: "reject" }); outstanding = false; }
	};
	const ask = () => { outstanding = true; requests++; };
	for (const input of inputs) {
		for (const e of input.events ?? []) {
			if (e.type === "mousePressed") {
				const button = { left: 0, middle: 1, right: 2 }[e.button] ?? 0;
				if (rand() < 0.08) steps.push({ op: "throwNext" });
				steps.push({ op: "down", button, alt: Boolean(e.modifiers & 1), pointerId: 1, pointerType: rand() < 0.05 ? "pen" : "mouse" });
				ask(); requests = 0; ask();
				answer();
				if (rand() < 0.1) steps.push({ op: "lost", pointerId: 1 });
			} else if (e.type === "mouseMoved") {
				steps.push({ op: "move", pointerType: "mouse" });
				ask(); answer();
				// mid-hold: Escape, the window losing focus, the lock taken away, the capture lost
				const r = rand();
				if (r < 0.02) steps.push({ op: "escape" });
				else if (r < 0.03) steps.push({ op: "blur" });
				else if (r < 0.05) steps.push({ op: "unlock" });
				else if (r < 0.06) steps.push({ op: "lost", pointerId: 1 });
			} else if (e.type === "mouseReleased") {
				const button = { left: 0, middle: 1, right: 2 }[e.button] ?? 0;
				steps.push({ op: rand() < 0.08 ? "cancel" : "up", button, pointerId: rand() < 0.05 ? 2 : 1 });
				if (policy === "late" && outstanding) { steps.push({ op: "grant" }); outstanding = false; }
				steps.push({ op: "unlock" });
			} else if (e.type === "rawKeyDown" && e.code === "Escape") steps.push({ op: "escape" });
		}
		if (rand() < 0.05) steps.push({ op: "blur" });
		if (rand() < 0.05) steps.push({ op: "unlock" });
		if (rand() < 0.04) steps.push({ op: "escape" });
	}
	if (rand() < 0.3) steps.push({ op: "unmount" });
	return steps;
}

const projects = join(corpus, "projects"), cases = join(corpus, "cases");
const caseFiles = readdirSync(cases).filter((n) => n.endsWith(".json") && !n.startsWith("log-")).sort();
const orbitOut = [], lockOut = [];
let orbitSteps_ = 0, lockSteps_ = 0, sculpts = 0, orbitMs = 0, lockMs = 0;
const { FlyControls } = await req("src/controls.jsx");
for (const name of caseFiles) {
	const kase = JSON.parse(readFileSync(join(cases, name), "utf8"));
	const doc = name.replace(/\.json$/, "");
	const raw = JSON.parse(readFileSync(join(projects, `${doc}.cclayproject`), "utf8"));
	const project = raw.project ?? raw;
	const scene = project.scenes?.scenes?.find((s) => s.id === project.scenes?.activeSceneId) ?? project.scenes?.scenes?.[0];
	const objects = (scene?.objects ?? []).filter((o) => o.renderer === "sculpt");
	const inputs = kase.inputs ?? [];
	for (let r = 0; r < REPEATS; r++) {
		const rand = rng(hash(`${doc}:${r}`));
		// the turntable: one sculpt per repeat, a view each
		const object = objects[r % Math.max(1, objects.length)] ?? null;
		if (object) {
			sculpts++;
			const view = ["front", "side", "back"][r % 3];
			const framing = sculptFraming(object, objectSize(object), view, 35);
			const open = { op: "open", clientHeight: [1000, 900, 760][r % 3], aspect: 1.6, busy: rand() < 0.4 };
			const steps = orbitSteps(inputs, framing, rand);
			// a view button mid-way: the refit with another view
			steps.splice(Math.floor(steps.length / 2), 0, { op: "place", ...sculptFraming(object, objectSize(object), ["side", "back", "front"][r % 3], 35) });
			const t0 = performance.now();
			const t = turntable(open);
			const out = steps.map((s) => t.step(s));
			orbitMs += performance.now() - t0;
			orbitOut.push(JSON.stringify({ doc, fn: "orbitRun", args: [[open, ...steps]], out }));
			orbitSteps_ += steps.length;
		}
		// the lock
		const policy = ["grant", "deny", "retry", "late", "mixed"][(r + hash(doc)) % 5];
		const lockStepsList = lockSteps(inputs, rand, policy);
		const t1 = performance.now();
		const fly = mountFlyControls(FlyControls);
		const out = [];
		for (const s of lockStepsList) out.push(await fly.step(s));
		lockMs += performance.now() - t1;
		lockOut.push(JSON.stringify({ doc, fn: "navLockRun", args: [lockStepsList], out, policy }));
		lockSteps_ += lockStepsList.length;
	}
}
writeFileSync(join(outDir, "orbit.jsonl"), orbitOut.join("\n") + "\n");
writeFileSync(join(outDir, "navlock.jsonl"), lockOut.join("\n") + "\n");
const count = { cases: caseFiles.length, repeats: REPEATS, orbitRuns: orbitOut.length, orbitSteps: orbitSteps_, sculpts, navLockRuns: lockOut.length, navLockSteps: lockSteps_, orbitMs: Math.round(orbitMs), navLockMs: Math.round(lockMs) };
writeFileSync(join(outDir, "count.json"), JSON.stringify(count, null, 1) + "\n");
console.log(JSON.stringify(count));
