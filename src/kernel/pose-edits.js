import { emptyMotionLayer } from "./motion-kernel.js";
import { activeScene } from "./kernel-doc.js";

const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);


export function poseEdits({ appContext, bridge, say, notify, doc, sync }) {
	/** The kernel scene's characters' IK edits and take edits in the page's motion store, as one page edit. */
	function showLayers(scene, changed) {
		const motion = appContext.storeDomain("motion");
		if (!motion || !changed?.length) return;
		const rows = scene?.stage?.characters ?? [];
		const before = motion.read();
		// A newly added character may have no take or motion layer yet. Its first
		// pose edit must create that layer in the same undo step.
		const missing = rows.filter(row => changed.includes(row.id) && !before.some(layer => layer.id === row.id));
		const next = [...before, ...missing.map(row => emptyMotionLayer(row.id))].map(layer => {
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
	return { run, showLayers };
}
