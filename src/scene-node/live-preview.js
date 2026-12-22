import { playbackFrame } from "../motion/playback-frame-store.js";
import { flipRows } from "../offscreen-export.js";
import { thumbnailSize } from "./filmstrip.js";
import { shotInspector } from "./shot-inspection.js";
import { sourceFailure } from "./source-error.js";
import { fromModule, handEdits } from "./source-update.js";
import { control } from "./agent-control.js";

function samplePencilPoints(points, limit = 32) {
	if (!Array.isArray(points) || !points.length) return [];
	const round = (pt) => pt.map((n) => Math.round(n * 1000) / 1000);
	if (points.length <= limit) return points.map(round);
	const out = [];
	const step = (points.length - 1) / (limit - 1);
	for (let i = 0; i < limit; i++) out.push(round(points[Math.round(i * step)]));
	return out;
}

const pencilOf = ({ pencil }) => pencil.length ? { pencil: pencil.map(({ id, color, points }) => ({ id, color, points: samplePencilPoints(points) })) } : {};

function describe(view) {
	const runtimeError = view.source?.runtimeErrors?.current();
	const module = view.source?.template.scenes[0], own = module?.shotDocument.shots ?? [];
	const byHand = view.source ? view.shots.filter(shot => !fromModule(shot, own)) : [];
	const { fields, removed } = handEdits(view.sceneObjects, module?.objects ?? []);
	const notes = [
		byHand.length && "Cuts marked byHand were made or changed in the editor. Their frames show that camera and not the module's. scene_control with shot.reset puts the module's cuts and camera back.",
		[...fields.values()].some(list => list.length) && "The fields in an object's byHand were set in the editor and stay as they are when the module changes them; rotation and scale come on top of the module's. object.reset {id} gives them back to the module.",
		removed.length && "The user removed the objects in removedByHand: they are in the module and are not drawn. object.reset {id} brings one back.",
	].filter(Boolean);
	return {
		active: !!view.source, title: view.projectName, sceneId: view.activeSceneId,
		frame: playbackFrame(), frames: view.tlFrameCount, fps: view.tlFps, selected: view.selectedHierarchyId,
		objects: view.sceneObjects.map(row => ({
			id: row.id, name: row.name, hidden: row.hidden, position: [row.x, row.y, row.z],
			rotation: [row.rotX, row.rot, row.rotZ], scale: [row.scaleX, row.scaleY, row.scaleZ],
			...(fields.get(row.id)?.length ? { byHand: fields.get(row.id) } : {}),
		})),
		...(removed.length ? { removedByHand: removed } : {}),
		characters: view.characters.map(row => ({ id: row.id, name: row.name, poseKeys: row.ikEdits?.keys?.length ?? 0 })),
		cuts: view.shots.map(shot => ({ id: shot.id, name: shot.name, ...(byHand.includes(shot) ? { byHand: true } : {}), start: shot.startFrame, end: shot.endFrame,
			keys: shot.cameraKeys?.length ?? 0, rail: !!shot.camera?.cameraRail })),
		...(notes.length ? { note: notes.join(" ") } : {}),
		...pencilOf(view),
		...(runtimeError ? { error: runtimeError.error, ...(runtimeError.sourceAt ? { sourceAt: runtimeError.sourceAt } : {}) } : {}),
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
export function livePreview(initial, sceneKey, refresh, session, saveEdits) {
	let current, work, generation = 0;
	function update(revision) {
		if (current === revision) return work;
		current = revision;
		const token = ++generation;
		const latest = () => token === generation;
		work = refresh(revision, latest, pause).catch(error => {
			if (!latest()) return;
			const issue = sourceFailure(error, revision);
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
			if (action === "export") return { revision, ...await exportVideo(session(), message) };
			if (action === "control") {
				const result = await control(session(), message.steps, pause);
				return { revision, ...result, ...(result.done ? describe(session().view) : {}) };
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
		} catch (error) { return { revision, ...sourceFailure(error, revision) }; }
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
		const events = new EventSource("./events?scene=" + encodeURIComponent(sceneKey));
		events.onmessage = messageReceived;
		window.addEventListener("pagehide", () => events.close(), { once: true });
	}
	update(initial);
	connect();
	window.addEventListener("pageshow", event => { if (event.persisted) connect(); });
}
