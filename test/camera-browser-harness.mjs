// Shared Chrome DevTools driver for the camera acceptance suites. Observers are
// installed before the action they wait on, and there are no sleeps. A camera
// that only changes its place tells nobody, so the wait also looks at every
// frame the page draws. The instrumentation only observes the production QA
// state (`window.__cozyclay`) and Three.js rotation change notifications: it
// never replaces camera controls, rendering, persistence or pointer lock.
import assert from "node:assert/strict";

import { SCENES_STORAGE_KEY, createCharacterEntry, NEW_CHARACTER_MODEL } from "../src/scenes.js";

// What the editor saved: beside the scene's file where the server keeps it, else in this browser. Usable in a page.
const store = `(() => {
	const meta = document.querySelector('meta[name="cozyclay-scene"]')?.dataset, scope = meta?.scope;
	const key = (scope ? 'cozyclay.' + scope + '.' : '') + '${SCENES_STORAGE_KEY}';
	const edits = (method, body) => {
		const request = new XMLHttpRequest();
		request.open(method, '/scene/edits?scene=' + encodeURIComponent(meta.scene), false);
		if (body) request.setRequestHeader('Content-Type', 'application/json');
		request.send(body);
		return JSON.parse(request.responseText);
	};
	return meta?.scene ? {
		read: () => JSON.parse(edits('GET').entries['${SCENES_STORAGE_KEY}'] ?? null),
		write: doc => edits('PUT', JSON.stringify({ version: 1, entries: { '${SCENES_STORAGE_KEY}': JSON.stringify(doc) } })),
	} : { read: () => JSON.parse(localStorage.getItem(key)), write: doc => localStorage.setItem(key, JSON.stringify(doc)) };
})()`;
export const savedScene = `${store}.read()?.scenes[0]`;

// Reopen a legacy cast in the isolated QA profile without a preset menu.
export async function restoreCast(browser, count = 1) {
	const cast = Array.from({ length: count }, (_, i) => createCharacterEntry({ model: NEW_CHARACTER_MODEL, x: i }, i));
	const url = await browser.evaluate(`(() => {
		const store = ${store}, doc = store.read();
		doc.scenes[0].stage.characters = ${JSON.stringify(cast)};
		store.write(doc);
		return location.href;
	})()`);
	await browser.navigate(url);
	await browser.waitFor(`document.querySelector('[data-node-id="character:char-1"]')`);
}

export async function cameraBrowser() {
	const port = Number(process.env.CDP_PORT || 9222);
	const base = new URL(process.env.QA_URL || "http://127.0.0.1:5180/scene/");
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
			let frame;
			const cleanup = () => {
				clearTimeout(timer);
				cancelAnimationFrame(frame);
				observer.disconnect();
				window.removeEventListener('qa:camera-state', probe);
				document.removeEventListener('pointerlockchange', probe);
			};
			const probe = () => { if (check()) { cleanup(); resolve(true); } };
			const timer = setTimeout(() => { cleanup(); reject(new Error('camera state timeout: ' + ${JSON.stringify(condition)})); }, ${timeoutMs});
			observer.observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
			window.addEventListener('qa:camera-state', probe);
			document.addEventListener('pointerlockchange', probe);
			const look = () => { frame = requestAnimationFrame(look); probe(); };
			look();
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
	const afterPaint = () => evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
	async function waitFor(condition, timeout) {
		await arm(condition, timeout);
		return settled();
	}
	async function drag({ x, y }, dx, dy) {
		await mouse("mouseMoved", { x, y });
		await mouse("mousePressed", { x, y, button: "left", buttons: 1, clickCount: 1 });
		for (let i = 1; i <= 6; i++) {
			await mouse("mouseMoved", { x: x + dx * i / 6, y: y + dy * i / 6, button: "left", buttons: 1 });
		}
		await mouse("mouseReleased", { x: x + dx, y: y + dy, button: "left", buttons: 0, clickCount: 1 });
		await afterPaint();
	}

	async function key(letter, modifiers = 0) {
		await evaluate("document.activeElement?.blur()");
		for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", {
			type, key: letter, code: (/\d/.test(letter) ? "Digit" : "Key") + letter.toUpperCase(), modifiers, windowsVirtualKeyCode: letter.toUpperCase().charCodeAt(0),
		});
		await afterPaint();
	}

	// Autosave in this tab emits no storage event, and Three.js handle geometry
	// changes without a DOM mutation. Sample just these values on rendered frames.
	const sample = (expression, predicate = "value", timeout = 15000) => evaluate(`new Promise((resolve, reject) => {
		const start = performance.now();
		function check() {
			try {
				const value = (${expression});
				if (${predicate}) resolve(value);
				else if (performance.now() - start > ${timeout}) reject(new Error("Timed out waiting for " + ${JSON.stringify(predicate)}));
				else requestAnimationFrame(check);
			} catch (error) { reject(error); }
		}
		check();
	})`);
	const escape = async () => {
		await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
		await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
	};
	const pose = (name = "shotCam") => evaluate(`(() => {
		const cam = window.__cozyclay[${JSON.stringify(name)}];
		return { pos: { x: cam.position.x, y: cam.position.y, z: cam.position.z }, yaw: cam.rotation.y, pitch: cam.rotation.x, fovDeg: cam.fov };
	})()`);
	const close = () => {
		for (const request of pending.values()) clearTimeout(request.timer);
		ws.close();
	};
	return { base, send, evaluate, navigate, arm, settled, change, centre, mouse, click, escape, pose, close, waitFor, key, afterPaint, drag, sample };
}
