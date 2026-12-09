import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { activeAt, resolveRailSchedule } from "./camera-rail-schedule.js";
import { sampleAt } from "./sample-at.js";
import { createCameraPerformance, createRailTake, framingFromCamera, shotHold, shotLook, shotShow, walkEye } from "./kernel/bind/camera.js";
import { ko } from "./locale.js";
import { aimRadiansPerPixel, readRailAimFeel } from "./rail-aim-feel.js";

/** The viewport drawn by the kernel (view-shadow.js), or null before it opened. */
const kernelView = () => globalThis.__cozyclayKernelView ?? null;

/** One pointer-locked rail performance. Nothing is authored until its last
 * frame has actually been applied; Escape, blur or a paused take discards
 * the draft and leaves the previous recording untouched. The take ticks on
 * each animation frame while it runs and shows its angle on the kernel's shot
 * camera, which it holds from the shot rigs until the take ends. */
function useRailRecording(options) {
	const handlers = useRef(options);
	useLayoutEffect(() => { handlers.current = options; });
	const session = useRef(null);
	const [active, setActive] = useState(false);

	const finish = useCallback((save = false) => {
		const take = session.current;
		if (!take) return;
		session.current = null;
		take.rail.end();
		if (take.raf) cancelAnimationFrame(take.raf);
		shotHold(false);
		kernelView()?.setMode({});
		setActive(false);
		handlers.current.setPlaying(false);
		handlers.current.previewEndRef.current = null;
		window.__cozyclayCameraGesture = false;
		if (document.pointerLockElement === take.canvas) document.exitPointerLock();
		if (save) handlers.current.writeTake(take.shot.id, { startFrame: take.start, samples: take.samples });
	}, []);

	useEffect(() => {
		const move = event => {
			const take = session.current;
			if (!take?.running || document.pointerLockElement !== take.canvas) return;
			// The mouse moves the target (the kernel's take); what the camera shows (and the take keeps) follows it through the filter in tick().
			take.rail.move(event.movementX, event.movementY);
		};
		const locked = () => {
			const take = session.current;
			if (!take) return;
			if (document.pointerLockElement !== take.canvas) { finish(); return; }
			if (take.running) return;
			take.running = true;
			shotHold(true);
			const frame = () => { if (session.current !== take) return; tickRef.current(); if (session.current === take) take.raf = requestAnimationFrame(frame); };
			take.raf = requestAnimationFrame(frame);
			window.__cozyclayCameraGesture = true;
			const current = handlers.current;
			current.setFrame(take.shot.startFrame + take.start);
			current.previewEndRef.current = take.shot.startFrame + take.end;
			current.setPlaying(true);
		};
		const failed = () => {
			if (!session.current) return;
			finish();
			handlers.current.onLockError();
		};
		const escape = event => {
			if (event.key !== "Escape" || !session.current) return;
			event.stopPropagation();
			finish();
		};
		const blur = () => finish();
		const pointer = event => {
			if (session.current?.canvas === event.target) event.stopPropagation();
		};
		// A take aims the camera, not objects under the locked cursor. Keep
		// these events out of scene selection, gizmos and their raycasters.
		document.addEventListener("pointermove", pointer, true);
		document.addEventListener("pointerdown", pointer, true);
		document.addEventListener("mousemove", move);
		document.addEventListener("pointerlockchange", locked);
		document.addEventListener("pointerlockerror", failed);
		window.addEventListener("keydown", escape, true);
		window.addEventListener("blur", blur);
		return () => {
			const take = session.current;
			session.current = null;
			take?.rail.end();
			if (take?.raf) cancelAnimationFrame(take.raf);
			if (take) { shotHold(false); kernelView()?.setMode({}); window.__cozyclayCameraGesture = false; }
			if (take && document.pointerLockElement === take.canvas) document.exitPointerLock();
			document.removeEventListener("mousemove", move);
			document.removeEventListener("pointerlockchange", locked);
			document.removeEventListener("pointerlockerror", failed);
			window.removeEventListener("keydown", escape, true);
			window.removeEventListener("blur", blur);
			document.removeEventListener("pointermove", pointer, true);
			document.removeEventListener("pointerdown", pointer, true);
		};
	}, [finish]);

	useEffect(() => {
		const take = session.current;
		// The final pose still has to run through the canvas before saving.
		if (take?.running && !options.playing && options.frameRef.current < take.shot.startFrame + take.end) finish();
		if (take && options.shot?.id !== take.shot.id) finish();
	});

	function start() {
		if (session.current) return false;
		const current = handlers.current, shot = current.shot;
		if (shot?.camera?.mode !== "rail") return false;
		const schedule = resolveRailSchedule({ ...shot.camera, frameCount: shot.endFrame - shot.startFrame + 1 });
		if (!activeAt(schedule, schedule.startFrame)) return false;
		const canvas = current.stageRef.current?.querySelector("canvas[data-kernel-view]") ?? current.stageRef.current?.querySelector("canvas");
		if (!canvas?.requestPointerLock) { current.onLockError(); return false; }
		const cleanShot = { ...shot, camera: { ...shot.camera, aimTake: null } };
		const initial = sampleAt(current.scene, cleanShot, shot.startFrame + schedule.startFrame).camera;
		if (!initial) return false;
		current.enterShotLook();
		current.manualRef.current = false;
		current.setMovePlaying(false);
		const feel = readRailAimFeel();
		const rail = createRailTake({ initial, perPixel: aimRadiansPerPixel(feel), smoothing: feel.smoothing, start: schedule.startFrame, end: schedule.endFrame });
		const take = { shot: cleanShot, scene: current.scene, canvas, running: false, rail, start: schedule.startFrame, end: schedule.endFrame, samples: [] };
		session.current = take;
		// the viewport's navigation is off for the take (App mounted FlyControls disabled while a take was active)
		kernelView()?.setMode({ navigation: false });
		setActive(true);
		window.__cozyclayCameraGesture = true;
		try {
			const request = canvas.requestPointerLock();
			request?.then(() => {
				if (!session.current && document.pointerLockElement === canvas) document.exitPointerLock();
			}, () => {
				if (session.current !== take) return;
				finish(); handlers.current.onLockError();
			});
		} catch {
			finish(); current.onLockError();
		}
		return true;
	}

	function tick() {
		const take = session.current;
		if (!take?.running) return;
		const current = handlers.current;
		const frame = current.frameRef.current;
		const local = frame - take.shot.startFrame;
		if (local < take.start || local > take.end) { finish(); return; }
		const sample = sampleAt(take.scene, take.shot, frame).camera;
		if (!sample) return;
		// The kernel's take: the filter steps on production time (the frames the playhead advanced), not on render
		// ticks; the camera shows the filtered angle, so the take keeps exactly what was seen, a skipped production
		// frame on the straight line between the last shown angle and this one (#1455).
		const step = take.rail.tick(local, current.fps);
		if (!step?.shown) { finish(); return; }
		const { yaw, pitch } = step.shown;
		current.look.current = { yaw, pitch, roll: (sample.rollDeg ?? 0) * Math.PI / 180 };
		// the kernel's shot camera: position set, YXZ rotation, the lens when it changed (cc-view page_modes.rs)
		shotShow({ position: [sample.pos.x, sample.pos.y, sample.pos.z], pitch, yaw, roll: current.look.current.roll, fov: sample.fovDeg });
		kernelView()?.repaint?.();
		if (step.done === "saved") { take.samples = step.samples; finish(true); }
	}
	const tickRef = useRef(tick);
	tickRef.current = tick;
	return { active, start, cancel: () => finish(), tick };
}

