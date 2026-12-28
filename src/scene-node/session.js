// One document and one undo history per editor. Runtime rigs, render targets
// and pending gestures never become part of a project snapshot.
import { ko, isKo } from "../locale.js";
import { createDocumentStore } from "../document-store.js";
import { shotAtFrame } from "../cuts.js";
import { playbackFrame, setPlaybackFrame } from "../motion/playback-frame-store.js";
import { paneView } from "./pane-view.js";
import { noteChange, noteEdit, noteRefused, noteUndo } from "./telemetry.js";
import { activeScene, addScene, duplicateScene, removeScene, renameScene } from "../scenes.js";

export function createSession(initial) {
	const store = createDocumentStore({ owned: { project: initial } });
	const read = () => store.read("project");
	const scene = () => activeScene(read().scenes, read().activeSceneId);
	let gesture = null, pressed = false;
	const toasts = new Set(), listeners = new Set();
	function subscribe(list, fn) {
		list.add(fn);
		return () => list.delete(fn);
	}
	/** `stays`: shown until an empty one takes its place, for a file that does not load. */
	function notify(message, { stays = false } = {}) {
		if (typeof message === "function") message = message(isKo, ko);
		for (const fn of toasts) fn(typeof message === "string" ? { uiMessage: message, stays } : message);
	}
	function begin(id, { cancel, pointer = false, batch = false } = {}) {
		finish();
		const txId = crypto.randomUUID();
		gesture = { txId, id, cancel, pointer, batch, before: read(), snapshots: batch ? [] : null,
			session: store.beginAction("project", { deferPublish: batch }) };
		return txId;
	}
	function finish(cancel = false, token = gesture?.txId) {
		if (!gesture || token !== gesture.txId) return false;
		const current = gesture;
		gesture = null;
		if (cancel) {
			current.session.cancel();
			current.cancel?.();
		} else current.session.commit(current.batch ? { historySnapshots: current.snapshots } : undefined);
		if (!cancel) noteEdit(current.before, read());
		return true;
	}
	function change(update) {
		noteChange();
		if (gesture) return gesture.session.update("project", update);
		const before = read(), { result } = store.recordAction("project", () => store.write("project", update));
		noteEdit(before, read());
		return result;
	}
	function edit(update) {
		change(doc => {
			const before = activeScene(doc.scenes, doc.activeSceneId);
			const next = update(before);
			return before === next ? doc : { ...doc, scenes: doc.scenes.map(row => row === before ? next : row) };
		});
	}
	function stage(update) {
		edit(row => ({ ...row, stage: { ...row.stage, ...update(row.stage) } }));
	}
	function beginBatch(id = "agent.control") {
		return begin(id, { batch: true });
	}
	function batchSnapshot(token = gesture?.txId) {
		if (!gesture?.batch || token !== gesture.txId) return null;
		return gesture.session.mark();
	}
	function batchRecord(token = gesture?.txId) {
		if (!gesture?.batch || token !== gesture.txId) return false;
		const mark = gesture.session.mark();
		if (gesture.snapshots.at(-1) !== mark) gesture.snapshots.push(mark);
		return true;
	}
	function batchRollback(mark, token = gesture?.txId) {
		if (!gesture?.batch || token !== gesture.txId) return false;
		gesture.session.rollback(mark);
		return true;
	}
	// Another scene opens at the frame and in the view it was left in.
	const leftViews = new Map();
	function select(scenes, id) {
		finish();
		if (!scenes.some(row => row.id === id)) return;
		if (id !== read().activeSceneId) {
			leftViews.set(read().activeSceneId, paneView(editor.view, playbackFrame()));
			setPlaybackFrame(leftViews.get(id)?.frame ?? 0);
		}
		change(doc => ({ ...doc, scenes, activeSceneId: id }));
	}
	const index = id => read().scenes.findIndex(row => row.id === id);
	const scenes = {
		selectSceneDocument: id => select(read().scenes, id),
		createSceneDocumentFromUi() {
			const rows = addScene(read().scenes);
			select(rows, rows.at(-1).id);
		},
		duplicateSceneDocumentFromUi(id) {
			const at = index(id);
			if (at < 0) return;
			const rows = duplicateScene(read().scenes, at);
			select(rows, rows[at + 1].id);
		},
		renameSceneDocumentFromUi: (id, name) => select(renameScene(read().scenes, index(id), name), read().activeSceneId),
		deleteSceneDocumentFromUi(id) {
			const at = index(id), rows = removeScene(read().scenes, at);
			if (rows.length < read().scenes.length) select(rows, rows[Math.min(at, rows.length - 1)].id);
		},
	};
	const domainKeys = { cast: "castDomain", motion: "poseDomain", shot: "shotsDomain" };
	function dispatch(id, args) {
		if (id === "run.begin") return { txId: begin(args.id) };
		if (id.startsWith("run.")) {
			if (!gesture || args.txId !== gesture.txId) throw new Error("The edit has already ended.");
			if (id === "run.update") return dispatch(gesture.id, args.args);
			if (id === "run.cancel" || id === "run.commit") return { changed: finish(id === "run.cancel", args.txId) };
		}
		const action = editor.actions[id];
		if (!action) throw new Error("Unsupported scene edit: " + id);
		return action(args);
	}
	function run(id, args = {}) {
		const failure = error => {
			if (error.name !== "AbortError") noteRefused(id, error.code);
			return { ok: false, message: error.message, code: error.code };
		};
		function done(value) {
			const receipt = { ok: true, affectedIds: [], ...value };
			for (const fn of listeners) fn(receipt);
			return receipt;
		}
		try {
			const result = dispatch(id, args);
			return result?.then ? result.then(done, failure) : done(result);
		} catch (error) { return failure(error); }
	}
	function perform(id, args) {
		const report = result => {
			if (!result.ok) notify(result.message);
			return result;
		};
		const result = run(id, args);
		return result?.then ? result.then(report) : report(result);
	}
	function history(redo, via) {
		finish();
		const before = read();
		const shotsNow = () => scene().shotDocument?.shots ?? [], at = playbackFrame(), under = shotAtFrame(shotsNow(), at);
		const done = redo ? store.redo() : store.undo();
		if (!redo) noteUndo(before, read(), via);
		// The camera goes back to what the shot says, also from a view flown by hand.
		if (editor.view?.manualCameraOverrideRef) editor.view.manualCameraOverrideRef.current = false;
		// The playhead stays on the shot it was on when the step moves that shot away from under it.
		const moved = shotsNow().find(row => row.id === under?.id);
		if (moved && (at < moved.startFrame || at > moved.endFrame)) {
			editor.view?.setTlFrame(Math.min(moved.endFrame, moved.startFrame + at - under.startFrame));
		}
		return done;
	}
	const editor = {
		leftViews, store, read, scene, edit, stage, change, begin, finish, beginBatch, batchSnapshot, batchRecord, batchRollback, notify, scenes, perform,
		get editing() { return pressed || !!gesture; },
		startPointer: () => { pressed = true; },
		beginPointer: () => { if (pressed && !gesture) begin(null, { pointer: true }); },
		finishPointer: cancel => { pressed = false; if (gesture?.pointer) finish(cancel); },
		undoScene: via => history(false, via), redoScene: () => history(true),
		subscribeToasts: listener => subscribe(toasts, listener),
		app: { notify, bus: { run, subscribe: callback => subscribe(listeners, callback) }, storeDomain: name => editor.view?.[domainKeys[name]] },
		// Inspector hooks need the cast of this render, before layout effects.
		forCast(cast) {
			return { ...editor.app, get shared() { return editor.view; },
				storeDomain: name => name === "cast" ? cast : editor.app.storeDomain(name) };
		},
		actions: {},
		bind(view, actions) {
			editor.view = editor.app.shared = view;
			editor.actions = actions;
		},
	};
	return editor;
}
