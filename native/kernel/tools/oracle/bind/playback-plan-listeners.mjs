#!/usr/bin/env node
// The JS original of the Top-View's navigation listeners (src/plan-navigation.js `usePlanNavigation`: pointerdown,
// pointermove, pointerup, wheel, Home, pointerenter, pointerleave, contextmenu, and its planZoom and open effects),
// run in Node with React's hooks, R3F's useThree and the DOM stood in for (one mount, effects in their order, an
// effect re-run when its dependency changes), over seeded event sequences. Each step is recorded as the page would
// see it: the event's preventDefault and stopPropagation, the host's cursor, the plan camera's frustum and centre
// (applyPlanView), and the zooms reported to the layout (onPlanZoom). Prints { worldPosition, sequences }.
//
//   node playback-plan-listeners.mjs <repo root> [seed 7] [sequences 200] [steps 40]
// The kernel's side: cargo test -p cc-view --lib page::slots::navigation (CC_BIND_PLAN_LISTENERS=<this output>).
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = process.argv[2];
const seed0 = Number(process.argv[3] ?? 7), count = Number(process.argv[4] ?? 200), stepsPer = Number(process.argv[5] ?? 40);
const { WORLD } = await import(pathToFileURL(path.join(root, "src/world-scale.js")).href);
const source = readFileSync(path.join(root, "src/plan-navigation.js"), "utf8").replace(/^import .*$/gm, "").replace(/^export /gm, "");

class HTMLInputElement {}
class HTMLTextAreaElement {}
class HTMLSelectElement {}

/** One mounted hook: refs and effects kept across renders, effects re-run when their dependencies change. */
function mount(props) {
	const refs = [], effects = [];
	let refIndex = 0, effectIndex = 0;
	const React = {
		useRef: (init) => { const i = refIndex++; if (!refs[i]) refs[i] = { current: init }; return refs[i]; },
		useEffect: (fn, deps) => {
			const i = effectIndex++;
			const prev = effects[i];
			const changed = !prev || !deps || deps.length !== prev.deps?.length || deps.some((d, k) => !Object.is(d, prev.deps[k]));
			effects[i] = { fn, deps, cleanup: prev?.cleanup, pending: changed };
		},
		useCallback: (fn) => fn,
	};
	const useThree = (select) => select({ invalidate: () => {} });
	const api = new Function("useRef", "useEffect", "useCallback", "useThree", "WORLD", "HTMLInputElement", "HTMLTextAreaElement", "HTMLSelectElement",
		`${source}; return { usePlanNavigation };`)(React.useRef, React.useEffect, React.useCallback, useThree, WORLD, HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement);
	const render = (p) => {
		refIndex = 0; effectIndex = 0;
		api.usePlanNavigation(p);
		for (const e of effects) if (e.pending) { e.cleanup?.(); const c = e.fn(); e.cleanup = typeof c === "function" ? c : undefined; e.pending = false; }
	};
	render(props);
	return render;
}

let s = seed0 >>> 0;
const rand = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);
const pick = (list) => list[Math.floor(rand() * list.length)];
const span = (a, b) => a + rand() * (b - a);

