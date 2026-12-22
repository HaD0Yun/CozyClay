import { playbackFrame } from "../motion/playback-frame-store.js";
import { flipRows } from "../offscreen-export.js";
import { thumbnailSize } from "./filmstrip.js";
import { shotInspector } from "./shot-inspection.js";
import { pencilState } from "./pencil-store.js";

function samplePencilPoints(points, limit = 32) {
	if (!Array.isArray(points) || !points.length) return [];
	const round = (pt) => pt.map((n) => Math.round(n * 1000) / 1000);
	if (points.length <= limit) return points.map(round);
	const out = [];
	const step = (points.length - 1) / (limit - 1);
	for (let i = 0; i < limit; i++) out.push(round(points[Math.round(i * step)]));
	return out;
}

function describe(view) {
	const strokes = pencilState().strokes;
	return {
		active: !!view.source, title: view.projectName, sceneId: view.activeSceneId,
		frame: playbackFrame(), frames: view.tlFrameCount, fps: view.tlFps, selected: view.selectedHierarchyId,
		objects: view.sceneObjects.map(row => ({
			id: row.id, name: row.name, hidden: row.hidden, position: [row.x, row.y, row.z],
			rotation: [row.rotX, row.rot, row.rotZ], scale: [row.scaleX, row.scaleY, row.scaleZ],
		})),
		characters: view.characters.map(row => ({ id: row.id, name: row.name, poseKeys: row.ikEdits?.keys?.length ?? 0 })),
		cuts: view.shots.map(shot => ({ name: shot.name, start: shot.startFrame, end: shot.endFrame,
			keys: shot.cameraKeys?.length ?? 0, rail: !!shot.camera?.cameraRail })),
		...(strokes.length ? { pencil: strokes.map((s) => ({ id: s.id, color: s.color, points: samplePencilPoints(s.points) })) } : {}),
	};
}

const READY_TIMEOUT_MS = 2000;

async function openCaptureTarget(session, isLatest, wait = pause, timeoutMs = READY_TIMEOUT_MS) {
	const deadline = Date.now() + timeoutMs;
	while (true) {
		if (!isLatest()) throw new Error("Scene changed while sampling. Retry.");
		const view = session()?.view;
		if (!view) throw new Error("Editor not ready.");
		if (!view.source || view.source.detached) throw new Error("Select the source scene in the editor first.");
		if (view.recState !== "idle") throw new Error("Wait for the current export to finish.");
		const preview = view.shotPreview;
		if (view.source.mounted && preview?.open && (!preview.ready || preview.ready())) {
			const size = thumbnailSize(preview.aspect, 576);
			const target = preview.open(size);
			if (target) return { view, preview, size, target };
		}
		if (Date.now() >= deadline) {
			if (!view.source.mounted) throw new Error("The new scene has not mounted yet.");
			throw new Error("Shot camera is not ready.");
		}
		await wait();
	}
}

async function capture(session, { frame = playbackFrame(), frames, inspect, action }, isLatest, wait = pause, timeoutMs = READY_TIMEOUT_MS) {
	const initialView = session()?.view;
	if (!initialView) throw new Error("Editor not ready.");
	if (!initialView.source || initialView.source.detached) throw new Error("Select the source scene in the editor first.");
	const samples = frames ?? [frame];
	if (!Array.isArray(samples) || !samples.length || samples.length > 8 ||
		samples.some(f => !Number.isInteger(f) || f < 0 || f >= initialView.tlFrameCount)) throw new Error("Select 1–8 frames inside the timeline.");
	if ((inspect || action === "measure") && (!Array.isArray(inspect) || !inspect.length || inspect.length > 8 ||
		inspect.some(key => typeof key !== "string" || !key || key.length > 256))) throw new Error("Select 1–8 root names or IDs.");
	if (initialView.recState !== "idle") throw new Error("Wait for the current export to finish.");
	const { view, preview, size, target } = await openCaptureTarget(session, isLatest, wait, timeoutMs);
	try {
		if (samples.some(f => f >= view.tlFrameCount)) throw new Error("Select 1–8 frames inside the timeline.");
		const columns = Math.ceil(Math.sqrt(samples.length));
		// Align each picture to its own JPEG blocks. Otherwise the next tile
		// changes the encoding of the previous one at aspect ratios like 16:9.
		const stepX = Math.ceil((size.width + 4) / 16) * 16, stepY = Math.ceil((size.height + 4) / 16) * 16;
		const width = (columns - 1) * stepX + size.width, height = Math.floor((samples.length - 1) / columns) * stepY + size.height;
		const measurements = [];
		const inspectShot = inspect && shotInspector(view, inspect);
		const measureOnly = action === "measure";
		const canvas = measureOnly ? null : Object.assign(document.createElement("canvas"), { width, height });
		const ctx = canvas?.getContext("2d");
		const image = ctx?.createImageData(size.width, size.height);
		preview.sampleFrames(samples, target, (f, i) => {
			const sample = inspectShot && ((scene, camera) => {
				measurements.push({ frame: f, ...inspectShot(scene, camera) });
			});
			const pixels = target.render({ measureOnly, inspect: sample });
			if (measureOnly) return;
			flipRows(pixels, image.data, size.width, size.height);
			ctx.putImageData(image, i % columns * stepX, Math.floor(i / columns) * stepY);
		});
		if (measureOnly) return { measurements };
		const layout = frames ? { frames, columns, stepX, stepY, tileWidth: size.width, tileHeight: size.height } : { frame };
		if (inspect) layout.measurements = measurements;
		return { ...layout, width, height, image: canvas.toDataURL("image/jpeg", 0.9).split(",")[1] };
	} finally { target.dispose(); }
}

