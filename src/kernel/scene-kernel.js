// A box project's scene truth lives in the scene kernel (native/kernel/CONTRACT.md 2): this module joins the page's
// document stores to it. The Studio UI stays as it is; its stores become a view and an editor of the kernel's document.
//
//   owner     no sidecar session: the WASM kernel in this page owns the document. Every edit the stores commit is
//             sent to it as one patch (by record and field: kernel-doc.js sceneOps) and the page shows the kernel's
//             answer. The user's undo and redo step the page's own history as on the base, and the kernel takes
//             the same step of its own history when that gives the same scene (a patch otherwise); where the page
//             has no step left (a reload, a scene the kernel showed), the kernel's history answers (`leads`). Its
//             journal is kept in this browser's storage beside the scenes, so a reload continues the same history
//             and named checkpoints.
//   follower  an agent sidecar's native session owns it (kernel-link.js): the page applies the owner's deltas to its
//             stores and sends its own edits as patches made on the revision it shows. A refused patch is put back
//             from the owner's document. An owner that takes history steps (`link.tx`) is asked to undo and redo;
//             with one that does not, the page's own undo goes to it as a patch. An owner that does not answer a
//             patch is gone: the page owns the document again and keeps the edit.
//
// `page` is the adapter App.jsx gives (pageAdapter below): read the page's document, show a kernel scene in the
// stores, say whether a store transaction is open, tell the user. Nothing here knows a panel.
import { loadKernelWasm, kernelResult } from "./kernel-wasm.js";
import { activeScene, applyDelta, recordsOf, sceneDifferences, sceneOps } from "./kernel-doc.js";

import { asLink, catchUpToOwner, sendToOwner } from "./scene-follower.js";
import { sceneJournal } from "./scene-journal.js";
export { JOURNAL_KEY_PREFIX, JOURNAL_LIMIT, STORAGE_ROOM, journalRoom } from "./scene-journal.js";

const differs = (pageScene, kernelScene) => sceneDifferences(pageScene, kernelScene, { ignoreStage: [] }).some(row => !row.path.startsWith("shotDocument.waypoints"));
const empty = scene => !recordsOf(scene, "objects").length && !recordsOf(scene, "characters").length && !recordsOf(scene, "shots").length;

/**
 * The bridge for one page. `kernel` is the WASM surface ({ call }) or null to load it; `link` the follower transport
 * (kernel-link.js) or null. Answers the controls App and the QA hook use.
 */
