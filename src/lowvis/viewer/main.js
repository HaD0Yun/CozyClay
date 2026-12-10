// The lowvis viewer page (/lowvis/). See src/lowvis/README.md for the URL parameters and window.lowvis.
//   ?panels=<engine>/<demo>:<look>,...  &view=three|front|side|top  &cols=<n>  &autoplay=0  &caption=0
// One canvas; every panel is a cell with its own scene and the same camera, drawn by the kernel (the viewport module's
// `viewer.load`, `viewer.layout` and `viewer_paint`: cc-viewport lowvis_viewer.rs, the floor, lights, looks and props
// of a clip on the WebGPU device). This file keeps the page's markup, captions and playback clock.
import { CLIP_FPS } from "../clip.js";
import { DEMOS } from "../demos.js";
import { loadViewWasm } from "../../kernel/view-wasm.js";
import { viewer_paint as viewerPaint } from "../../kernel/viewport/cc_viewport.js";

const params = new URLSearchParams(location.search);
const VIEW = params.get("view") || "three";
const CAPTION_H = params.get("caption") === "0" ? 0 : 44;

function parsePanels(text) {
	return (text || "sample/locomotion:box").split(",").map(s => s.trim()).filter(Boolean).map(entry => {
		const [path, look = "box"] = entry.split(":");
		const [engine, demo = "locomotion"] = path.split("/");
		return { engine, demo, askedLook: look };
	});
}

async function loadClip({ engine, demo }) {
	try {
		const res = await fetch(`${import.meta.env.BASE_URL}lowvis/clips/${encodeURIComponent(engine)}/${encodeURIComponent(demo)}.json`, { cache: "no-store" });
		if (!res.ok) return null;
		return JSON.parse(await res.text()); // a dev server answers a missing file with HTML: that throws here
	} catch {
		return null;
	}
}

async function start() {
	const specs = parsePanels(params.get("panels"));
	const clips = await Promise.all(specs.map(loadClip));
	const kernel = await loadViewWasm();
	await kernel.startGpu();
	// the kernel keeps the usable clips (a clip that is not one is no clip) and frames them all with one camera
	const loaded = kernel.view("viewer.load", { panels: specs.map((spec, i) => ({ clip: clips[i], look: spec.askedLook })), view: VIEW });

	const canvas = document.getElementById("lowvis-canvas");
	const overlay = document.getElementById("lowvis-overlay");
	const context = canvas.getContext("2d");
	const dpr = Math.min(window.devicePixelRatio || 1, 2);

	const panels = specs.map((spec, i) => {
		const panel = loaded.panels[i];
		const el = document.createElement("div");
		el.className = "lowvis-panel";
		const label = document.createElement("div");
		label.className = `lowvis-label${panel.loaded ? "" : " missing"}`;
		label.append(spec.engine);
		const small = document.createElement("small");
		small.textContent = panel.loaded ? `${spec.demo} · ${panel.look}` : `${spec.demo} · no clip`;
		label.append(small);
		el.append(label);
		if (panel.loaded && clips[i]?.notes?.length && params.get("notes") === "1") {
			const note = document.createElement("div");
			note.className = "lowvis-note";
			note.textContent = clips[i].notes.join(" / ");
			el.append(note);
		}
		overlay.append(el);
		return { spec, panel, el };
	});

	const caption = document.createElement("div");
	caption.id = "lowvis-caption";
	if (CAPTION_H) overlay.append(caption);

	const fps = loaded.fps, frameCount = loaded.frameCount;
	const demo = DEMOS[specs[0].demo];
	let cols = 1, cellW = 1, cellH = 1;

	function layout() {
		const W = window.innerWidth, H = window.innerHeight - CAPTION_H;
		canvas.width = Math.round(W * dpr);
		canvas.height = Math.round(window.innerHeight * dpr);
		const asked = Number(params.get("cols"));
		({ cols, cellW, cellH } = kernel.view("viewer.layout", { width: W, height: H, ...(asked >= 1 ? { cols: asked } : {}) }));
		panels.forEach((p, i) => {
			Object.assign(p.el.style, { left: `${(i % cols) * cellW}px`, top: `${Math.floor(i / cols) * cellH}px`, width: `${cellW}px`, height: `${cellH}px` });
		});
	}

	let frame = 0, drawing = Promise.resolve();
	function draw(f) {
		frame = Math.max(0, Math.min(Math.round(f), frameCount - 1));
		const at = frame;
		drawing = drawing.then(async () => {
			const w = Math.max(1, Math.round(cellW * dpr)), h = Math.max(1, Math.round(cellH * dpr));
			for (let i = 0; i < panels.length; i++) {
				const rgba = await viewerPaint(i, at, w, h);
				context.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength), w, h), Math.round((i % cols) * cellW * dpr), Math.round(Math.floor(i / cols) * cellH * dpr));
			}
		}).catch(error => console.warn("[lowvis] a panel was not drawn", error));
		if (CAPTION_H) {
			const beats = (demo?.beats ?? []).filter(b => frame >= b.from && frame < b.to).map(b => `${b.who}: ${b.do}`).join("   |   ");
			caption.innerHTML = "";
			const name = document.createElement("b"); name.textContent = specs[0].demo;
			const count = document.createElement("span"); count.className = "frame";
			count.textContent = `frame ${String(frame).padStart(3, "0")} / ${frameCount - 1}   ${(frame / fps).toFixed(2)} s`;
			const beat = document.createElement("span"); beat.className = "beat"; beat.textContent = beats;
			caption.append(name, count, beat);
		}
		return drawing;
	}
	const nextPaint = () => new Promise(resolve => requestAnimationFrame(() => resolve()));

	let playing = false, playStart = 0, playFrom = 0;
	async function tick(now) {
		if (!playing) return;
		await draw((playFrom + Math.floor(((now - playStart) / 1000) * fps)) % frameCount);
		requestAnimationFrame(tick);
	}
	const api = {
		fps, frameCount,
		panels: panels.map((p, i) => ({ engine: p.spec.engine, demo: p.spec.demo, look: p.panel.look, loaded: p.panel.loaded, frameCount: p.panel.frameCount, stats: loaded.panels[i].stats })),
		/** Draws exactly frame f in every panel; resolves once that frame has been presented. */
		async seek(f) {
			playing = false;
			await draw(f);
			await nextPaint();
			return frame;
		},
		play() {
			if (playing) return;
			playing = true; playFrom = frame; playStart = performance.now();
			requestAnimationFrame(tick);
		},
		pause() { playing = false; },
	};

	layout();
	await draw(0);
	window.addEventListener("resize", () => { layout(); draw(frame); });
	window.addEventListener("keydown", e => {
		if (e.key === " ") { if (playing) api.pause(); else api.play(); }
		if (e.key === "ArrowRight") api.seek(frame + 1);
		if (e.key === "ArrowLeft") api.seek(frame - 1);
	});
	await nextPaint();
	if (params.get("autoplay") !== "0") api.play();
	return api;
}

// `ready` exists at once; the rest of the API is filled in when it resolves.
const lowvis = { ready: null, fps: CLIP_FPS, frameCount: 0, seek: async f => (await lowvis.ready, lowvis.seek(f)), play() {}, pause() {} };
lowvis.ready = start().then(api => { Object.assign(lowvis, api); return lowvis; });
window.lowvis = lowvis;
