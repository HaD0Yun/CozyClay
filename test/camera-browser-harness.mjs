// Shared Chrome DevTools driver for the camera acceptance suites. Observers are
// installed before the action they wait on; there are no sleeps and no
// timer-driven polling. The instrumentation only observes the production QA
// state (`window.__cozyclay`) and the live viewport camera snapshots. It
// never replaces camera controls, rendering, persistence or pointer lock.
import assert from "node:assert/strict";
import { SCENES_STORAGE_KEY } from "../src/scenes.js";

export async function cameraBrowser() {
	const port = Number(process.env.CDP_PORT || 9222);
	const base = new URL(process.env.QA_URL || "http://127.0.0.1:5180/app/");
	const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
	const page = targets.find((target) => target.type === "page" && target.webSocketDebuggerUrl);
	assert.ok(page, "the QA browser has a page target");
	const ws = new WebSocket(page.webSocketDebuggerUrl);
	await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
	let nextId = 0;
	const pending = new Map();
	ws.onmessage = (event) => {
		const message = JSON.parse(event.data);
		const request = pending.get(message.id);
		if (!request) return; // an event, not a reply
		pending.delete(message.id);
		clearTimeout(request.timer);
		if (message.error) request.reject(new Error(JSON.stringify(message.error)));
		else request.resolve(message.result);
	};
	const send = (method, params = {}) => new Promise((resolve, reject) => {
		const id = ++nextId;
		const timer = setTimeout(() => { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); }, 45000);
		pending.set(id, { resolve, reject, timer });
		ws.send(JSON.stringify({ id, method, params }));
	});
	const evaluate = async (expression) => {
		const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
		if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || "page evaluation failed");
		return result.result.value;
	};
	const eventOnce = (method) => new Promise((resolve, reject) => {
		const onMessage = (event) => {
			const message = JSON.parse(event.data);
			if (message.method !== method) return;
			done();
			resolve(message.params);
		};
		const timer = setTimeout(() => { done(); reject(new Error(`event timeout: ${method}`)); }, 40000);
		const done = () => { clearTimeout(timer); ws.removeEventListener("message", onMessage); };
		ws.addEventListener("message", onMessage);
	});
	await send("Page.enable");
	await send("Page.addScriptToEvaluateOnNewDocument", { source: `(() => {
		let stored;
		const hooked = new WeakSet();
		const notify = () => window.dispatchEvent(new Event('qa:camera-state'));
		Object.defineProperty(window, '__cozyclay', {
			configurable: true,
			get() { return stored; },
			set(value) {
				stored = value;
				for (const cam of [value?.shotCam, value?.editorCam]) {
					if (!cam || hooked.has(cam)) continue;
					hooked.add(cam);
					// The kernel view's camera shims have no three.js rotation hook; they notify through the page state.
					if (typeof cam.rotation?._onChange !== 'function') continue;
					const original = cam.rotation._onChangeCallback;
					cam.rotation._onChange(() => { original?.(); notify(); });
				}
				notify();
			},
		});
	})();` });
	const navigate = async (url) => {
		const loaded = eventOnce("Page.loadEventFired");
		const result = await send("Page.navigate", { url: String(url) });
		assert.equal(result.errorText, undefined, `navigation to ${url} succeeds`);
		await loaded;
	};
	const arm = (condition, timeoutMs = 30000) => evaluate(`(() => {
		const check = () => Boolean(${condition});
		window.__qaCameraWait = new Promise((resolve, reject) => {
			const observer = new MutationObserver(() => probe());
			// The viewport applies a playhead change to its camera between DOM updates.
			let raf = 0;
			const frame = () => { raf = requestAnimationFrame(frame); probe(); };
			const cleanup = () => {
				cancelAnimationFrame(raf);
				clearTimeout(timer);
				observer.disconnect();
				window.removeEventListener('qa:camera-state', probe);
				document.removeEventListener('pointerlockchange', probe);
			};
			const probe = () => { if (check()) { cleanup(); resolve(true); } };
			const timer = setTimeout(() => { cleanup(); reject(new Error('camera state timeout: ' + ${JSON.stringify(condition)})); }, ${timeoutMs});
			observer.observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
			window.addEventListener('qa:camera-state', probe);
			document.addEventListener('pointerlockchange', probe);
			frame();
		});
		window.__qaCameraWait.catch(() => {});
		return true;
	})()`);
	const settled = () => evaluate("window.__qaCameraWait");
	const change = async (condition, action) => {
		await arm(condition);
		await action();
		await settled();
	};
	const ready = async () => {
		await arm("window.__cozyclay?.rigA && window.__cozyclay?.editorCam && document.querySelector('.stage canvas')");
		await settled();
		// Native pointer lock needs real document focus. Only activate this tab in
		// the isolated headless QA browser, never in an interactive browser.
		if (!await evaluate("document.hasFocus()") && (await send("Browser.getVersion")).userAgent.includes("HeadlessChrome/")) {
			await send("Page.bringToFront");
		}
		assert.equal(await evaluate("document.hasFocus()"), true, "QA page has document focus");
	};
	const centre = (selector) => evaluate(`(() => {
		const element = document.querySelector(${JSON.stringify(selector)});
		if (!element) throw new Error('missing element: ' + ${JSON.stringify(selector)});
		const box = element.getBoundingClientRect();
		if (box.width < 1 || box.height < 1) throw new Error('hidden element: ' + ${JSON.stringify(selector)});
		return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
	})()`);
	const mouse = (type, options) => send("Input.dispatchMouseEvent", { type, ...options });
	const click = async (selector) => {
		const { x, y } = await centre(selector);
		await mouse("mousePressed", { x, y, button: "left", buttons: 1, clickCount: 1 });
		await mouse("mouseReleased", { x, y, button: "left", buttons: 0, clickCount: 1 });
	};
	const escape = async () => {
		await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
		await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
	};
	const pose = (name = "shotCam") => evaluate(`(() => {
		const cam = window.__cozyclay[${JSON.stringify(name)}];
		return { pos: { x: cam.position.x, y: cam.position.y, z: cam.position.z }, yaw: cam.rotation.y, pitch: cam.rotation.x, fovDeg: cam.fov };
	})()`);
	const seed = async () => {
		await navigate(`${base.origin}/favicon.ico`); // same origin, no app boot
		await evaluate(`(() => {
			localStorage.clear(); localStorage.setItem('cozyclay.shell.agent-pane.v1','folded');
			localStorage.setItem('cozyclay.locale', 'en');
			localStorage.setItem('cozyclay.project-session.v1', JSON.stringify({ name: 'Camera QA', updatedAt: Date.now() }));
			localStorage.setItem('${SCENES_STORAGE_KEY}', JSON.stringify({ version: 4, activeSceneId: 'camera-qa', scenes: [{
				id: 'camera-qa',
				name: 'Camera QA',
				objects: [],
				shotDocument: { version: 4, frameCount: 144, waypoints: [], shots: [
					{ id: 'shot-a', name: 'Shot A', startFrame: 0, endFrame: 47, camera: { mode: 'keys' }, cameraKeys: [] },
					{ id: 'shot-b', name: 'Shot B', startFrame: 48, endFrame: 95, camera: { mode: 'keys' }, cameraKeys: [{ id: 'key-b', frame: 48, framing: { pos: { x: -2, y: 2, z: 4 }, yaw: -0.45, pitch: -0.12, fovDeg: 45 } }] },
				] },
				stage: { characters: [{ id: 'char-a', model: 'y-bot-tpose', x: 0, z: 0, rot: 0, hidden: false, pose: null, subject: 'a person' }], hasCharSheet: false, shotAspect: '16:9' },
			}] }));
			return true;
		})()`);
		await navigate(new URL("/app/", base));
		await ready();
	};
	const close = () => {
		for (const request of pending.values()) clearTimeout(request.timer);
		ws.close();
	};
	return { base, send, evaluate, navigate, arm, settled, change, ready, centre, mouse, click, escape, pose, seed, close };
}

export function assertPose(actual, expected, message) {
	for (const field of ["yaw", "pitch", "fovDeg"]) {
		assert.ok(Math.abs(actual[field] - expected[field]) < 1e-5, `${message}: ${field} ${actual[field]} vs ${expected[field]}`);
	}
	for (const axis of ["x", "y", "z"]) {
		assert.ok(Math.abs(actual.pos[axis] - expected.pos[axis]) < 1e-5, `${message}: position.${axis} ${actual.pos[axis]} vs ${expected.pos[axis]}`);
	}
}
