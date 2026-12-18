import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, renameSync, rmSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = resolve(fileURLToPath(new URL("../..", import.meta.url)));

const FPS = 24;
const sceneOf = d => { const all = d?.scenes?.scenes ?? []; return all.find(s => s.id === d?.scenes?.activeSceneId) ?? all[0]; };

/** ffmpeg: numbered PNGs at FPS into an H.264 mp4 (mpeg4 when this ffmpeg has no H.264 encoder). */
function encode(dir, count, file) {
	const common = ["-y", "-loglevel", "error", "-framerate", String(FPS), "-i", join(dir, "seq-%06d.png"), "-frames:v", String(count), "-pix_fmt", "yuv420p"];
	let r = spawnSync("ffmpeg", [...common, "-c:v", "libx264", "-crf", "20", "-preset", "veryfast", file], { encoding: "utf8" });
	if (r.status !== 0) r = spawnSync("ffmpeg", [...common, "-c:v", "mpeg4", "-q:v", "3", file], { encoding: "utf8" });
	if (r.status !== 0) throw new Error(`ffmpeg could not encode the frames: ${(r.stderr || r.error?.message || "").trim().split("\n").at(-1)}`);
}

/**
 * The video of the scene as it is: every shot from its first to its last frame, in start order, through its camera,
 * drawn by the kernel (cozykernel, on the GPU). Frames of the timeline that no shot owns have no camera and are not in the video
 * (camera.frames_outside_shots counts them). A scene with no shot gets the base harness's default (one shot over the
 * whole timeline framing every person as a wide shot) in a COPY of the document: the agent's own session, its names
 * and what its answers told stay as the agent left them. One with no person either is drawn from the top (plan).
 * Returns { file, frames, camera, document? (the copy the video was drawn from, when the harness framed it) }.
 */
export async function video({ kernel, session, file, turn, out, width, height, threads = null }) {
	const { document } = await kernel.call("doc", session, {});
	// the people a wide shot frames: box people, and in a human project its rig figures
	const person = c => c.model === "proxy-figure" || (document.form === "human" && c.model === "x-bot-tpose");
	const scene = sceneOf(document), frameCount = scene?.shotDocument?.frameCount ?? 360, people = (scene?.stage?.characters ?? []).filter(c => person(c) && !c.hidden);
	let from = session, shots = scene?.shotDocument?.shots ?? [], copied = null;
	let camera = { by: shots.length ? "agent" : "none", shots_after_turn: shots.length };
	if (!shots.length && people.length) {
		// the base harness (box-run.mjs): shot.create, setRange 0..frameCount, frame every person as a "wide shot"; over=shot
		// is refused for box people by the kernel as by the base page, so the shot is held from its start
		const copy = `video-t${turn}`, script = `harness_wide = shot(0, ${frameCount}, size=wide)`;
		try {
			await kernel.call("open", copy, { document });
			const obs = await kernel.call("eval", copy, { script });
			copied = (await kernel.call("doc", copy, {})).document;
			from = copy; shots = sceneOf(copied)?.shotDocument?.shots ?? [];
			camera = { by: "harness", shots_after_turn: 0, actions: [`eval ${script} (in a copy of the document): ${obs.text.split("\n")[0]}`] };
		} catch (error) {
			camera = { by: "harness", shots_after_turn: 0, actions: [`eval ${script} (in a copy of the document): ${error.message}`] };
			await kernel.call("close", copy, {}).catch(() => {});
		}
	}
	const dir = join(out, "frames");
	rmSync(dir, { recursive: true, force: true });
	mkdirSync(dir, { recursive: true });
	const files = [];
	// threads: the frames drawn on that many threads (CONTRACT-HUMAN.md 6.1); a kernel that answers NOT_BUILT for it draws
	// them one by one, and the answer says so (drawn.threads)
	const drawn = { threads: threads ?? 1, ms: 0 };
	const frames = async params => {
		const t0 = Date.now();
		try {
			if (threads === null) return (await kernel.call("frames", from, params)).files;
			try { return (await kernel.call("frames", from, { ...params, threads })).files; } catch (error) {
				if (error?.code !== "NOT_BUILT") throw error;
				drawn.threads = `asked ${threads}; the kernel answered NOT_BUILT (${error.message}), so the frames were drawn one by one`;
				threads = null;
				return (await kernel.call("frames", from, params)).files;
			}
		} finally { drawn.ms += Date.now() - t0; }
	};
	try {
		// a human project: the whole timeline as the Studio's export records it (the kernel's timeline view, CONTRACT-HUMAN.md
		// 6.1), so the kernel's video and the Studio's hold the same frames; a kernel without that view draws the shots
		let timeline = false;
		if (document.form === "human") {
			try { files.push(...(await frames({ view: "timeline", width, height, dir }))); timeline = true; camera = { ...camera, view: "timeline", frames_drawn: files.length }; }
			// INVALID_ARGUMENT: a kernel without the view; NOT_FOUND: a scene with no shot, which the plan view draws below
			catch (error) { if (error?.code !== "INVALID_ARGUMENT" && error?.code !== "NOT_FOUND") throw error; }
		}
		if (timeline) { /* drawn */ } else if (shots.length) {
			for (const s of [...shots].sort((a, b) => a.startFrame - b.startFrame)) files.push(...(await frames({ shot: s.id, from: s.startFrame, to: s.endFrame, width, height, dir })));
			camera = { ...camera, frames_in_shots: files.length, frames_outside_shots: Math.max(0, frameCount - files.length) };
		} else {
			camera = { ...camera, view: "plan", note: `no shot${people.length ? "" : " and no person"}: the timeline is drawn from the top (plan view)` };
			files.push(...(await frames({ view: "plan", from: 0, to: frameCount - 1, width, height, dir })));
		}
	} finally { if (from !== session) await kernel.call("close", from, {}).catch(() => {}); }
	files.forEach((f, i) => renameSync(f, join(dir, `seq-${String(i).padStart(6, "0")}.png`)));
	const e0 = Date.now();
	encode(dir, files.length, file);
	rmSync(dir, { recursive: true, force: true });
	return { file, frames: files.length, camera, drawn: { ...drawn, encode_ms: Date.now() - e0 }, ...(copied && from !== session ? { document: copied } : {}) };
}

/**
 * The video of a document drawn by the Studio of this tree (CONTRACT-HUMAN.md 6.2): the script's command line, its last
 * stdout line as JSON. Returns { ok, file, frames, seconds, renderer, ms, error? }; never throws.
 */
export function studioDrawn({ script, project, file, portBase, log }) {
	const t0 = Date.now();
	const r = spawnSync(process.execPath, [script, "--project", project, "--tree", REPO, "--out", file, "--port-base", String(portBase)], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, timeout: 30 * 60_000 });
	const lines = String(r.stdout ?? "").trim().split("\n").filter(Boolean);
	let said = null; try { said = JSON.parse(lines.at(-1) ?? ""); } catch { /* no answer line */ }
	const ms = Date.now() - t0;
	if (r.status !== 0 || !said || !existsSync(file)) {
		const why = `${said?.error ?? (String(r.stderr ?? "").trim().split("\n").at(-1) || r.error?.message || `exit ${r.status}`)}`;
		log(`the Studio's video of ${project} failed: ${why}`);
		return { ok: false, file: null, ms, error: why.slice(0, 400) };
	}
	return { ok: true, file, frames: said.frames ?? null, seconds: said.seconds ?? said.video_seconds ?? null, renderer: said.renderer ?? null, ms, way: said.way ?? `studio (${basename(script)})` };
}
