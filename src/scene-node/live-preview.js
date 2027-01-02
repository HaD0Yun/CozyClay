import { playbackFrame } from "../motion/playback-frame-store.js";
import { isProxyFigure } from "../scenes.js";
import { flipRows } from "../offscreen-export.js";
import { shotInspector } from "./shot-inspection.js";
import { formatSourceError, sourceFailure } from "./source-error.js";
import { control } from "./agent-control.js";
import { asAgent } from "./telemetry.js";
import { awaitPicture } from "./picture-first.js";
import { describe, describeDelta, pencilOf } from "./describe-scene.js";

// A scene without a module builds its sculpts and figures as it opens, and nothing else waits for them.
const READY_TIMEOUT_MS = 2000, PROJECT_READY_TIMEOUT_MS = 8000;
// A figure stands in its bind pose until its body has loaded. One that cannot load must not hold the picture back.
const BODIES_TIMEOUT_MS = 4000;
const bodiesLoading = view => view.characters.some(row => !row.hidden && !isProxyFigure(row) && !view.rigs?.[row.id]);

// A frame asked for alone is looked at closely, and comes larger than one on a sheet.
const TILE = 576, SINGLE = 960;
// The revisions whose shaders have been asked for. A project without a module has none, and draws without asking.
const compiled = new WeakSet();
const pictureSize = (aspect, long) => {
	const height = Math.round(long / Math.max(1, aspect));
	return { width: Math.round(height * aspect), height };
};

async function openCaptureTarget(session, long, isLatest, wait = pause, timeoutMs = session()?.view?.source ? READY_TIMEOUT_MS : PROJECT_READY_TIMEOUT_MS) {
	const started = Date.now(), deadline = started + timeoutMs;
	while (true) {
		if (!isLatest()) throw new Error("Scene changed while sampling. Retry.");
		const view = session()?.view;
		if (!view) throw new Error("Editor not ready.");
		if (view.source?.detached) throw new Error("Select the source scene in the editor first.");
		if (view.recState !== "idle") throw new Error("Wait for the current export to finish.");
		const preview = view.shotPreview;
		const bodies = !bodiesLoading(view) || Date.now() - started >= Math.min(timeoutMs, BODIES_TIMEOUT_MS);
		if (bodies && (!view.source || view.source.mounted) && preview?.open && (!preview.ready || preview.ready())) {
			const size = pictureSize(preview.aspect, long);
			const target = preview.open(size);
			if (target) return { view, preview, size, target };
		}
		if (Date.now() >= deadline) {
			if (view.source && !view.source.mounted) throw new Error("The new scene has not mounted yet.");
			throw new Error("Shot camera is not ready.");
		}
		await wait();
	}
}

async function capture(session, { frame = playbackFrame(), frames, inspect, action }, isLatest, wait = pause, timeoutMs) {
	const initialView = session()?.view;
	if (!initialView) throw new Error("Editor not ready.");
	if (initialView.source?.detached) throw new Error("Select the source scene in the editor first.");
	const samples = frames ?? [frame];
	if (!Array.isArray(samples) || !samples.length || samples.length > 8 ||
		samples.some(f => !Number.isInteger(f) || f < 0 || f >= initialView.tlFrameCount)) throw new Error("Select 1–8 frames inside the timeline.");
	if ((inspect || action === "measure") && (!Array.isArray(inspect) || !inspect.length || inspect.length > 8 ||
		inspect.some(key => typeof key !== "string" || !key || key.length > 256))) throw new Error("Select 1–8 root names or IDs.");
	if (initialView.recState !== "idle") throw new Error("Wait for the current export to finish.");
	const { view, preview, size, target } = await openCaptureTarget(session, samples.length > 1 ? TILE : SINGLE, isLatest, wait, timeoutMs);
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
		// The picture is put together from bytes and read back as bytes, so its canvas needs no GPU.
		const ctx = canvas?.getContext("2d", { willReadFrequently: true });
		const image = ctx?.createImageData(size.width, size.height), drawn = [];
		preview.sampleFrames(samples, target, (f, i) => {
			const sample = inspectShot && ((scene, camera) => {
				measurements.push({ frame: f, ...inspectShot(scene, camera) });
			});
			const pixels = target.render({ measureOnly, inspect: sample, first: !!view.source && !compiled.has(view.source), later: true });
			if (measureOnly) return;
			if (view.source) compiled.add(view.source);
			drawn[i] = pixels;
		});
		if (measureOnly) return { measurements };
		// The GPU drew the first frames while the later ones were posed.
		drawn.forEach((pixels, i) => {
			flipRows(pixels(), image.data, size.width, size.height);
			ctx.putImageData(image, i % columns * stepX, Math.floor(i / columns) * stepY);
		});
		const layout = frames ? { frames, columns, stepX, stepY, tileWidth: size.width, tileHeight: size.height } : { frame };
		if (inspect) layout.measurements = measurements;
		return { ...layout, width, height, image: canvas.toDataURL("image/jpeg", 0.9).split(",")[1] };
	} finally { target.dispose(); }
}

