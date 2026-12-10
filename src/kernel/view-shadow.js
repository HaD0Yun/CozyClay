// The Studio viewport on the kernel: three.js is not mounted; the viewport is the
// Rust session (cc-view through WASM, crate cc-viewport) drawn by the kernel's renderer (cc-gpu on WebGPU) into the
// page's one viewport canvas (view-canvas.js), which takes the pointer. The session opens by itself once the page's
// project is up (view-page.js; it makes the cameras as the mounted scene made them), takes the canvas's pointer and
// wheel events, the window's keys and focus, the playhead and the layout (view-events.js, cc-view
// page/slots/input.rs), and answers its state: the canvas cursor, the selection the hierarchy panel shows (App's
// `select`), the edits its gestures make (shown in the page's stores as one composed edit, page-adapter.js, which the
// scene kernel's bridge takes as a patch), the QA hooks the screen tools read (the cameras of window.__cozyclay,
// __gizmoHandles, __characterGizmoHandles, __objectPick) and window.__cozyclayKernelView. The page's bind slots
// (./bind/index.js installAll) are installed once the session is open.
import { loadViewWasm } from "./view-wasm.js";
import { frameEvent, resizeEvent, selectEvent, viewEvent } from "./view-events.js";
import { kernelCanvas } from "./view-canvas.js";
import { pageReady, readChrome, readDoc, readSetup, readStart, readState } from "./view-page.js";
import { pageAdapter } from "./page-adapter.js";
import { installAll } from "./bind/index.js";
import { launchValues } from "./bind/launch.js";
import { navLock } from "./bind/camera.js";
import { installPoseKernel } from "./pose-kernel.js";
import { assetFeeder } from "./sh-assets.js";
import { gpuLost } from "./stage-kernel.js";
import { subscribeViewportTools, viewportTools } from "../viewport-tools.js";
import { readHighlightedMark, registerAnnotatedCapture } from "../context-chips.js";
import { annotatedView } from "./annotate-kernel.js";
import { installAnnotatePen } from "./annotate-pen.js";
import { inApp } from "./app-host.js";
import { nativeStage, seeThrough, showStage } from "./app-stage.js";

let installs = 0;

/** The scene graph a reader of `editorCam.parent` walks: none is mounted, so it holds nothing. */
const NO_SCENE = Object.freeze({ isScene: true, background: null, fog: null, children: [], updateMatrixWorld() {}, traverse() {} });

/** A camera of the session's state (the oracle's camera shape) as the fields a three.js camera reader takes. */
function cameraOf(c) {
	if (!c) return null;
	const v = c.viewOffset;
	return {
		isCamera: true, type: c.type, parent: NO_SCENE,
		position: { toArray: () => c.position.slice() }, quaternion: { toArray: () => c.quaternion.slice() }, up: { toArray: () => c.up.slice() },
		matrixWorld: { elements: c.world.map(n => n ?? NaN) }, projectionMatrix: { elements: c.projection.map(n => n ?? NaN) },
		fov: c.fov ?? undefined, aspect: c.aspect ?? undefined, near: c.near, far: c.far, zoom: c.zoom,
		left: c.left ?? undefined, right: c.right ?? undefined, top: c.top ?? undefined, bottom: c.bottom ?? undefined,
		view: v ? { enabled: true, ...v } : null,
	};
}

/**
 * Installs the kernel viewport in `host` (App.jsx's element where the three.js canvas stood). `frameNow()` reads the
 * page's playhead; `select(id)` shows a hierarchy selection in the page (App's `selectHierarchy`; null: none);
 * `layout()` answers `{ planZoom }`. Answers the uninstall.
 */