const sequences = [];
for (let n = 0; n < count; n++) {
	const listeners = { host: {}, window: {} };
	const classes = new Set(rand() < 0.85 ? ["plan"] : []);
	if (rand() < 0.15) classes.add("collapsed");
	const rect = { left: Math.round(span(0, 400)), top: Math.round(span(0, 300)), width: pick([0, 1, Math.round(span(200, 900))]), height: pick([1, Math.round(span(150, 700))]) };
	const host = {
		classList: { contains: (c) => classes.has(c) },
		getBoundingClientRect: () => ({ ...rect, x: rect.left, y: rect.top, right: rect.left + rect.width, bottom: rect.top + rect.height }),
		style: { cursor: "" },
		addEventListener: (type, fn) => { listeners.host[type] = fn; },
		removeEventListener: () => {},
	};
	globalThis.window = { addEventListener: (type, fn) => { listeners.window[type] = fn; }, removeEventListener: () => {} };
	const camera = { top: 1, bottom: -1, left: -1, right: 1, position: { x: 0, y: 24, z: 0 }, userData: {}, updateProjectionMatrix() {}, updateMatrixWorld() {} };
	const reports = [];
	const bounds = rand() < 0.3 ? null : (() => { const a = span(-30, 30), b = span(-30, 30), c = span(-30, 30), d = span(-30, 30); return { minX: Math.min(a, b), maxX: Math.max(a, b), minZ: Math.min(c, d), maxZ: Math.max(c, d) }; })();
	// the board's content as planview.jsx hands it: one target per bound corner, so planContentBounds gives `bounds`
	const content = () => (bounds ? { targets: [{ x: bounds.minX, z: bounds.minZ }, { x: bounds.maxX, z: bounds.maxZ }] } : null);
	const props = { hostRef: { current: host }, planCamRef: { current: camera }, planZoom: pick([1, 0.5, 2, span(0.05, 4)]), onPlanZoom: (zoom, kept) => reports.push({ zoom, kept }), content, open: false };
	const render = mount(props);
	const start = { host: { ...rect, plan: classes.has("plan"), collapsed: classes.has("collapsed") }, planZoom: props.planZoom, bounds };
	const steps = [];
	const snap = (ev, input) => {
		const out = { input, prevented: ev?.prevented ?? false, stopped: ev?.stopped ?? false, cursor: host.style.cursor, camera: { top: camera.top, bottom: camera.bottom, left: camera.left, right: camera.right, x: camera.position.x, z: camera.position.z }, reports: reports.splice(0) };
		steps.push(out);
	};
	const fire = (where, type, fields) => {
		const ev = { ...fields, type, prevented: false, stopped: false, preventDefault() { this.prevented = true; }, stopPropagation() { this.stopped = true; } };
		listeners[where][type]?.(ev);
		return ev;
	};
	let x = rect.left + rect.width / 2, y = rect.top + rect.height / 2, buttons = 0;
	for (let k = 0; k < stepsPer; k++) {
		const r = rand();
		if (r < 0.06) {
			props.open = !props.open;
			render({ ...props });
			snap(null, { type: "open", on: props.open });
		} else if (r < 0.1) {
			props.planZoom = pick([1, 0.5, 2, span(0.05, 4), props.planZoom]);
			render({ ...props });
			snap(null, { type: "planZoom", planZoom: props.planZoom });
		} else if (r < 0.25) {
			const button = pick([0, 0, 1, 2, 3]), altKey = rand() < 0.3;
			buttons |= button === 0 ? 1 : button === 1 ? 4 : button === 2 ? 2 : 8;
			const ev = fire("host", "pointerdown", { button, altKey, clientX: x, clientY: y });
			snap(ev, { type: "pointerdown", button, altKey, clientX: x, clientY: y });
		} else if (r < 0.55) {
			x += Math.round(span(-60, 60)); y += Math.round(span(-60, 60));
			if (rand() < 0.2) buttons = pick([0, 1, 2, 4, 3, 5, 6]);
			const ev = fire("window", "pointermove", { buttons, clientX: x, clientY: y });
			snap(ev, { type: "pointermove", buttons, clientX: x, clientY: y });
		} else if (r < 0.65) {
			const type = pick(["pointerup", "pointerup", "pointercancel", "blur"]);
			buttons = 0;
			const ev = fire("window", type, {});
			snap(ev, { type });
		} else if (r < 0.82) {
			const deltaX = pick([0, 0, Math.round(span(-80, 80))]), deltaY = pick([0, Math.round(span(-300, 300)), 100, -100]);
			const ev = fire("host", "wheel", { deltaX, deltaY, clientX: x, clientY: y });
			snap(ev, { type: "wheel", deltaX, deltaY, clientX: x, clientY: y });
		} else if (r < 0.9) {
			const typing = rand() < 0.2;
			const code = pick(["Home", "Home", "End"]);
			const ev = fire("window", "keydown", { code, target: typing ? new HTMLInputElement() : {} });
			snap(ev, { type: "keydown", code, typing });
		} else if (r < 0.95) {
			const type = pick(["pointerenter", "pointerleave"]);
			const ev = fire("host", type, {});
			snap(ev, { type });
		} else {
			const ev = fire("host", "contextmenu", {});
			snap(ev, { type: "contextmenu" });
		}
	}
	sequences.push({ start, steps });
}
console.log(JSON.stringify({ worldPosition: WORLD.position, sequences }));