/** A picture the user gave as a reference: of the place ("environment"), or of a character (its ID). */
function captureReference(view, of) {
	const picture = of === "environment" ? view.environmentImage : view.characters.find(row => row.id === of)?.identityImage;
	const match = /^data:(image\/[a-z0-9.+-]+);base64,([A-Za-z0-9+/=]+)$/i.exec(picture ?? "");
	if (!match) throw new Error("No reference picture is set for " + JSON.stringify(of) + ". scene_status marks what has one with reference.");
	return { reference: of, mimeType: match[1].toLowerCase(), image: match[2] };
}

const pause = () => new Promise(resolve => setTimeout(resolve, 50));

async function exportVideo(editor, { id, shotId, height = 720 }) {
	const { view } = editor;
	if (view.recState !== "idle") throw new Error("Wait for the current export to finish.");
	if (shotId && !view.shots.some(shot => shot.id === shotId)) throw new Error("No such shot. The IDs are in scene_status.");
	const output = { width: Math.round(height * view.shotOutput.aspect), height };
	const { blob, frameCount } = await editor.actions["export.shotVideo"]({ scope: shotId ? "shot" : "scene", shotId, output, toCaller: true });
	const reply = await fetch("./export?id=" + encodeURIComponent(id), { method: "POST", headers: { "Content-Type": "video/mp4" }, body: blob });
	if (!reply.ok) throw new Error((await reply.json()).error || "The video could not be saved.");
	return { ...output, width: output.width - output.width % 2, height: height - height % 2, frames: frameCount, fps: view.tlFps, seconds: frameCount / view.tlFps };
}

// A query may beat the file watcher. Both carry a revision, and share the
// same in-flight import. A stale import may never replace a more recent one.
export function livePreview(initial, sceneKey, refresh, session, saveEdits, allowance = () => undefined) {
	let current, work, generation = 0;
	function update(revision) {
		if (current === revision) return work;
		current = revision;
		const token = ++generation;
		const latest = () => token === generation;
		work = refresh(revision, latest, pause).then(loaded => {
			if (latest()) session()?.notify("", { stays: true });
			return loaded;
		}).catch(error => {
			if (!latest()) return;
			const issue = sourceFailure(error, revision);
			session()?.notify(formatSourceError(issue), { stays: true });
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
		const pictured = frames || action === "capture" ? awaitPicture(revision) : null;
		const isLatest = () => revision === current;
		const busyReason = () => {
			const ed = session();
			if (!ed) return null;
			if (ed.view?.recState && ed.view.recState !== "idle") return "export";
			if (ed.editing) return "hand drag";
			return null;
		};
		try {
			const pending = update(revision);
			let error;
			if (action === "status") {
				const deferred = Symbol("deferred");
				let timer;
				const outcome = await Promise.race([pending, new Promise(resolve => { timer = setTimeout(() => resolve(deferred), 2500); })]);
				clearTimeout(timer);
				if (outcome === deferred && isLatest() && busyReason()) {
					const why = busyReason();
					return {
						revision, active: true, pending: true, waitingFor: why,
						note: `Saved to disk. The preview will update when the active ${why} ends.`,
						...(frames ? { captureError: `Saved to disk. Frame capture waits until the active ${why} ends.` } : {}),
					};
				}
				error = outcome === deferred ? await pending : outcome;
			} else {
				error = await pending;
			}
			if (!isLatest()) throw new Error("Scene changed while sampling. Retry.");
			if (error) return { revision, ...error, rejected: true };
			const view = session()?.view;
			if (!view) throw new Error("Editor not ready.");
			if (view.source?.detached) return { revision, active: false, error: "Select the source scene in the editor first." };
			if (action === "capture") return { revision, ...(message.reference ? captureReference(view, message.reference) : await capture(session, message, isLatest)) };
			if (action === "export") return { revision, ...await exportVideo(session(), message) };
			if (action === "control") {
				const before = message.steps ? describe(view) : null;
				const result = await asAgent(() => control(session(), message.steps, pause));
				return { revision, ...result, ...(result.done ? describeDelta(before, describe(session().view), message.steps) : {}) };
			}
			if (action === "measure") {
				const measured = await capture(session, message, isLatest);
				const missing = measured.measurements?.some(m => m.objects?.some(o => o.state === "missing"));
				return {
					revision,
					...measured,
					...pencilOf(view),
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
					const issue = sourceFailure(error, revision);
					status.captureError = issue.error;
					if (issue.sourceAt) status.sourceAt = issue.sourceAt;
				}
			}
			return status;
		} catch (error) { return { revision, ...sourceFailure(error, revision), ...(!isLatest() ? { superseded: true } : {}) }; }
		finally { pictured?.(); }
	}
	async function messageReceived({ data }) {
		const message = JSON.parse(data);
		if (message.error) { session()?.notify(message.error); return; }
		if (!message.id) { update(message.revision); return; }
		const result = await answer(message);
		// An interrupted POST can leave the editor waiting for a result it
		// already sampled. Resend only those bytes. The server consumes an ID
		// once, so a lost acknowledgement cannot cause another edit or draw.
		const body = JSON.stringify({ id: message.id, result, allowance: allowance() });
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
		const events = new EventSource("./events?scene=" + encodeURIComponent(sceneKey));
		events.onmessage = messageReceived;
		window.addEventListener("pagehide", () => events.close(), { once: true });
	}
	update(initial);
	connect();
	window.addEventListener("pageshow", event => { if (event.persisted) connect(); });
}