export function createSceneKernel({ page, kernel = null, storage = globalThis.localStorage, link = null, session = "page" }) {
	let wasm = kernel, mode = "off", revision = 0, kdoc = null, key = null, via = asLink(link);
	// `shown`: the kernel scene the page's stores last showed, which the user's next edit is made on
	let pending = null, showLater = false, shown = null, closed = false, syncing = false, again = false, kinds = [];
	// `made`: the page's history entries that are the bridge's own shows (a kernel step, an owner's delta)
	const listeners = new Set(), timing = [], adopted = [], made = [];
	const changed = () => { for (const listener of listeners) try { listener(); } catch { /* a view never fails the kernel */ } };
	const call = (method, params = {}) => kernelResult(wasm.call({ method, session, params }));

	const journal = sceneJournal({ call, storage, session, kernel: () => wasm, documentNow: () => kdoc, owner: () => mode === "owner" });
	const { keepJournal } = journal;
	// ---- showing the kernel's document in the page ----
	function show() {
		if (page.composing()) { showLater = true; return; }
		showLater = false;
		const scene = activeScene(kdoc);
		if (differs(page.read().scene, scene)) {
			const entry = page.apply(scene, kdoc);
			if (entry) { made.push(entry); if (made.length > 256) made.shift(); }
		}
		shown = scene;
		page.carry(scene?.stage?.kernel ?? null);
		changed();
	}

	// ---- owner mode: the WASM kernel in this page ----
	/** Opens the page's WASM kernel on `document` (none: the page's own) and journal `journalLines` (none: the kept ones). `keepPage`: what the page's stores hold now goes in as an edit, where they differ from `document`. */
	async function own(document = null, journalLines = null, { keepPage = false } = {}) {
		wasm ??= await loadKernelWasm();
		const now = page.read();
		key = now.key;
		const opened = journal.open(document ?? now.document, key, journalLines);
		mode = "owner"; revision = opened.revision;
		kdoc = call("doc").document;
		shown = null; showLater = false;
		keepJournal();
		// the page's scene was saved after the journal (an older build, a file opened): the page's records go in as one edit
		if (!document || keepPage) syncNow();
		else show();
		page.carry(activeScene(kdoc)?.stage?.kernel ?? null);
		changed();
		return opened;
	}

	/**
	 * The page's own history stepped (the base's undo or redo of its stores). When the kernel's step of the same kind
	 * arrives at the page's scene, the kernel takes it as that step, so the two histories stay one line. Else the
	 * kernel goes back to where it was and false is answered: the page's change goes in as a patch.
	 */
	function followStep(action, now) {
		let answer, next;
		try { answer = call("tx", { action }); } catch { return false; }
		try { next = applyDelta(kdoc, call("delta", { since: revision }), revision); } catch { next = call("doc").document; }
		if (!differs(now.scene, activeScene(next)) && now.name === next.name) {
			kdoc = next; revision = answer.revision;
			keepJournal();
			show();
			return true;
		}
		revision = call("tx", { action: action === "undo" ? "redo" : "undo" }).revision;
		keepJournal();
		return false;
	}

	function syncNow(kind = "commit") {
		if (closed || mode === "off" || page.composing()) return;
		const now = page.read();
		// another scene is open: the block the page carries is that scene's own until the kernel has opened it
		if (now.key !== key) { showLater = false; if (mode === "owner") page.carry(null); reopen(); return; }
		// A kernel scene waited for the user's gesture to end (`showLater`): the edit just made was made on the scene
		// shown before it. It goes to the kernel as its difference from that scene, on top of what the kernel holds now.
		const waited = showLater && shown;
		const ops = sceneOps(now.scene, waited ? shown : activeScene(kdoc), { pageName: now.name, kernelName: kdoc?.name });
		if (!ops.length) { if (showLater) show(); return; }
		if (mode === "follower") return sendPatch(ops);
		if ((kind === "undo" || kind === "redo") && !waited && followStep(kind, now)) return;
		let answer;
		try { answer = call("patch", { ops, base: revision }); }
		catch (error) {
			// The Studio's own stores took this edit and the kernel's patch check refuses it (a timeline made shorter
			// than a pin's frame: the Studio keeps such a pin, the kernel's check does not). The page keeps the edit as the
			// base did, and the kernel takes the page's whole document as one undoable step of its history.
			if (error.code === "INVALID_ARGUMENT" && !waited && adopt(now.document, error.message)) return;
			page.notify(error.message);
			show();
			return;
		}
		kdoc = applyDelta(kdoc, answer.delta, revision); revision = answer.revision;
		keepJournal();
		show();
	}

	// A whole-document commit preserves undo, redo and named checkpoints across edits a patch cannot express.
	function adopt(document, reason) {
		if (mode !== "owner") return false;
		const opened = journal.adopt(document, revision);
		if (!opened) return false;
		revision = opened.revision;
		kdoc = call("doc").document;
		adopted.push({ revision, reason });
		show();
		return true;
	}

	function schedule(kind = "commit") {
		kinds.push(kind);
		if (syncing) { again = true; return; }
		syncing = true;
		queueMicrotask(() => {
			const started = globalThis.performance?.now?.() ?? 0;
			// one settled step alone is told as what it was; several at once are one change of the stores
			const settledAs = kinds.length === 1 ? kinds[0] : "commit";
			kinds = [];
			try { syncNow(settledAs); timing.push((globalThis.performance?.now?.() ?? 0) - started); if (timing.length > 64) timing.shift(); } catch (error) { console.warn("scene kernel: an edit did not reach the kernel", error); }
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
		pending = sendToOwner(via, { ops, base }, {
			accept(answer) { if (answer?.delta && answer.revision > revision) { kdoc = applyDelta(kdoc, answer.delta, base); revision = answer.revision; } },
			notify: message => page.notify(message), lost, catchUp,
		}).finally(() => { pending = null; if (mode === "follower") show(); if (again) { again = false; schedule(); } });
	}

	async function catchUp() {
		({ document: kdoc, revision } = await catchUpToOwner(via, kdoc, revision));
	}

	/** The owner did not answer: this page owns the document again, from the owner's last document, and keeps what its stores hold. */
	async function lost() {
		if (mode !== "follower") return;
		mode = "off";
		await own(kdoc, [], { keepPage: true });
	}

	/**
	 * A sidecar's session owns the document now: the page follows it from `revision` on. The page shows the owner's
	 * document, with one exception: an owner whose scene holds nothing yet (a session just started) is sent what the
	 * page's scene holds, as the page's first patch, so a scene made in the page is not lost to an empty one.
	 */
	async function follow({ document, revision: at, link: other = null }) {
		if (mode === "owner") { keepJournal(); try { call("close"); } catch { /* nothing open */ } }
		if (other) via = asLink(other);
		const now = page.read();
		mode = "follower"; kdoc = document; revision = at; key = now.key; showLater = false;
		const handOver = empty(activeScene(document)) && now.scene && !empty(now.scene);
		if (handOver) { shown = activeScene(document); page.carry(shown?.stage?.kernel ?? null); schedule(); }
		else show();
		return { following: true, revision, ...(handOver ? { handedOver: true } : {}) };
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

	// ---- history: the kernel's own undo and redo, and named checkpoints ----
	function advance(before, answer) {
		try { kdoc = applyDelta(kdoc, call("delta", { since: before }), before); }
		catch { kdoc = call("doc").document; }
		revision = answer.revision;
		keepJournal();
	}
	async function step(action, name) {
		if (page.composing()) return { ok: false, status: "busy" };
		const before = revision, params = name === undefined ? { action } : { action, name };
		let answer;
		try { answer = mode === "follower" ? await via.tx(params) : call("tx", params); }
		catch (error) {
			if (action === "rollback") throw error;
			return { ok: error.code === "NOT_FOUND", status: error.code === "NOT_FOUND" ? "noop" : "refused", message: error.message };
		}
		if (mode === "follower") await catchUp();
		else advance(before, answer);
		show();
		return action === "rollback" ? answer : { ok: true, status: action === "undo" ? "undone" : "applied", ...answer };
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
		/**
		 * A kernel method that edits the document as one transaction of this page's session (owner mode; the pose
		 * method, pose-kernel.js): the bridge takes the kernel's new document and revision, keeps the journal, and
		 * answers the method's result. The caller shows the edit in the stores the kernel does not mirror (the motion
		 * layers); the next settled store edit then finds the page and the kernel on the same scene.
		 */
		edit(method, params) {
			if (mode !== "owner") throw Object.assign(new Error("Another session owns this project's document; edit it there."), { code: "TARGET_BUSY" });
			const before = revision, answer = call(method, params);
			if (answer?.revision !== undefined && answer.revision !== before) {
				advance(before, answer);
				changed();
			}
			return answer;
		},
		/** The measurement surface, also before a session is open (kernel-probe.js). */
		surface: () => wasm,
		/**
		 * Whether the kernel's history answers the user's undo or redo now, and not the page's own. `entry` is the page's
		 * next history entry in that direction (app-context.js historyEntry; null: none). An owner that takes history
		 * steps always answers; the page's own kernel answers where the page has no step to take, or where its next
		 * step is a scene this bridge showed (a kernel step, an owner's delta).
		 */
		leads: entry => mode === "follower" ? typeof via?.tx === "function" : mode === "owner" && (!entry || made.includes(entry)),
		undo: () => step("undo"), redo: () => step("redo"),
		list: () => mode === "follower" ? via.tx({ action: "list" }) : call("tx", { action: "list" }),
		journalLines: journal.lines,
		/** The characters of journal the live session has written since it opened (kept in the page or not). */
		journalChars: journal.chars,
		/** What the browser's storage keeps of the journal now: "whole", "now" (a journal that starts at the document now) or "none". */
		journalKept: journal.kept,
		/** How long the last syncs after a settled edit took in this page, milliseconds (newest last, up to 64). */
		syncTimes: () => [...timing],
		/** The page edits the kernel's patch check refused and the kernel took as a whole document: { revision, reason }. */
		adopted: () => [...adopted],
		/** The stores settled: `kind` is "commit" (an edit), "undo" or "redo" (the page's own history stepped), "load". */
		settled: schedule,
		own, follow, receive, release,
		/** kernel_attach (kernel-link.js): the named sidecar session owns the document from `revision` on; `link` its transport when it is not the bridge's own. */
		attach: ({ session: owner, revision: at, document, link: other = null }) => { if (other) via = asLink(other); if (via) via.session = owner; return follow({ document, revision: at }); },
		/** The session this page follows (null: none). */
		following: () => mode === "follower" ? via?.session ?? null : null,
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); },
		close() { closed = true; if (mode === "owner") { try { keepJournal(); call("close"); } catch { /* the module went with the page */ } } mode = "off"; },
	};
	// a named checkpoint and a rollback to one (the tx call carries the name)
	controls.rollback = name => step("rollback", name);
	controls.checkpoint = async name => {
		const answer = mode === "follower" ? await via.tx({ action: "checkpoint", name }) : call("tx", { action: "checkpoint", ...(name ? { name } : {}) });
		keepJournal();
		return answer;
	};
	return controls;
}
