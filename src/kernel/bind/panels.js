// Bind slot "panels" (index.js, native/kernel/PORT-BIND.md). Owner: lane bind-panels.
// A panel's change after load (timeline, storyboard, settings, inspector, an action the agent ran in the page, the
// page's own undo and redo) reaches the viewport session as kernel transactions: each time the page's stores settle,
// the page's document and its hierarchy selection go to `view.commit` (cc-view page/slots/commits.rs), which writes
// the difference as patch ops on the session's own store and answers the session's state. A loaded document is the
// view's own (view-shadow.js takes it whole with view.doc). Several settles before the session answered go as one
// commit, as the scene kernel bridge tells several settled steps at once (scene-kernel.js schedule).
import { readDoc } from "../view-page.js";

/**
 * The hierarchy ids the page shows selected (the screen oracle's `selection`); null when the page shows no hierarchy
 * tree (the selection is then not read from the page and the session keeps its own).
 */
export const pageSelection = () => {
	const tree = globalThis.document?.querySelector?.("[role=tree]");
	if (!tree) return null;
	return [...tree.querySelectorAll("[role=treeitem][aria-selected=true]")].map(e => e.dataset.nodeId).sort();
};

/** One commit of what the page holds now; answers the session's answer ({ state, how, ops, revision, reason? }). */
export async function commitNow(ctx, kind = "commit") {
	const doc = await readDoc();
	const selection = pageSelection();
	return ctx.call("view.commit", selection ? { doc, kind, selection } : { doc, kind });
}

/** ctx = { call(method, params) -> Promise, view, appContext, page, repaint? } (index.js). Answers the uninstall. */
export function install(ctx) {
	const app = ctx?.appContext;
	if (!app?.onDocumentSettled || !ctx.call) return null;
	let kinds = [], chain = Promise.resolve(), stopped = false;
	const repaint = () => (ctx.repaint ? ctx.repaint() : globalThis.__cozyclayKernelView?.paint?.());
	const send = kind => {
		kinds.push(kind);
		chain = chain.then(() => {
			if (stopped || !kinds.length) return null;
			// one settled step alone is told as what it was; several at once are one change of the stores
			const told = kinds.length === 1 ? kinds[0] : "commit";
			kinds = [];
			return commitNow(ctx, told).then(answer => {
				if (answer?.state && ctx.answered) ctx.answered(answer.state);
				else if (answer && answer.how !== "none") void repaint();
				return answer;
			});
		}).catch(error => console.warn("kernel view: a panel's change did not reach the session", error));
	};
	// The object store publishes each inspector edit, but the history only
	// settles on Enter, blur or pointer release. Preview at most once per
	// display frame, with the active scene alone (no project serialization).
	let frame = null, previewed = false;
	const clearPreview = () => {
		if (frame !== null) globalThis.cancelAnimationFrame(frame);
		frame = null;
		previewed = false;
	};
	const finishPreview = () => {
		if (previewed) send("commit"); // Escape or a no-op gesture has no history entry.
		clearPreview();
	};
	const stopObjects = app.storeDomain?.("objects")?.documentStore.subscribe(() => {
		if (!app.composing()) return finishPreview();
		if (frame !== null || !globalThis.requestAnimationFrame) return;
		frame = globalThis.requestAnimationFrame(() => {
			frame = null;
			if (stopped || !app.composing()) return;
			const scene = ctx.page?.read().scene;
			if (!scene) return;
			previewed = true;
			const doc = { activeSceneId: scene.id, scene };
			ctx.call("view.doc", { doc, preview: true }).then(answer => {
				if (!stopped && previewed && answer?.state) ctx.answered?.(answer.state);
			}).catch(error => console.warn("kernel view: could not preview an object edit", error));
		});
	});
	const stopGesture = app.bus?.subscribe(event => {
		if (event.type === "gesture.ended" || event.type === "transaction.cancelled") finishPreview();
	});
	const stopSettled = app.onDocumentSettled(kind => {
		clearPreview();
		if (kind !== "load") send(kind);
	});
	// a tree row selected changes no document: the selection alone goes as a commit
	let observer = null;
	if (globalThis.MutationObserver && globalThis.document?.body) {
		observer = new MutationObserver(records => { if (records.some(r => r.target?.getAttribute?.("role") === "treeitem")) send("commit"); });
		observer.observe(globalThis.document.body, { subtree: true, attributes: true, attributeFilter: ["aria-selected"] });
	}
	return () => {
		stopped = true;
		clearPreview();
		stopObjects?.();
		stopGesture?.();
		stopSettled?.();
		observer?.disconnect();
	};
}
