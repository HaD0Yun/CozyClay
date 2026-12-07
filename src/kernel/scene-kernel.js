// A box project's scene truth lives in the scene kernel (native/kernel/CONTRACT.md 2): this module joins the page's
// document stores to it. The Studio UI stays as it is; its stores become a view and an editor of the kernel's document.
//
//   owner     no sidecar session: the WASM kernel in this page owns the document. Every edit the stores commit is
//             sent to it as one patch (by record and field: kernel-doc.js sceneOps), the page shows the kernel's
//             answer, and the UI's undo and redo are the kernel's. Its journal is kept in this browser's storage
//             beside the scenes, so a reload continues the same history and named checkpoints.
//   follower  an agent sidecar's native session owns it (kernel-link.js): the page applies the owner's deltas to its
//             stores, sends its own edits as patches made on the revision it shows, and asks the owner to undo and
//             redo. A refused patch is put back from the owner's document.
//
// `page` is the adapter App.jsx gives (pageAdapter below): read the page's document, show a kernel scene in the
// stores, say whether a store transaction is open, tell the user. Nothing here knows a panel.
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";
import { activeScene, applyDelta, sceneDifferences, sceneOps } from "./kernel-doc.js";

export const JOURNAL_KEY_PREFIX = "cozyclay.kernel.v1:";
/** Journal text kept per scene in the browser's storage, characters; past it the history starts again from now. */
export const JOURNAL_LIMIT = 2_000_000;
/** Shot-document and stage fields the Studio mirrors from other records, left out of the page-kernel comparison. */
export const MIRRORED = Object.freeze({ shotDocument: ["waypoints"] });

const readLines = (storage, key) => {
	try { const value = JSON.parse(storage?.getItem(JOURNAL_KEY_PREFIX + key) ?? "null"); return Array.isArray(value?.lines) ? value.lines : []; }
	catch { return []; }
};
const writeLines = (storage, key, lines) => {
	try { storage?.setItem(JOURNAL_KEY_PREFIX + key, JSON.stringify({ lines })); return true; } catch { return false; }
};

/**
 * The bridge for one page. `kernel` is the WASM surface ({ call }) or null to load it; `link` the follower transport
 * (kernel-link.js) or null. Answers the controls App and the QA hook use.
 */
