import { navLock } from "./bind/camera.js";
import { viewEvent } from "./view-events.js";

const text = value => JSON.stringify(value ?? null);

/** Route viewport events to the active mode, pose handles, or camera in that order. */
export function bindViewInput({ view, kernel, canvas, opened, pose, doc, send, page, playhead, relayout, repaint, fail }) {
	let held = false, at = null, pressDoc = null;
	// FlyControls asks for the pointer lock during a held navigation: the cursor stands still and the moves come as
	// movementX/Y, added to where the pointer was. When and how often it asks, and what a lock change or a lost capture
	// does to the hold, is the kernel's (cc-view camera/nav_lock.rs through bind/camera.js `navLock`); a refusal leaves
	// the moves on their client positions. A mode that turns the navigation off (Sculpt's turntable, a rail take: the
	// page's FlyControls were not mounted then) leaves the lock to itself; a mode may take the canvas's input
	// (`setMode({ divert })`: an answer `{ navigating }` means it took the event, and the lock follows that hold).
	const locked = () => document.pointerLockElement === canvas;
	let navigation = true, divert = null;
	const lockId = view;
	const lockCall = (call, extra = {}) => { try { return navLock(call, { id: lockId, held, locked: locked(), ...extra }) ?? {}; } catch (error) { fail(error); return {}; } };
	const requestLock = () => {
		try { const r = canvas.requestPointerLock?.(); r?.catch?.(() => lockCall("refused")); } catch { lockCall("refused"); }
	};
	const setHeld = next => {
		if (held === next) return;
		held = next;
		globalThis.__cozyclayCameraGesture = held;
	};
	const lockDid = out => {
		if (out.request) requestLock();
		if (out.exit && locked()) document.exitPointerLock();
		if (out.end && held) { setHeld(false); send([{ type: "blur" }]); }
	};
	const lock = (navigating, event) => {
		if (!navigation) { setHeld(navigating); return; }
		const before = held;
		setHeld(navigating);
		if (navigating && !before) lockDid(lockCall("press", { pointerType: event?.pointerType || "mouse" }));
		else if (navigating && event?.type === "pointermove") lockDid(lockCall("move", { pointerType: event.pointerType || "mouse" }));
		else if (!navigating && before) lockDid(lockCall("end", { held: true }));
	};
	// Pose mode's handles (crate cc-viewport pose.rs through pose-kernel.js): true when they took the event
	let poseHeld = false;
	const posePointer = shaped => {
		let answer;
		try { answer = kernel.view("pose.event", { view, events: [shaped] }); }
		catch (error) { fail(error); return false; }
		if (answer.focus !== undefined) globalThis.__cozyclayPoseFocus = answer.focus;
		if (answer.finished) {
			try { pose().finishDrag(answer.finished.solves, answer.pose?.targets ?? null); }
			catch (error) { fail(error); console.warn("kernel view: the pose edit did not reach the kernel", error); globalThis.__cozyclay?.notify?.(error.message); }
		}
		const taken = answer.consumed || poseHeld || answer.held;
		poseHeld = answer.held;
		if (answer.solves?.length || answer.focus !== undefined || answer.finished) repaint();
		// a move the handles did not take still reaches the view (hover, the cursor)
		return shaped.type === "mouseMoved" ? taken && answer.held : taken;
	};
	const onPointer = event => {
		if (!opened()) return;
		if (event.type === "pointercancel") { onBlur(); return; }
		if (event.type === "pointermove" && locked() && at) at = { x: at.x + (event.movementX || 0), y: at.y + (event.movementY || 0) };
		else at = { x: event.clientX, y: event.clientY };
		const shaped = viewEvent(event, at);
		if (!shaped) return;
		const taken = divert?.(event, shaped);
		if (taken) {
			if (event.type === "pointerdown") { try { canvas.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ } }
			lock(Boolean(taken.navigating), event);
			if (event.type === "pointerup" && canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
			return;
		}
		// Pose mode (pose-kernel.js): the handles take the pointer first; a press they took, and the drag it starts,
		// do not reach the camera controls (posestudio.jsx stopImmediatePropagation)
		if (pose()?.open() && posePointer(shaped)) {
			if (event.type === "pointerdown") { try { canvas.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ } }
			if (event.type === "pointerup" && canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
			return;
		}
		if (event.type === "pointerdown") {
			pressDoc ??= text(doc());
			try { canvas.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ }
		}
		// The animation frame and resize listener already follow layout. Do not force a
		// synchronous layout read for every mouse sample in a held camera gesture.
		const layout = held && event.type === "pointermove" ? [] : relayout();
		const released = event.type === "pointerup";
		const answer = send([...playhead(), ...layout, shaped], { released, pressDoc });
		if (released) pressDoc = null;
		if (answer) lock(Boolean(answer.navigating), event);
		if (event.type === "pointerup" && canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
	};
	const onWheel = event => {
		if (!opened()) return;
		event.preventDefault();
		if (divert?.(event, viewEvent(event))) return;
		send([...playhead(), ...relayout(), viewEvent(event)]);
	};
	const onKey = event => {
		const shaped = viewEvent(event);
		if (!shaped) return;
		// FlyControls' Escape in the capture phase: a hold, or a lock pending or held, keeps the App's Escape from it
		if (navigation && shaped.type === "rawKeyDown" && shaped.code === "Escape") {
			const out = lockCall("escape");
			if (out.stop) event.stopPropagation();
			if (out.end) setHeld(false);
			if (out.exit && locked()) document.exitPointerLock();
		}
		if (divert?.(event, shaped)) return;
		if (pose()?.open() && shaped.type === "rawKeyDown" && shaped.code === "Escape") posePointer(shaped);
		const before = text(doc());
		send([...playhead(), shaped]);
		// Ctrl/Cmd+Z and Shift: the page's own history steps (App's key handler, domains/scene-undo.js), as on the JS
		// viewport; it holds entries the session's model of it does not (a Pose mode edit, a key), so the session's own
		// step is not shown in the stores; the page's step reaches the session as a settled commit (bind/panels.js).
		// A gizmo drag still held is the exception: the session settles it first, as object-gizmo.jsx did.
		const history = shaped.type === "rawKeyDown" && shaped.code === "KeyZ" && (shaped.modifiers & 6) !== 0 && pressDoc === null;
		// a key's edit (Delete, Ctrl+D): App's own key handler runs after this capture listener and may make the same
		// edit in the stores; once it has, the stores are shown the session's document (only what still differs)
		if (page && doc() && !history && text(doc()) !== before) setTimeout(() => {
			try { page.apply(doc().scene); } catch (error) { fail(error); }
		}, 0);
	};
	const onBlur = () => { send([{ type: "blur" }]); pressDoc = null; lock(false); };
	const onLockChange = () => { if (navigation) lockDid(lockCall("change")); };
	const onLockError = () => { if (navigation) lockCall("error"); };
	// a capture lost to a pending or held lock is not the end of the hold
	const onLostCapture = () => { if (navigation && held) lockDid(lockCall("lost")); };
	const onContextMenu = event => event.preventDefault();
	for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) canvas.addEventListener(type, onPointer);
	canvas.addEventListener("wheel", onWheel, { passive: false });
	canvas.addEventListener("contextmenu", onContextMenu);
	canvas.addEventListener("lostpointercapture", onLostCapture);
	// Window capture gets first refusal (a selected speed-graph cut owns Delete).
	document.addEventListener("keydown", onKey, { capture: true });
	document.addEventListener("keyup", onKey, { capture: true });
	globalThis.addEventListener("blur", onBlur);
	document.addEventListener("pointerlockchange", onLockChange);
	document.addEventListener("pointerlockerror", onLockError);

	return {
		setMode({ divert: next = null, navigation: on = true } = {}) {
			if (navigation && !on) { lockDid(lockCall("unmount")); setHeld(false); }
			navigation = on;
			divert = next;
		},
		/** The navigation lock's state: whether a hold is on and the canvas holds the lock. */
		lockState: () => ({ held, locked: locked(), navigation, diverted: Boolean(divert) }),
		remove() {
			setHeld(false);
			document.removeEventListener("pointerlockchange", onLockChange);
			for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) canvas.removeEventListener(type, onPointer);
			canvas.removeEventListener("wheel", onWheel);
			canvas.removeEventListener("contextmenu", onContextMenu);
			canvas.removeEventListener("lostpointercapture", onLostCapture);
			document.removeEventListener("pointerlockerror", onLockError);
			document.removeEventListener("keydown", onKey, { capture: true });
			document.removeEventListener("keyup", onKey, { capture: true });
			globalThis.removeEventListener("blur", onBlur);
			if (locked()) document.exitPointerLock?.();
		},
	};
}
