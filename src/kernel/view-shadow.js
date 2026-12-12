// The kernel viewport owns the working camera, selection, and gestures. The page adapter
// commits each gesture to the Studio stores once and shares the session with the panels.
import { loadViewWasm } from "./view-wasm.js";
import { playheadEvents, syncPlayback } from "./bind/playback.js";
import { resizeEvent, selectEvent } from "./view-events.js";
import { placeShotCamera } from "./bind/camera.js";
import { cameraOf } from "./view-camera.js";
import { kernelCanvas } from "./view-canvas.js";
import { pageReady, readChrome, readDoc, readSetup, readStart, readState } from "./view-page.js";
import { pageAdapter } from "./page-adapter.js";
import { installAll } from "./bind/index.js";
import { launchValues } from "./bind/launch.js";
import { bindViewInput } from "./view-input.js";
import { bindRuler } from "./view-ruler.js";
import { installPoseKernel } from "./pose-kernel.js";
import { assetFeeder } from "./sh-assets.js";
import { viewOutput } from "./view-output.js";
import { subscribeViewportTools, viewportTools } from "../viewport-tools.js";
import { readHighlightedMark, registerAnnotatedCapture } from "../context-chips.js";
import { annotatedView } from "./annotate-kernel.js";
import { installAnnotatePen } from "./annotate-pen.js";

let installs = 0;

/**
 * Installs the kernel viewport in `host` (App.jsx's element where the three.js canvas stood). `frameNow()` reads the
 * page's playhead; `select(id)` shows a hierarchy selection in the page (App's `selectHierarchy`; null: none);
 * `layout()` answers `{ planZoom }`. Answers the uninstall.
 */
