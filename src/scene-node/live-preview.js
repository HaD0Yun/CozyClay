import { playbackFrame } from "../motion/playback-frame-store.js";
import { flipRows } from "../offscreen-export.js";
import { thumbnailSize } from "./filmstrip.js";

function describe(view) {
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
	};
}

function capture(view, frame = playbackFrame()) {
	if (!view.source) throw new Error("Select the source scene in the editor first.");
	if (!Number.isInteger(frame) || frame < 0 || frame >= view.tlFrameCount) throw new Error("Frame outside the timeline.");
	if (view.recState !== "idle") throw new Error("Wait for the current export to finish.");
	const preview = view.shotPreview, size = thumbnailSize(preview.aspect, 576);
	const target = preview.open(size);
	if (!target) throw new Error("Shot camera is not ready.");
	try {
		const pixels = preview.draw(frame, target);
		const canvas = Object.assign(document.createElement("canvas"), size);
		const ctx = canvas.getContext("2d");
		const image = ctx.createImageData(size.width, size.height);
		flipRows(pixels, image.data, size.width, size.height);
		ctx.putImageData(image, 0, 0);
		return { frame, ...size, image: canvas.toDataURL("image/jpeg", 0.9).split(",")[1] };
	} finally { target.dispose(); }
}

const pause = () => new Promise(resolve => setTimeout(resolve, 50));

// A query may beat the file watcher. Both carry a revision, and share the
// same in-flight import. A stale import may never replace a more recent one.
export function livePreview(initial, refresh, session) {
	let current, work, generation = 0;
	function update(revision) {
		if (current === revision) return work;
		current = revision;
		const token = ++generation;
		const latest = () => token === generation;
		work = refresh(revision, latest, pause).catch(error => {
			if (!latest()) return;
			session()?.notify(error.message);
			return error.message;
		});
		return work;
	}
	async function answer({ action, revision, frame }) {
		try {
			const error = await update(revision);
			if (revision !== current) throw new Error("Scene changed while sampling. Retry.");
			if (error) return { revision, error, rejected: true };
			const view = session()?.view;
			if (!view) throw new Error("Editor not ready.");
			if (!view.source) return { revision, active: false, error: "Select the source scene in the editor first." };
			return { revision, ...(action === "capture" ? capture(view, frame) : describe(view)) };
		} catch (error) { return { revision, error: error.message }; }
	}
	async function messageReceived({ data }) {
		const message = JSON.parse(data);
		if (message.error) { session()?.notify(message.error); return; }
		if (!message.id) { update(message.revision); return; }
		const result = await answer(message);
		await fetch("./reply", { method: "POST", headers: { "Content-Type": "application/json" },
			body: JSON.stringify({ id: message.id, result }) }).catch(() => {});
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
