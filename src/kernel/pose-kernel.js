// Pose mode and IK editing on the kernel (native/kernel/PORT-pose.md, page-pose).
// The motion domain's edits that the Studio's Pose mode makes (a handle drag, the key bar's K, Unkey and Breakdown,
// Apply range with Fix mode off, the motion actions) run as the kernel's `pose` method on the page's own kernel
// session (scene-kernel.js `edit`: one transaction of the document's owner), and the changed characters' IK edits
// and take edits are shown in the page's motion store as one undoable page edit. The handles are the viewport
// module's (crate cc-viewport, pose.rs: `pose.*` methods): it routes the pointer in Pose mode, draws the handles
// and the posed rig, and hands a finished drag's solves here. The React panels stay; their buttons call the
// controls this module puts on `appContext.poseKernel`. The motion domain's other page operations (the finger panel,
// Auto Pose's write, the range pin panel, the timeline's key move) go the same way (pose-rest): domains/motion.js
// useMotion hands them here when the kernel runs Pose mode.
import { fixModeOn } from "../motion/fix-door.js";
import { ko } from "../locale.js";
import { activeScene } from "./kernel-doc.js";
import { readDoc } from "./view-page.js";
import { timelineKeys } from "./pose-kernel-timeline.js";

const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

// The Body lane's press keys the pose on screen at the frame pressed: the key bar (src/shell/PoseKeyBar.jsx) registers
// its keyer while Pose mode is on, and the timeline calls it without knowing the motion owner.
let keyer = null;
/** fn(frame): key the pose on screen at `frame`. Answers the unregister. */
export function registerPoseKeyer(fn) {
	keyer = fn;
	return () => { if (keyer === fn) keyer = null; };
}
/** The Body lane's pointerdown: a left press on the empty track (not on a key or a band) keys there. */
export function ikLanePress(event, frame) {
	if (event.button !== 0 || event.target !== event.currentTarget || !keyer) return;
	event.preventDefault();
	event.stopPropagation();
	keyer(frame);
}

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
	// a text the kernel tells is [en, ko, zh]: the page's language picks one, as the JS's ko() at the notify (a null zh:
	// the page's own table, as ko() without a Chinese text)
	const say = (texts) => notify(Array.isArray(texts) ? ko(texts[0], texts[1], texts[2] ?? undefined) : String(texts ?? ""));
	// a key dragged along the timeline is one kernel gesture, committed when the pointer comes up (the marker stays put
	// until then, so the timeline keeps the pointer for the whole drag)
	let held = false, moving = null; // moving: { origin, to, active } while a key drag is open
	const press = () => { held = true; };
	const lift = event => { held = false; if (moving) controls.moveKeyEnd(event?.type === "pointercancel"); };
	const escape = event => { if (event.key === "Escape" && moving) controls.moveKeyEnd(true); };
	// the pointer in the capture phase: the timeline's key handlers stop it before the window's bubble phase (the
	// window's own blur stays a bubble listener: in the capture phase every field's blur would reach it)
	globalThis.window?.addEventListener?.("pointerdown", press, true);
	for (const name of ["pointerup", "pointercancel"]) globalThis.window?.addEventListener?.(name, lift, true);
	globalThis.window?.addEventListener?.("blur", lift);
	globalThis.window?.addEventListener?.("keydown", escape);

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
		// a timing edit moves the timeline and the shots that follow the take: the layers and the shots are one page
		// edit, as the kernel's edit is one transaction, so one undo takes both back
		const shotDocument = scene?.shotDocument, shot = appContext.storeDomain("shot");
		const shots = Boolean(shot && shotDocument && (!same(shot.read(), shotDocument.shots) || shot.state().frameCount !== shotDocument.frameCount));
		const session = appContext.beginAction("motion");
		try {
			if (shots) session.touch("shot");
			session.run(() => {
				motion.publish(next);
				if (shots) shot.writeState(state => ({ ...state, shots: shotDocument.shots ?? [], frameCount: shotDocument.frameCount ?? state.frameCount }));
			});
			session.commit();
		} catch (error) {
			session.cancel();
			throw error;
		}
	}

	/**
	 * One `pose` request on the page's kernel session; its edit shown in the page and in the viewport. `quiet`: a refusal
	 * is answered, not told (the motion bus answers it to its caller, pose-bus.js).
	 */
	function run(params, { quiet = false } = {}) {
		const b = bridge();
		if (!b) throw Object.assign(new Error("The scene kernel is not running in this page."), { code: "TARGET_NOT_READY" });
		const answer = b.edit("pose", params);
		const scene = activeScene(b.document());
		if (answer?.changed?.length) showLayers(scene, answer.changed);
		if (answer?.receipt?.output?.told) for (const t of answer.receipt.output.told) say(t);
		if (!quiet && answer?.receipt && answer.receipt.ok === false && answer.receipt.message) notify(answer.receipt.message);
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
		/** The page's scene kernel is running (it opens after the project; an edit before then is refused). */
		ready: () => Boolean(bridge()),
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
		/**
		 * Pose mode's Fill hand-over: the keyed frames of the active character as the authored spec motion.fill fills
		 * ({ spec, frames, keyed }; motion/pose-fill.js poseKeysSpec until now). Edits nothing; throws the kernel's refusal.
		 */
		fillSpec(frameCount) {
			const { active, frame } = at(), b = bridge();
			if (!b) throw new Error("The scene kernel is not running in this page.");
			const receipt = b.call("pose", { fillSpec: true, frameCount, active, frame })?.receipt;
			if (!receipt?.ok) throw new Error(receipt?.message ?? "The keyed poses could not be read.");
			return receipt.output;
		},
		/** The finger panel's bends (`{ kind: "finger", track, curl }`, every move of a slider in order), as one drag. */
		fingers(solves) {
			return solves?.length ? controls.finishDrag(solves) : null;
		},
		/** Auto Pose's answer (`[{ name, quaternion, position }]`, the bones it writes) as one drag of every track it keys. */
		poser(bones) {
			return controls.finishDrag([{ kind: "poser", bones }]);
		},
		/** The range pin panel's Apply (applyRangePinDraft): the receipt's output holds the preview and the selection. */
		rangePin(draft) {
			const { active, frame } = at();
			return run({ drag: { solves: [], fixMode: fixModeOn(), after: [{ rangePin: draft }] }, active, frame });
		},
		/** The range pin panel's preview (previewRangePinDraft): conflicts, overlap and where the target is. Edits nothing. */
		previewRangePin(draft) {
			const { active, frame } = at(), b = bridge();
			if (!b) return null;
			const answer = b.call("pose", { drag: { solves: [], fixMode: fixModeOn(), after: [{ rangePinPreview: draft }] }, active, frame });
			return answer?.receipt?.output?.rangePinPreview ?? null;
		},
		/** The range pin panel's delete (deleteRangePin). */
		removePin(pinId) {
			const { active, frame } = at();
			return run({ drag: { solves: [], fixMode: fixModeOn(), after: [{ removePin: pinId }] }, active, frame });
		},
		/**
		 * The timeline's key move (ikMoveKeyframe(from, to)): false when refused (the kernel told why). While a pointer is
		 * down the moves of one drag are one gesture of the kernel, committed when the pointer comes up.
		 */
		moveKey(from, to) {
			const active = at().active, frame = at().frame, b = bridge();
			if (!b) return false;
			const drag = (a, z) => ({ drag: { solves: [], after: a === z ? [] : [{ moveKey: [a, z] }] }, active, frame });
			const refusedBy = answer => (answer?.receipt?.output?.told ?? []).length > 0 && !answer?.changed?.length;
			if (!held) {
				return !refusedBy(run({ drag: { solves: [], after: [{ moveKey: [from, to] }] }, active, frame }));
			}
			if (!moving) {
				if (pending) controls.cancelPending(); // a key move changes the layer the preview was made on
				b.call("pose", { gesture: "begin" });
				moving = { origin: from, to: from, active };
			}
			// the drag so far, from where the key was: back on its own frame it is no move
			const answer = b.call("pose", { gesture: "update", ...drag(moving.origin, to) });
			if (to !== moving.origin && refusedBy(answer)) {
				for (const t of answer.receipt.output.told) say(t);
				// the gesture keeps the last move that went through
				b.call("pose", { gesture: "update", ...drag(moving.origin, moving.to) });
				return false;
			}
			moving.to = to;
			return true;
		},
		/** The key drag's end: its move committed as one kernel transaction (cancel: dropped). */
		moveKeyEnd(cancel = false) {
			if (!moving) return false;
			const b = bridge(), done = moving;
			moving = null;
			if (cancel || done.to === done.origin) { try { b?.call("pose", { gesture: "cancel" }); } catch { /* nothing open */ } return false; }
			b.edit("pose", { gesture: "commit" });
			const scene = activeScene(b.document());
			showLayers(scene, [done.active]);
			if (doc) doc({ activeSceneId: scene?.id ?? null, scene });
			sync();
			return true;
		},
		/** A motion bus action (ik.removeKey, ik.moveKey, motion.rangePin.apply, ...) on the kernel (`options`: run's). */
		action(id, args = {}, options = {}) {
			const { active, frame } = at();
			return run({ action: id, args: { id, ...args }, active, frame }, options);
		},
		// the Full-Body lane's + key and key delete (pose-kernel-timeline.js)
		...timelineKeys({ run, at }),
		/**
		 * A fix row's dot (motion/TimelineFixIslands.jsx): `op` "move" or "copy" (`a` from, `b` to), "remove" or "rest"
		 * (`a` the frame) on `part` of the active character; one kernel transaction (cc-pose bind/fix_rows.rs).
		 */
		fixKey(op, part, a, b = null) {
			const { active, frame } = at();
			const press = op === "move" || op === "copy" ? { op, part, from: a, to: b } : { op, part, frame: a };
			return run({ drag: { solves: [], fixMode: fixModeOn(), after: [{ fixKey: press }] }, active, frame });
		},
		/** Merge (`part`, or null for every part) of the active character: { merged, left }, as fix-islands.js answered. */
		mergeFix(part = null) {
			const { active, frame } = at();
			const answer = run({ drag: { solves: [], fixMode: fixModeOn(), after: [{ mergeFix: { part } }] }, active, frame });
			return answer?.receipt?.output?.merged ?? { merged: 0, left: 0 };
		},
		/**
		 * Fill's hand-over (motion/pose-fill.js poseKeysSpec): the authored spec of the active character's keyed frames,
		 * { spec, frames, keyed }, read on the kernel's rig posed at each one. Edits nothing; a refusal is thrown.
		 */
		fillSpec(frameCount) {
			const { active, frame } = at(), b = bridge();
			if (!b) throw Object.assign(new Error("The scene kernel is not running in this page."), { code: "TARGET_NOT_READY" });
			const answer = b.call("pose", { drag: { solves: [], fixMode: fixModeOn(), after: [{ fillSpec: { frameCount } }] }, active, frame });
			if (answer?.receipt?.ok === false) throw Object.assign(new Error(answer.receipt.message ?? "Fill could not read the keyed frames"), { code: answer.receipt.code });
			return answer?.receipt?.output?.fillSpec ?? null;
		},
		/** The active character's fingers as the kernel's Pose mode rig stands: [{ id, side, name, curl, trackIds }]. */
		fingerList: () => last?.fingers ?? [],
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); },
	};
	return () => {
		stopSettled?.();
		globalThis.window?.removeEventListener?.("pointerdown", press, true);
		for (const name of ["pointerup", "pointercancel"]) globalThis.window?.removeEventListener?.(name, lift, true);
		globalThis.window?.removeEventListener?.("blur", lift);
		globalThis.window?.removeEventListener?.("keydown", escape);
		if (mode) try { kernel.view("pose.close", { view }); } catch { /* the module went with the page */ }
		mode = null;
		if (appContext.poseKernel === controls) delete appContext.poseKernel;
	};
}