export async function installKernelView({ host, appContext = null, onReady, frameNow = () => globalThis.__cozyclay?.tlFrame ?? 0, select = null, layout = () => ({}), recovery = () => null, view = `main-${++installs}` } = {}) {
	const kernel = await loadViewWasm();
	const painter = kernelCanvas({ kernel, view, host });
	const canvas = painter.canvas;
	let opened = false, last = null, inputs = 0, failed = null, moves = [], told = false, autoOpening = false;
	let unbind = null, laidOut = null, shims = null, stopped = false;
	const output = viewOutput({ kernel, view, painter, opened: () => opened, recovery });
	const { repaint } = output;
	// the stored files the document's objects show (models, cutout pictures): handed to the module as they arrive
	const files = assetFeeder(kernel.assets, () => repaint());
	const page = appContext ? pageAdapter(appContext) : null;
	const text = value => JSON.stringify(value ?? null);

	/** What the session answered: the canvas cursor, the selection and edits shown in the page, the pointer lock. */
	function answered(state, { released = false, pressDoc = null, fromPage = false } = {}) {
		const before = last;
		last = state;
		if (state.doc !== before?.doc) files.feed(state.doc?.scene);
		shims = null;
		canvas.style.cursor = state.cursor ?? "";
		if (!fromPage && select && before && text(before.selection) !== text(state.selection)) {
			try { select(state.selection[0] ?? null); } catch (error) { failed = String(error?.message ?? error); }
		}
		// a gesture's edit, shown in the page's stores as one entry when the gesture ends
		if (released && page && pressDoc !== null && pressDoc !== text(state.doc)) {
			try { page.apply(state.doc.scene); } catch (error) { failed = String(error?.message ?? error); console.warn("kernel view: the page did not take the viewport's edit", error); }
		}
		repaint();
	}
	function send(events, how = {}) {
		if (!opened || !events.length) return null;
		try {
			const reuseDoc = Boolean(last?.doc) && events.every(e => e.type === "frame");
			const answer = kernel.view("view.event", { view, events, cameraOnly: Boolean(last), reuseDoc });
			if (answer.sameDoc) answer.state.doc = last.doc;
			inputs += events.length;
			moves.push(...answer.moves);
			// Keep a bounded tail for the QA hook. Continuous navigation used to retain every matrix.
			if (moves.length > 4096) moves = moves.slice(-2048);
			const editor = answer.moves.at(-1);
			answered(answer.state ?? { ...last, cameras: { ...last.cameras, editor, active: editor }, cursor: answer.cursor }, how);
			if (Number.isFinite(answer.flySpeed)) appContext?.setFlySpeed?.(answer.flySpeed);
			if ("rulerPoints" in answer) ruler.points(answer.rulerPoints);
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
	// Synchronize transport before input and painting. Both paths see the same accepted frame.
	const call = (method, params) => kernel.view(method, { view, ...params });
	const playhead = () => {
		if (!opened) return [];
		try {
			const state = syncPlayback(last, appContext?.live?.state, call);
			if (state !== last) answered(state, { fromPage: true });
		} catch (error) { failed = String(error?.message ?? error); }
		return playheadEvents(last, frameNow());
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

	const ruler = bindRuler(host);
	let posing = null;
	const input = bindViewInput({
		view, kernel, canvas, opened: () => opened, pose: () => posing, doc: () => last?.doc,
		send, page, playhead, relayout, repaint, fail: error => { failed = String(error?.message ?? error); },
	});

	// opens on the page by itself once its project is up, unless a tool opened it first
	const autoOpen = async () => {
		if (opened || told || autoOpening || !pageReady()) return;
		autoOpening = true;
		try { const state = await readState(); if (!stopped && !told && !opened) hook.open(readSetup(), state, { auto: true }); }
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
	const tick = () => { void autoOpen(); send([...playhead(), ...relayout()]); output.show(); raf = globalThis.requestAnimationFrame?.(tick) ?? 0; };
	// A hidden web view may not receive a frame until the window is exposed.
	void autoOpen();
	raf = globalThis.requestAnimationFrame?.(tick) ?? 0;
	const resized = () => send(relayout());
	globalThis.addEventListener("resize", resized);
	// the viewport tools (viewport-tools.js): the session's ruler follows the page's measure toggle
	let tools = { ...viewportTools() };
	const toolsChanged = () => {
		const next = viewportTools();
		const events = Object.keys(next).filter(name => next[name] !== tools[name]).map(name => ({ type: "tool", name, on: Boolean(next[name]), pageLabel: name === "measure" }));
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
			const c = last.cameras, editor = cameraOf(c.editor), shot = cameraOf(c.shot, placeShotCamera);
			shims = { editor, shot, plan: cameraOf(c.plan), active: last.activeIs === "shot" ? shot : last.activeIs === "editor" ? editor : cameraOf(c.active) };
		}
		return shims;
	};
	const handlesOf = key => () => ((input.lockState().held ? hook.state() : last)?.[key] ?? []).map(h => ({ ...h }));
	Object.defineProperty(globalThis, "__cclayPropWorld", { configurable: true, get: () => hook.transforms()?.objects });
	globalThis.__gizmoHandles = handlesOf("handles");
	globalThis.__characterGizmoHandles = handlesOf("charHandles");
	globalThis.__gizmoPick = (x, y) => opened && kernel.view("view.pick", { view, x, y, gizmo: true });
	globalThis.__objectPick = (x, y) => (opened ? kernel.view("view.pick", { view, x, y }) : null);

	const hook = globalThis.__cozyclayKernelView = {
		/** Opens (or opens again) the session on what the page shows now; a state without cameras: the session makes them. */
		open(setup, state, { auto = false } = {}) {
			if (!auto) told = true;
			// the launch look first (figure.js): the session draws rig characters in it from the first frame
			try { kernel.view("view.launch", launchValues()); } catch (error) { console.warn("kernel view: the launch look did not reach the module", error); }
			const answer = kernel.view("view.open", { view, setup, state, ...readStart(layout()) });
			opened = true; failed = null; moves = []; laidOut = text(layoutNow());
			answered(answer.state);
			unbind ??= installAll({ view, appContext, page, repaint: hook.repaint, answered: state => answered(state, { fromPage: true }), call: async (method, params) => call(method, params) });
			if (appContext && !posing) {
				const unpose = installPoseKernel({ appContext, kernel, view, doc: d => hook.doc(d), repaint });
				posing = appContext.poseKernel;
				if (appContext.poseRequest) posing.mode(appContext.poseRequest);
				if (appContext.flySpeed !== 1) hook.flySpeed(appContext.flySpeed);
				const unbindRest = unbind;
				unbind = () => { unpose(); posing = null; unbindRest?.(); };
			}
			onReady?.();
			return answer.state;
		},
		/** A camera of the session (`editor`, `active`, `shot`, `plan`), as window.__cozyclay hands it out. */
		camera: name => cameras()?.[name] ?? null,
		flySpeed(speed) { if (opened && Number.isFinite(speed)) send([{ type: "flySpeed", speed }]); },
		select(id) {
			if (!opened || text(last?.selection) === text(id ? [id] : [])) return;
			send([selectEvent(id)]);
		},
		/** The session's state now (the oracle's state shape). */
		state: () => (opened ? kernel.view("view.state", { view }).state : null),
		/** The editor camera after each in-drag move since the last call (the oracle's `moves` of a step). */
		takeMoves: () => moves.splice(0),
		/** The draw at the playhead (the oracle's draw shape). */
		transforms: () => opened ? kernel.view("view.draw", { view, transforms: true }) : null,
		draw: () => (opened ? kernel.view("view.draw", { view }) : null),
		/** The page's stores changed outside the viewport: the session takes the document as it is now. */
		doc: doc => { if (!opened) return null; const state = kernel.view("view.doc", { view, doc }).state; answered(state); return state; },
		/** Paints the session now with the kernel's renderer; answers the paint's record (sign, size, report) or the failure. */
		paint: output.paint,
		/** Pose mode (App.jsx: ikMode, the active character, the playhead): { on, active, frame }. */
		pose: opts => posing?.mode(opts),
		/** Pose mode's controls on the kernel (pose-kernel.js; null before the session opened). */
		poseKernel: () => posing,
		/** Pose mode's state in the viewport module (null: closed). */
		poseState: ({ picks, skin } = {}) => (posing?.open() ? kernel.view("pose.state", { view, picks, skin }) : null),
		/** Resolves when no paint is in flight. */
		painted: output.painted,
		/** Draws the stage into its canvas again in this task, so a copy of the canvas taken now holds the picture (a WebGPU
		 * canvas keeps it for copies only in the task that drew it; view-canvas.js `presentNow`). Answers whether it drew. */
		presentNow: output.presentNow,
		// A WebGPU surface may be transparent when copied into a 2D context. Read the
		// offscreen pixels only on explicit capture, never on the interactive path.
		snapshot: output.snapshot,
		/** Asks for a paint after a mode moved a camera outside the session's own events (the cameras are read again). */
		repaint() { stale = true; repaint(); },
		/**
		 * A camera mode of the page (lane page-modes): `navigation` false turns the viewport's navigation lock off (a
		 * lock it holds is given back, as FlyControls' unmount did); `divert(event, shaped)` sees the canvas's pointer,
		 * wheel and the window's keys first, and an answer `{ navigating }` keeps the event from the session.
		 */
		setMode: input.setMode,
		lockState: input.lockState,
		info: () => ({ opened, inputs, frame: last?.frame ?? null, failed, mounted: "kernel", ...output.info() }),
		/** The stored files handed to the module, those that failed, and what the module holds and drew. */
		assets: () => ({ ...files.state(), module: kernel.assets?.report() ?? null }),
		kernel,
		/** The session's name in the module (measure-kernel.js asks the session's measures by it). */
		name: view,
	};
	return () => {
		stopped = true;
		files.close();
		input.remove();
		ruler.remove();
		globalThis.removeEventListener("resize", resized);
		stopTools();
		stopAnnotate();
		stopPen();
		if (raf) globalThis.cancelAnimationFrame?.(raf);
		unbind?.();
		output.remove();
		stopSettled?.();
		try { if (opened) kernel.view("view.close", { view }); } catch { /* the module went with the page */ }
		for (const name of ["__cclayPropWorld", "__gizmoHandles", "__characterGizmoHandles", "__objectPick", "__gizmoPick"]) delete globalThis[name];
		if (globalThis.__cozyclayKernelView === hook) delete globalThis.__cozyclayKernelView;
	};
}
