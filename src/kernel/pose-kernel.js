// Pose mode and IK editing on the kernel (page switch COZYCLAY_KERNEL_VIEW=1; native/kernel/PORT-pose.md, page-pose).
// The motion domain's edits that the Studio's Pose mode makes (a handle drag, the key bar's K, Unkey and Breakdown,
// Apply range with Fix mode off, the motion actions) run as the kernel's `pose` method on the page's own kernel
// session (scene-kernel.js `edit`: one transaction of the document's owner), and the changed characters' IK edits
// and take edits are shown in the page's motion store as one undoable page edit. The handles are the viewport
// module's (crate cc-viewport, pose.rs: `pose.*` methods): it routes the pointer in Pose mode, draws the handles
// and the posed rig, and hands a finished drag's solves here. The React panels stay; their buttons call the
// controls this module puts on `appContext.poseKernel`.
import { fixModeOn } from "../motion/fix-door.js";
import { ko } from "../locale.js";
import { activeScene } from "./kernel-doc.js";
import { readDoc } from "./view-page.js";

const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/**
 * Installs Pose mode on the kernel for the viewport session `view` of the viewport module `kernel` (view-wasm.js),
 * over the page's `appContext`. `doc(scene)` hands the viewport session the document the page holds now. Answers the
 * uninstall.
 */