export async function installKernelView({ host, appContext = null, frameNow = () => globalThis.__cozyclay?.tlFrame ?? 0, select = null, layout = () => ({}), recovery = () => null, view = `main-${++installs}` } = {}) {
	const kernel = await loadViewWasm();
	const painter = kernelCanvas({ kernel, view, host });
	const canvas = painter.canvas;
	let opened = false, frame = null, last = null, inputs = 0, failed = null, moves = [], told = false, autoOpening = false;
	let gpu = null, gpuFailed = null, unbind = null, laidOut = null, shims = null, pressDoc = null, held = false, at = null;
	if (globalThis.navigator?.gpu) {
		try { gpu = await kernel.startGpu(); }
		catch (error) { gpuFailed = String(error?.message ?? error); console.warn("kernel view: the WebGPU device did not start; the viewport is not drawn", error); }
	} else gpuFailed = "this page has no WebGPU (navigator.gpu)";
	// inside the app with its native stage on (app-stage.js), the app draws the session under the page: the canvas stays
	// clear, the page around it lets the stage show through, and a repaint tells the app where the stage lies
	const native = inApp() ? await nativeStage() : false;
	const undoSeeThrough = native ? seeThrough(canvas) : null;
	const repaint = native ? () => { if (opened) showStage(view); } : () => { if (opened && gpu) void painter.request(); };
	// A device the browser took away (stage.rs, web.rs `gpu_lost`): the page's notice says paused (`recovery()`,
	// gl-context-recovery.jsx) and a new device is opened, once a second until one opens; then the session is drawn again.
	let lostNow = false, reopening = false;
	const reopen = async () => {
		if (reopening || !(lostNow || (gpu && gpuLost()))) return;
		reopening = true;
		if (!lostNow) { lostNow = true; recovery()?.lost(); }
		try {
			gpu = await kernel.startGpu();
			lostNow = false;
			gpuFailed = null;
			recovery()?.restored();
			repaint();
		} catch (error) {
			gpuFailed = String(error?.message ?? error);
		} finally {
			reopening = false;
		}
	};
	const watchGpu = globalThis.navigator?.gpu ? setInterval(() => { void reopen(); }, 1000) : null;
	// the stored files the document's objects show (models, cutout pictures): handed to the module as they arrive
	const files = assetFeeder(kernel.assets, () => repaint());
	const page = appContext ? pageAdapter(appContext) : null;
	const text = value => JSON.stringify(value ?? null);

	/** What the session answered: the canvas cursor, the selection and edits shown in the page, the pointer lock. */
	function answered(state, { released = false } = {}) {
		const before = last;
		last = state;
		files.feed(state.doc?.scene);
		shims = null;
		canvas.style.cursor = state.cursor ?? "";
		if (select && before && text(before.selection) !== text(state.selection)) {
			try { select(state.selection[0] ?? null); } catch (error) { failed = String(error?.message ?? error); }
		}
		// a gesture's edit, shown in the page's stores as one entry when the gesture ends
		if (released && page && pressDoc !== null && pressDoc !== text(state.doc)) {
			try { page.apply(state.doc.scene); } catch (error) { failed = String(error?.message ?? error); console.warn("kernel view: the page did not take the viewport's edit", error); }
		}
		if (released) pressDoc = null;
		repaint();
	}
	function send(events, how = {}) {
		if (!opened || !events.length) return null;
		try {
			const answer = kernel.view("view.event", { view, events });
			inputs += events.length;
			moves.push(...answer.moves);
			answered(answer.state, how);
			// the gesture starts the session's FlyControls announced (cc-view nav_signal.rs): one coarse signal each, for
			// the first-open tour (studio-tour.jsx), as nav-signal.js dispatched it
			for (const signal of answer.nav ?? []) globalThis.dispatchEvent?.(new CustomEvent("cozyclay:nav", { detail: { kind: signal.kind, key: signal.key ?? null } }));
			return answer;
		} catch (error) {
			failed = String(error?.message ?? error);
			console.warn("kernel view: an input did not reach the session", error);
			return null;
		}
	}
	// the playhead first: an event is made at the frame the page shows
	const playhead = () => {
		const now = frameNow();
		if (!opened || now === frame || !Number.isFinite(now)) return [];
		frame = now;
		return [frameEvent(now)];
	};
	// the layout: the session's rectangles follow the page's (a window or a pane resized)
	const layoutNow = () => ({ setup: readSetup(), chrome: readChrome() });
	const relayout = () => {
		if (!opened) return [];
		painter.fit();
		const now = layoutNow(), key = text(now);
		if (key === laidOut) return [];
		laidOut = key;
		return [resizeEvent(now.setup, now.chrome)];
	};

	// FlyControls asks for the pointer lock during a held navigation: the cursor stands still and the moves come as
	// movementX/Y, added to where the pointer was. When and how often it asks, and what a lock change or a lost capture
	// does to the hold, is the kernel's (cc-view camera/nav_lock.rs through bind/camera.js `navLock`); a refusal leaves
	// the moves on their client positions. A mode that turns the navigation off (Sculpt's turntable, a rail take: the
	// page's FlyControls were not mounted then) leaves the lock to itself; a mode may take the canvas's input
	// (`setMode({ divert })`: an answer `{ navigating }` means it took the event, and the lock follows that hold).
	const locked = () => document.pointerLockElement === canvas;
	let navigation = true, divert = null;
	const lockId = view;
	const lockCall = (call, extra = {}) => { try { return navLock(call, { id: lockId, held, locked: locked(), ...extra }) ?? {}; } catch (error) { failed = String(error?.message ?? error); return {}; } };
	const requestLock = () => {
		try { const r = canvas.requestPointerLock?.(); r?.catch?.(() => lockCall("refused")); } catch { lockCall("refused"); }
	};
	const lockDid = out => {
		if (out.request) requestLock();
		if (out.exit && locked()) document.exitPointerLock();
		if (out.end && held) { held = false; send([{ type: "blur" }]); }
	};
	const lock = (navigating, event) => {
		if (!navigation) { held = navigating; return; }
		const before = held;
		held = navigating;
		if (navigating && !before) lockDid(lockCall("press", { pointerType: event?.pointerType || "mouse" }));
		else if (navigating && event?.type === "pointermove") lockDid(lockCall("move", { pointerType: event.pointerType || "mouse" }));
		else if (!navigating && before) lockDid(lockCall("end", { held: true }));
	};
	// Pose mode's handles (crate cc-viewport pose.rs through pose-kernel.js): true when they took the event
	let posing = null, poseHeld = false;
	const posePointer = shaped => {
		let answer;
		try { answer = kernel.view("pose.event", { view, events: [shaped] }); }
		catch (error) { failed = String(error?.message ?? error); return false; }
		if (answer.focus !== undefined) globalThis.__cozyclayPoseFocus = answer.focus;
		if (answer.finished) {
			try { posing.finishDrag(answer.finished.solves, answer.pose?.targets ?? null); }
			catch (error) { failed = String(error?.message ?? error); console.warn("kernel view: the pose edit did not reach the kernel", error); globalThis.__cozyclay?.notify?.(error.message); }
		}
		const taken = answer.consumed || poseHeld || answer.held;
		poseHeld = answer.held;
		if (answer.solves?.length || answer.focus !== undefined || answer.finished) repaint();
		// a move the handles did not take still reaches the view (hover, the cursor)
		return shaped.type === "mouseMoved" ? taken && answer.held : taken;
	};
	const onPointer = event => {
		if (!opened) return;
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
		if (posing?.open() && posePointer(shaped)) {
			if (event.type === "pointerdown") { try { canvas.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ } }
			if (event.type === "pointerup" && canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
			return;
		}
		if (event.type === "pointerdown") {
			pressDoc ??= text(last?.doc);
			try { canvas.setPointerCapture(event.pointerId); } catch { /* the pointer is gone */ }
		}
		const answer = send([...playhead(), ...relayout(), shaped], { released: event.type === "pointerup" });
		if (answer) lock(Boolean(answer.navigating), event);
		if (event.type === "pointerup" && canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
	};
	const onWheel = event => {
		if (!opened) return;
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
			if (out.end) held = false;
			if (out.exit && locked()) document.exitPointerLock();
		}
		if (divert?.(event, shaped)) return;
		if (posing?.open() && shaped.type === "rawKeyDown" && shaped.code === "Escape") posePointer(shaped);
		const before = text(last?.doc);
		send([...playhead(), shaped]);
		// Ctrl/Cmd+Z and Shift: the page's own history steps (App's key handler, domains/scene-undo.js), as on the JS
		// viewport; it holds entries the session's model of it does not (a Pose mode edit, a key), so the session's own
		// step is not shown in the stores; the page's step reaches the session as a settled commit (bind/panels.js).
		// A gizmo drag still held is the exception: the session settles it first, as object-gizmo.jsx did.
		const history = shaped.type === "rawKeyDown" && shaped.code === "KeyZ" && (shaped.modifiers & 6) !== 0 && pressDoc === null;
		// a key's edit (Delete, Ctrl+D): App's own key handler runs after this capture listener and may make the same
		// edit in the stores; once it has, the stores are shown the session's document (only what still differs)
		if (page && last && !history && text(last.doc) !== before) setTimeout(() => {
			try { page.apply(last.doc.scene); } catch (error) { failed = String(error?.message ?? error); }
		}, 0);
	};
	const onBlur = () => { send([{ type: "blur" }]); lock(false); };
	const onLockChange = () => { if (navigation) lockDid(lockCall("change")); };
	const onLockError = () => { if (navigation) lockCall("error"); };
	// a capture lost to a pending or held lock is not the end of the hold
	const onLostCapture = () => { if (navigation && held) lockDid(lockCall("lost")); };
	const onContextMenu = event => event.preventDefault();
	for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) canvas.addEventListener(type, onPointer);
	canvas.addEventListener("wheel", onWheel, { passive: false });
	canvas.addEventListener("contextmenu", onContextMenu);
	canvas.addEventListener("lostpointercapture", onLostCapture);
	globalThis.addEventListener("keydown", onKey, { capture: true });
	globalThis.addEventListener("keyup", onKey, { capture: true });
	globalThis.addEventListener("blur", onBlur);
	document.addEventListener("pointerlockchange", onLockChange);
	document.addEventListener("pointerlockerror", onLockError);

	// opens on the page by itself once its project is up, unless a tool opened it first
	const autoOpen = async () => {
		if (opened || told || autoOpening || !pageReady()) return;
		autoOpening = true;
		try { const state = await readState(); if (!told && !opened) hook.open(readSetup(), state, { auto: true }); }
		catch (error) { failed = String(error?.message ?? error); }
		finally { autoOpening = false; }
	};
	// a document the page loaded (another project, a file opened): the session takes the document as the page holds
	// it now (a panel's commit after load is the panels' slot, view.commit)
	let reading = null;
	const stopSettled = appContext?.onDocumentSettled?.(kind => {
		if (kind !== "load" || !opened || !pageReady()) return;
		reading = (reading ?? Promise.resolve()).then(() => readDoc()).then(doc => { hook.doc(doc); }, error => { failed = String(error?.message ?? error); }).finally(() => { reading = null; });
	}) ?? null;
	let raf = 0;
	const tick = () => { void autoOpen(); send([...playhead(), ...relayout()]); if (native && opened) showStage(view); raf = globalThis.requestAnimationFrame?.(tick) ?? 0; };
	raf = globalThis.requestAnimationFrame?.(tick) ?? 0;
	const resized = () => send(relayout());
	globalThis.addEventListener("resize", resized);
	// the viewport tools (viewport-tools.js): the session's ruler follows the page's measure toggle
	let tools = { ...viewportTools() };
	const toolsChanged = () => {
		const next = viewportTools();
		const events = Object.keys(next).filter(name => next[name] !== tools[name]).map(name => ({ type: "tool", name, on: Boolean(next[name]) }));
		tools = { ...next };
		if (events.length) send(events);
	};
	const stopTools = subscribeViewportTools(toolsChanged);
	// the annotated picture Send attaches with marks (context-chips.js): the view as painted, marks and numbers drawn by
	// the module (annotate-kernel.js)
	const stopAnnotate = registerAnnotatedCapture(list => { hook.presentNow(); return annotatedView({ kernel, canvas, painted: painter.info().last, camera: cameras()?.active, marks: list, highlighted: readHighlightedMark() }); });
	// the pen on the stage and the marks it draws (annotate-pen.js)
	const stopPen = installAnnotatePen({ call: (method, params) => kernel.view(method, { view, ...params }), canvas, repaint: () => repaint(), opened: () => opened });

	// a mode moved a camera outside the session's events (bind/camera.js mode calls): the state is read again when asked
	let stale = false;
	const cameras = () => {
		if (stale && opened) { stale = false; try { last = kernel.view("view.state", { view }).state; shims = null; } catch (error) { failed = String(error?.message ?? error); } }
		if (!last) return null;
		if (!shims) {
			const c = last.cameras, editor = cameraOf(c.editor), shot = cameraOf(c.shot);
			shims = { editor, shot, plan: cameraOf(c.plan), active: last.activeIs === "shot" ? shot : last.activeIs === "editor" ? editor : cameraOf(c.active) };
		}
		return shims;
	};
	const handlesOf = key => () => (last?.[key] ?? []).map(h => ({ ...h }));
	globalThis.__gizmoHandles = handlesOf("handles");
	globalThis.__characterGizmoHandles = handlesOf("charHandles");
	globalThis.__objectPick = (x, y) => (opened ? kernel.view("view.pick", { view, x, y }) : null);

	const hook = globalThis.__cozyclayKernelView = {
		/** Opens (or opens again) the session on what the page shows now; a state without cameras: the session makes them. */
		open(setup, state, { auto = false } = {}) {
			if (!auto) told = true;
			// the launch look first (figure.js): the session draws rig characters in it from the first frame
			try { kernel.view("view.launch", launchValues()); } catch (error) { console.warn("kernel view: the launch look did not reach the module", error); }
			const answer = kernel.view("view.open", { view, setup, state, ...readStart(layout()) });
			opened = true; frame = state?.frame ?? frameNow(); failed = null; moves = []; laidOut = text(layoutNow());
			answered(answer.state);
			unbind ??= installAll({ view, appContext, call: async (method, params = {}) => kernel.view(method, { view, ...params }) });
			if (appContext && !posing) {
				const unpose = installPoseKernel({ appContext, kernel, view, doc: d => hook.doc(d), repaint });
				posing = appContext.poseKernel;
				const unbindRest = unbind;
				unbind = () => { unpose(); posing = null; unbindRest?.(); };
			}
			return answer.state;
		},
		/** A camera of the session (`editor`, `active`, `shot`, `plan`), as window.__cozyclay hands it out. */
		camera: name => cameras()?.[name] ?? null,
		/** The hierarchy panel selected `id`: the session selects it too (nothing when it holds that selection). */
		select(id) {
			if (!opened || text(last?.selection) === text(id ? [id] : [])) return;
			send([selectEvent(id)]);
		},
		/** The session's state now (the oracle's state shape). */
		state: () => (opened ? kernel.view("view.state", { view }).state : null),
		/** The editor camera after each in-drag move since the last call (the oracle's `moves` of a step). */
		takeMoves: () => moves.splice(0),
		/** The draw at the playhead (the oracle's draw shape). */
		draw: () => (opened ? kernel.view("view.draw", { view }) : null),
		/** The page's stores changed outside the viewport: the session takes the document as it is now. */
		doc: doc => { if (!opened) return null; const state = kernel.view("view.doc", { view, doc }).state; answered(state); return state; },
		/** Paints the session now with the kernel's renderer; answers the paint's record (sign, size, report) or the failure. */
		paint: async () => (native ? { last: null, failed: null, paints: 0, native: true } : gpu && opened ? painter.paintNow() : { last: null, failed: gpuFailed ?? "the session is not open", paints: 0 }),
		/** Pose mode (App.jsx: ikMode, the active character, the playhead): { on, active, frame }. */
		pose: opts => posing?.mode(opts),
		/** Pose mode's controls on the kernel (pose-kernel.js; null before the session opened). */
		poseKernel: () => posing,
		/** Pose mode's state in the viewport module (null: closed). */
		poseState: () => (posing?.open() ? kernel.view("pose.state", { view }) : null),
		/** Resolves when no paint is in flight. */
		painted: () => painter.idle(),
		/** Draws the stage into its canvas again in this task, so a copy of the canvas taken now holds the picture (a WebGPU
		 * canvas keeps it for copies only in the task that drew it; view-canvas.js `presentNow`). Answers whether it drew. */
		presentNow: () => (!native && gpu && opened ? painter.presentNow() : false),
		/** Asks for a paint after a mode moved a camera outside the session's own events (the cameras are read again). */
		repaint() { stale = true; repaint(); },
		/**
		 * A camera mode of the page (lane page-modes): `navigation` false turns the viewport's navigation lock off (a
		 * lock it holds is given back, as FlyControls' unmount did); `divert(event, shaped)` sees the canvas's pointer,
		 * wheel and the window's keys first, and an answer `{ navigating }` keeps the event from the session.
		 */
		setMode({ divert: next = null, navigation: on = true } = {}) {
			if (navigation && !on) { lockDid(lockCall("unmount")); held = false; }
			navigation = on;
			divert = next;
		},
		/** The navigation lock's state: whether a hold is on and the canvas holds the lock. */
		lockState: () => ({ held, locked: locked(), navigation, diverted: Boolean(divert) }),
		info: () => ({ opened, inputs, frame, failed, gpu, gpuFailed, canvas: painter.info(), mounted: "kernel", ...(native ? { stage: "native" } : {}) }),
		/** The stored files handed to the module, those that failed, and what the module holds and drew. */
		assets: () => ({ ...files.state(), module: kernel.assets?.report() ?? null }),
		kernel,
		/** The session's name in the module (measure-kernel.js asks the session's measures by it). */
		name: view,
	};
	return () => {
		for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) canvas.removeEventListener(type, onPointer);
		canvas.removeEventListener("wheel", onWheel);
		canvas.removeEventListener("contextmenu", onContextMenu);
		canvas.removeEventListener("lostpointercapture", onLostCapture);
		document.removeEventListener("pointerlockerror", onLockError);
		globalThis.removeEventListener("keydown", onKey, { capture: true });
		globalThis.removeEventListener("keyup", onKey, { capture: true });
		globalThis.removeEventListener("blur", onBlur);
		globalThis.removeEventListener("resize", resized);
		stopTools();
		stopAnnotate();
		stopPen();
		document.removeEventListener("pointerlockchange", onLockChange);
		if (raf) globalThis.cancelAnimationFrame?.(raf);
		if (watchGpu) clearInterval(watchGpu);
		unbind?.();
		painter.remove();
		if (native) { showStage(view, null); undoSeeThrough(); }
		stopSettled?.();
		try { if (opened) kernel.view("view.close", { view }); } catch { /* the module went with the page */ }
		for (const name of ["__gizmoHandles", "__characterGizmoHandles", "__objectPick"]) delete globalThis[name];
		if (globalThis.__cozyclayKernelView === hook) delete globalThis.__cozyclayKernelView;
	};
}