export function createSceneKernel({ page, kernel = null, storage = globalThis.localStorage, link = null, session = "page" }) {
	let wasm = kernel, mode = "off", revision = 0, kdoc = null, key = null, lines = [];
	let pending = null, showLater = false, closed = false, syncing = false, again = false;
	const listeners = new Set(), timing = [];
	const changed = () => { for (const listener of listeners) try { listener(); } catch { /* a view never fails the kernel */ } };
	const call = (method, params = {}) => kernelResult(wasm.call({ method, session, params }));

	// ---- the journal this page keeps (owner mode) ----
	function keepJournal() {
		if (mode !== "owner") return;
		const fresh = call("journal").lines;
		if (!fresh.length) return;
		lines.push(...fresh);
		const size = lines.reduce((n, line) => n + line.length + 3, 0);
		if (size > JOURNAL_LIMIT || !writeLines(storage, key, lines)) {
			// too long for the browser's storage: the history starts again at the document as it is now
			const document = call("doc").document;
			call("close");
			lines = [];
			call("open", { document, pageJournal: true, lines: [] });
			revision = call("revision").revision;
			lines.push(...call("journal").lines);
			writeLines(storage, key, lines);
		}
	}

	// ---- showing the kernel's document in the page ----
	function show() {
		if (page.composing()) { showLater = true; return; }
		showLater = false;
		const scene = activeScene(kdoc);
		if (sceneDifferences(page.read().scene, scene, { ignoreStage: [] }).some(row => !row.path.startsWith("shotDocument.waypoints"))) page.apply(scene, kdoc);
		page.carry(scene?.stage?.kernel ?? null);
		changed();
	}

	// ---- owner mode: the WASM kernel in this page ----
	async function own(document = null, journalLines = null) {
		wasm ??= await loadKernelWasm();
		const now = page.read();
		key = now.key;
		lines = journalLines ?? readLines(storage, key);
		let opened;
		try { opened = call("open", { document: document ?? now.document, pageJournal: true, lines }); }
		catch (error) {
			// a journal this build cannot continue: start again from the page's document
			console.warn("scene kernel: the kept history did not open; it starts again from the page", error);
			lines = [];
			opened = call("open", { document: document ?? now.document, pageJournal: true, lines });
		}
		mode = "owner"; revision = opened.revision;
		if (opened.continued === false) lines = [];
		kdoc = call("doc").document;
		keepJournal();
		// the page's scene was saved after the journal (an older build, a file opened): the page's records go in as one edit
		if (!document) syncNow();
		else show();
		page.carry(activeScene(kdoc)?.stage?.kernel ?? null);
		changed();
		return opened;
	}

	function pageOps() {
		const now = page.read(), scene = activeScene(kdoc);
		return { now, ops: sceneOps(now.scene, scene, { pageName: now.name, kernelName: kdoc?.name }) };
	}

	function syncNow() {
		if (closed || mode === "off" || page.composing()) return;
		if (showLater) return show();
		const { now, ops } = pageOps();
		if (now.key !== key) { reopen(); return; }
		if (!ops.length) return;
		if (mode === "follower") return sendPatch(ops);
		let answer;
		try { answer = call("patch", { ops, base: revision }); }
		catch (error) {
			// refused (a value the Studio would drop, a pin too close to the one before): the page shows the kernel's document again
			page.notify(error.message);
			show();
			return;
		}
		kdoc = applyDelta(kdoc, answer.delta, revision); revision = answer.revision;
		keepJournal();
		show();
	}

	function schedule() {
		if (syncing) { again = true; return; }
		syncing = true;
		queueMicrotask(() => {
			const started = globalThis.performance?.now?.() ?? 0;
			try { syncNow(); timing.push((globalThis.performance?.now?.() ?? 0) - started); if (timing.length > 64) timing.shift(); } catch (error) { console.warn("scene kernel: an edit did not reach the kernel", error); }
			finally { syncing = false; if (again) { again = false; schedule(); } }
		});
	}

	function reopen() {
		if (mode === "follower") return; // the owner says which document this page shows
		call("close");
		own().catch(error => console.warn("scene kernel: the scene did not open", error));
	}

	// ---- follower mode: a sidecar's native session owns the document ----
	function sendPatch(ops) {
		if (pending) { again = true; return; }
		const base = revision;
		pending = link.request("patch", { ops, base }).then(answer => {
			if (answer.revision > revision) { kdoc = applyDelta(kdoc, answer.delta, base); revision = answer.revision; }
		}, error => {
			page.notify(error.message);
			return catchUp();
		}).finally(() => { pending = null; show(); if (again) { again = false; schedule(); } });
	}

	async function catchUp() {
		const delta = await link.request("delta", { since: revision });
		try { kdoc = applyDelta(kdoc, delta, revision); }
		catch { kdoc = (await link.request("doc", {})).document; }
		revision = delta.to ?? revision;
	}

	/** A sidecar's session owns the document now: the page follows it from `revision` on (its whole document first). */
	async function follow({ document, revision: at }) {
		if (mode === "owner") { keepJournal(); try { call("close"); } catch { /* nothing open */ } }
		mode = "follower"; kdoc = document; revision = at; key = page.read().key;
		show();
		return { following: true, revision };
	}

	/** The owner's delta, pushed. A gap is filled by asking for the delta since the page's revision. */
	async function receive(delta) {
		if (mode !== "follower") return { applied: false, reason: "this page owns its document" };
		if (delta.to !== undefined && delta.to <= revision && !delta.document) return { applied: false, revision };
		try { kdoc = applyDelta(kdoc, delta, revision); revision = delta.to ?? revision; }
		catch { await catchUp(); }
		show();
		return { applied: true, revision };
	}

	/** The sidecar's session ended: the page owns the document again, from the owner's last document and history. */
	async function release({ document = null, lines: handed = null } = {}) {
		if (mode !== "follower") return { owner: mode === "owner" };
		mode = "off";
		await own(document ?? kdoc, handed ?? []);
		return { owner: true, revision };
	}

	// ---- history: the UI's undo and redo, and named checkpoints ----
	async function step(action) {
		if (page.composing()) return { ok: false, status: "busy" };
		const before = revision;
		let answer;
		try { answer = mode === "follower" ? await link.request("tx", { action }) : call("tx", { action }); }
		catch (error) { return { ok: error.code === "NOT_FOUND" ? true : false, status: error.code === "NOT_FOUND" ? "noop" : "refused", message: error.message }; }
		if (mode === "follower") await catchUp();
		else {
			try { kdoc = applyDelta(kdoc, call("delta", { since: before }), before); }
			catch { kdoc = call("doc").document; }
			revision = answer.revision;
			keepJournal();
		}
		show();
		return { ok: true, status: action === "undo" ? "undone" : action === "redo" ? "applied" : "completed", ...answer };
	}

	const controls = {
		get mode() { return mode; },
		get revision() { return revision; },
		get session() { return session; },
		/** The kernel's document as this page holds it now. */
		document: () => kdoc,
		/** Where the page's stores and the kernel's document differ now ([] when they show the same scene). */
		differences: () => kdoc ? sceneDifferences(page.read().scene, activeScene(kdoc), { ignoreStage: [] }).filter(row => !row.path.startsWith("shotDocument.waypoints")) : [{ path: "kernel", page: "open", kernel: null }],
		/** A Session API call on this page's session (owner mode). */
		call: (method, params) => call(method, params),
		/** The measurement surface, also before a session is open (kernel-probe.js). */
		surface: () => wasm,
		undo: () => step("undo"), redo: () => step("redo"),
		list:() => mode === "follower" ? link.request("tx", { action: "list" }) : call("tx", { action: "list" }),
		journalLines: () => [...lines],
		/** How long the last syncs after a settled edit took in this page, milliseconds (newest last, up to 64). */
		syncTimes: () => [...timing],
		settled: schedule,
		own, follow, receive, release,
		/** kernel_attach (kernel-link.js): the named sidecar session owns the document from `revision` on. */
		attach: ({ session: owner, revision: at, document }) => { if (link) link.session = owner; return follow({ document, revision: at }); },
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); },
		close() { closed = true; if (mode === "owner") { try { keepJournal(); call("close"); } catch { /* the module went with the page */ } } mode = "off"; },
	};
	// a named checkpoint and a rollback to one (the tx call carries the name)
	controls.rollback = async name => {
		if (page.composing()) return { ok: false, status: "busy" };
		const before = revision;
		const answer = mode === "follower" ? await link.request("tx", { action: "rollback", name }) : call("tx", { action: "rollback", name });
		if (mode === "follower") await catchUp();
		else { kdoc = applyDelta(kdoc, call("delta", { since: before }), before); revision = answer.revision; keepJournal(); }
		show();
		return answer;
	};
	controls.checkpoint = async name => {
		const made = mode === "follower" ? await link.request("tx", { action: "checkpoint", name }) : call("tx", { action: "checkpoint", ...(name ? { name } : {}) });
		keepJournal();
		return made;
	};
	return controls;
}