export function installPoseKernel({ appContext, kernel, view, doc = null, repaint = () => {} }) {
	let mode = null; // { active, frame } while Pose mode is open
	let pending = null; // a Fix mode off drag waiting for Apply range: { solves, targets, active, frame }
	let last = null; // the viewport module's last answer of Pose mode's state
	const listeners = new Set();
	const tell = () => {
		for (const listener of listeners) try { listener(); } catch { /* a panel never fails an edit */ }
		appContext.onPoseKernel?.();
	};
	const bridge = () => appContext.sceneKernel ?? globalThis.__cozyclayKernel?.bridge ?? null;
	const notify = message => appContext.notify?.(message);
	// a text the kernel tells is [en, ko, zh]: the page's language picks one, as the JS's ko() at the notify
	const say = (texts) => notify(Array.isArray(texts) ? ko(texts[0], texts[1], texts[2]) : String(texts ?? ""));

	/** The kernel scene's characters' IK edits and take edits in the page's motion store, as one page edit. */
	function showLayers(scene, changed) {
		const motion = appContext.storeDomain("motion");
		if (!motion || !changed?.length) return;
		const rows = scene?.stage?.characters ?? [];
		const before = motion.read();
		const next = before.map(layer => {
			if (!changed.includes(layer.id)) return layer;
			const row = rows.find(entry => entry.id === layer.id);
			if (!row) return layer;
			const edits = row.ikEdits ?? null, take = row.motionTake ?? null;
			let shown = { ...layer, ikKeys: edits?.keys ?? [], ikPins: edits?.pins ?? [], ikPinResiduals: edits?.pinResiduals ?? [] };
			if (layer.take && take) {
				const { edit, baked, ...rest } = layer.take;
				const descriptor = { ...rest, ...(take.edit ? { edit: take.edit } : {}), ...(take.baked ? { baked: take.baked } : {}) };
				if (!same(descriptor, layer.take)) shown = { ...shown, take: descriptor };
			}
			return shown;
		});
		appContext.recordAction("motion", () => motion.publish(next));
		// a timing edit moves the timeline and the shots that follow the take
		const shotDocument = scene?.shotDocument, shot = appContext.storeDomain("shot");
		if (shot && shotDocument && (!same(shot.read(), shotDocument.shots) || shot.state().frameCount !== shotDocument.frameCount)) {
			appContext.recordAction("shot", () => shot.writeState(state => ({ ...state, shots: shotDocument.shots ?? [], frameCount: shotDocument.frameCount ?? state.frameCount })));
		}
	}

	/** One `pose` request on the page's kernel session; its edit shown in the page and in the viewport. */
	function run(params) {
		const b = bridge();
		if (!b) throw Object.assign(new Error("The scene kernel is not running in this page."), { code: "TARGET_NOT_READY" });
		const answer = b.edit("pose", params);
		const scene = activeScene(b.document());
		if (answer?.changed?.length) showLayers(scene, answer.changed);
		if (answer?.receipt?.output?.told) for (const t of answer.receipt.output.told) say(t);
		if (answer?.receipt && answer.receipt.ok === false && answer.receipt.message) notify(answer.receipt.message);
		if (answer?.changed?.length && doc) doc({ activeSceneId: scene?.id ?? null, scene });
		sync();
		return answer;
	}
	const at = () => ({ active: mode?.active ?? globalThis.__cozyclay?.activeChar?.id ?? null, frame: mode?.frame ?? globalThis.__cozyclay?.tlFrame ?? 0 });

	/** Pose mode in the viewport module on what the page shows now (opened, again on another document or frame, closed). */
	function sync() {
		try {
			last = mode ? kernel.view("pose.sync", { view, ...mode, fixMode: fixModeOn() }) : null;
		} catch (error) {
			console.warn("pose kernel: Pose mode did not follow the page", error);
		}
		repaint();
		tell();
	}

	// the page's stores changed (an undo, a panel): Pose mode on the document the page holds now
	const stopSettled = appContext.onDocumentSettled?.(kind => {
		if (!mode || kind === "load") return;
		readDoc().then(d => { doc?.(d); sync(); }, error => console.warn("pose kernel: the page's document was not read", error));
	}) ?? null;

	const controls = appContext.poseKernel = {
		/** Pose mode on (`on`) for the active character at the playhead; off closes it (a pending edit is applied, as the JS's leave). */
		mode({ on, active, frame }) {
			if (!on) {
				if (!mode) return;
				if (pending) controls.applyPending();
				mode = null;
				try { kernel.view("pose.close", { view }); } catch { /* the session went */ }
				last = null;
				repaint();
				tell();
				return;
			}
			const next = { active: active ?? null, frame: Number.isFinite(frame) ? frame : 0 };
			if (mode && mode.active === next.active && mode.frame === next.frame) return;
			const opening = !mode;
			mode = next;
			if (opening) {
				try { last = kernel.view("pose.open", { view, ...mode, fixMode: fixModeOn() }); }
				catch (error) { console.warn("pose kernel: Pose mode did not open", error); last = null; }
				if (last?.refused?.message) notify(last.refused.message);
				repaint();
				tell();
			} else sync();
		},
		/** Pose mode is open in the viewport. */
		open: () => Boolean(mode),
		/** The viewport module's Pose mode state (focus, controls on screen, targets). */
		state: () => last,
		/** A drag the handles finished: its solves, with the chain targets the handles held, run on the kernel. */
		finishDrag(solves, targets = null) {
			const { active, frame } = at();
			const drag = { solves, fixMode: fixModeOn(), ...(targets ? { targets } : {}) };
			if (!fixModeOn()) {
				// Fix mode off: the whole-take range edit waits in preview (an open gesture of the kernel) until Apply range
				const b = bridge();
				if (pending) controls.cancelPending();
				b.call("pose", { gesture: "begin" });
				const answer = b.call("pose", { gesture: "update", drag, active, frame });
				const range = answer?.receipt?.output?.range ?? null;
				pending = { drag, active, frame, range };
				tell();
				return answer;
			}
			return run({ drag, active, frame });
		},
		/** The Fix mode off edit in preview, as RigControlPanel reads it (null: none). */
		pending: () => (pending ? { characterId: pending.active, frame: pending.frame, startFrame: pending.range?.startFrame ?? pending.frame, endFrame: pending.range?.endFrame ?? pending.frame } : null),
		/** Apply range: the previewed edit committed as one kernel transaction. */
		applyPending() {
			if (!pending) return false;
			const { drag, active, frame } = pending, b = bridge();
			pending = null;
			const answer = b.call("pose", { gesture: "update", drag: { ...drag, apply: true }, active, frame });
			b.edit("pose", { gesture: "commit" });
			const scene = activeScene(b.document());
			if (answer?.changed?.length) showLayers(scene, answer.changed);
			if (answer?.changed?.length && doc) doc({ activeSceneId: scene?.id ?? null, scene });
			sync();
			return true;
		},
		cancelPending() {
			if (!pending) return false;
			pending = null;
			try { bridge()?.call("pose", { gesture: "cancel" }); } catch { /* nothing open */ }
			sync();
			return true;
		},
		/** The key bar's K: the whole body as it stands at the playhead, with where the character stands. */
		key(frame = null) {
			const { active, frame: now } = at();
			return run({ drag: { solves: [], after: ["key"] }, active, frame: frame ?? now });
		},
		/** The key bar's Breakdown at the playhead by `weight`. */
		breakdown(weight = 0.5) {
			const { active, frame } = at();
			return run({ drag: { solves: [], after: [{ breakdown: weight }] }, active, frame });
		},
		/** A motion bus action (ik.removeKey, ik.moveKey, motion.rangePin.apply, ...) on the kernel. */
		action(id, args = {}) {
			const { active, frame } = at();
			return run({ action: id, args: { id, ...args }, active, frame });
		},
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); },
	};
	return () => {
		stopSettled?.();
		if (mode) try { kernel.view("pose.close", { view }); } catch { /* the module went with the page */ }
		mode = null;
		if (appContext.poseKernel === controls) delete appContext.poseKernel;
	};
}