// Keep the browser stack private. The host owns the matching revision and
// can show a small excerpt even if this update is about to be rolled back.
function failure(error, revision) {
	const result = { error: error?.message || String(error) || "Scene failed to load." };
	const prefix = "/scene/content.js?revision=" + revision + ":";
	for (const line of String(error?.stack || "").split("\n").slice(1)) {
		const start = line.indexOf(prefix);
		if (start < 0) continue;
		const match = /^(\d+):(\d+)/.exec(line.slice(start + prefix.length));
		if (match) {
			result.sourceAt = [Number(match[1]), Number(match[2])];
			break;
		}
	}
	return result;
}

const pause = () => new Promise(resolve => setTimeout(resolve, 50));

// A query may beat the file watcher. Both carry a revision, and share the
// same in-flight import. A stale import may never replace a more recent one.
export function livePreview(initial, refresh, session, saveEdits) {
	let current, work, generation = 0;
	function update(revision) {
		if (current === revision) return work;
		current = revision;
		const token = ++generation;
		const latest = () => token === generation;
		work = refresh(revision, latest, pause).catch(error => {
			if (!latest()) return;
			const issue = failure(error, revision);
			session()?.notify(issue.error);
			return issue;
		});
		return work;
	}
	async function answer(message) {
		const { action, revision, frames } = message;
		if (action === "save") {
			try { await saveEdits(); return { saved: true }; }
			catch (error) { return { error: error.message, gone: error.gone === true }; }
		}
		const isLatest = () => revision === current;
		try {
			const error = await update(revision);
			if (!isLatest()) throw new Error("Scene changed while sampling. Retry.");
			if (error) return { revision, ...error, rejected: true };
			const view = session()?.view;
			if (!view) throw new Error("Editor not ready.");
			if (!view.source || view.source.detached) return { revision, active: false, error: "Select the source scene in the editor first." };
			if (action === "capture") return { revision, ...await capture(session, message, isLatest) };
			if (action === "measure") {
				const measured = await capture(session, message, isLatest);
				const strokes = pencilState().strokes;
				const missing = measured.measurements?.some(m => m.objects?.some(o => o.state === "missing"));
				return {
					revision,
					...measured,
					...(strokes.length ? { pencil: strokes.map((s) => ({ id: s.id, color: s.color, points: samplePencilPoints(s.points) })) } : {}),
					...(missing ? { objects: view.sceneObjects.map(row => ({ id: row.id, name: row.name })) } : {}),
				};
			}
			const status = { revision, ...describe(view) };
			if (frames) {
				try {
					const { image, ...sheet } = await capture(session, message, isLatest);
					return { ...status, sheet, image };
				} catch (error) {
					if (!isLatest()) throw error;
					// A failed review must not roll back successfully loaded code.
					const issue = failure(error, revision);
					status.captureError = issue.error;
					if (issue.sourceAt) status.sourceAt = issue.sourceAt;
				}
			}
			return status;
		} catch (error) { return { revision, ...failure(error, revision) }; }
	}
	async function messageReceived({ data }) {
		const message = JSON.parse(data);
		if (message.error) { session()?.notify(message.error); return; }
		if (!message.id) { update(message.revision); return; }
		const result = await answer(message);
		// An interrupted POST can leave the editor waiting for a result it
		// already sampled. Resend only those bytes. The server consumes an ID
		// once, so a lost acknowledgement cannot cause another edit or draw.
		const body = JSON.stringify({ id: message.id, result });
		for (let attempt = 0; attempt < 2; attempt++) {
			try {
				const ack = await fetch("./reply", { method: "POST", headers: { "Content-Type": "application/json" }, body });
				await ack.text();
				return;
			} catch {
				if (attempt) return;
				await pause();
			}
		}
	}
	function connect() {
		const events = new EventSource("./events");
		events.onmessage = messageReceived;
		window.addEventListener("pagehide", () => events.close(), { once: true });
	}
	update(initial);
	connect();
	window.addEventListener("pageshow", event => { if (event.persisted) connect(); });
}