/** Preserve walk-camera recording for keyed shots; rail shots record aim. */
export function useCameraPerformance(options) {
	const current = useRef(options);
	useLayoutEffect(() => { current.current = options; });
	const rail = useRailRecording(options);
	const shotId = useRef(null);
	const walkRef = useRef(null);
	const [walking, setWalking] = useState(false);
	// the walked take samples the kernel's shot camera (its look angles read back from its rotation)
	useEffect(() => {
		const walk = createCameraPerformance({ sample: () => { const now = shotLook(); return now ? framingFromCamera(now.camera, now.look) : null; } });
		walkRef.current = walk;
		return () => { walk.cancel(); stopWalkEye(); };
	}, []);
	// FlyControls drove the shot camera while looking through it: during the take the viewport's input flies the
	// kernel's shot camera (walkEye) and the shot rigs leave it where the flight puts it (App's manual override)
	const walkEyeRef = useRef(null);
	function startWalkEye() {
		const view = kernelView();
		if (!view || walkEyeRef.current) return;
		walkEye("start");
		shotHold(true);
		const state = { raf: 0, last: performance.now() };
		const frame = (now) => {
			if (walkEyeRef.current !== state) return;
			const step = walkEye("frame", { dt: Math.max(0, (now - state.last) / 1000) });
			state.last = now;
			// the page paints on demand: only a frame that moved the camera asks for a picture
			if (step?.moved) view.repaint?.();
			state.raf = requestAnimationFrame(frame);
		};
		walkEyeRef.current = state;
		state.raf = requestAnimationFrame(frame);
		view.setMode({
			divert: (event, shaped) => {
				const answer = walkEye("input", { events: [shaped] });
				if (answer?.moved) view.repaint?.();
				// keys still reach the session and the App (FlyControls never kept them from the App's handler); a press
				// FlyControls left alone (a plain left press), and the moves and release outside its hold, reach the
				// session's handles and gizmo as they reached the window's listeners
				if (event.type.startsWith("key")) return null;
				const taken = answer?.navigating || answer?.claims?.includes("taken") || event.type === "wheel";
				return taken ? { navigating: Boolean(answer?.navigating) } : null;
			},
		});
	}
	function stopWalkEye() {
		const state = walkEyeRef.current;
		if (!state) return;
		walkEyeRef.current = null;
		cancelAnimationFrame(state.raf);
		walkEye("end");
		shotHold(false);
		kernelView()?.setMode({});
	}
	function start() {
		const value = current.current, walk = walkRef.current;
		if (walk.active || rail.active || !value.shot) return false;
		if (value.shot.camera?.mode === "rail") return rail.start();
		if (!walk.start({ startFrame: value.shot.startFrame, endFrame: value.shot.endFrame, fps: value.fps })) return false;
		value.enterShotLook();
		shotId.current = value.shot.id;
		value.manualRef.current = true;
		startWalkEye();
		setWalking(true);
		value.notify(ko("Recording camera performance — right-drag and WASD to shoot; Stop saves editable keys", "퍼포먼스 녹화 중 — 오른쪽 드래그와 WASD로 촬영하고 Stop으로 키를 저장하세요"));
		return true;
	}
	function stop() {
		if (rail.active) { rail.cancel(); return null; }
		const value = current.current, id = shotId.current, keys = walkRef.current.stop();
		stopWalkEye();
		shotId.current = null;
		setWalking(false);
		value.manualRef.current = false;
		if (!id || !keys.length) { value.notify(ko("No camera performance was recorded", "녹화된 퍼포먼스가 없습니다")); return null; }
		value.setFrame(keys.at(-1).frame);
		value.writeKeys(id, keys);
		value.notify(ko(`Camera performance saved as ${keys.length} editable keys`, `퍼포먼스를 편집 가능한 키 ${keys.length}개로 저장했어요`));
		return keys;
	}
	return { rail, active: walking || rail.active, start, stop };
}
