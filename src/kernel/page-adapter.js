// What the scene kernel bridge (scene-kernel.js) needs of the Studio page, over the document stores App registers
// (app-context.js storeDomain): the page's document as the project file writes it, a kernel scene shown in the
// stores as one composed edit, whether a store transaction or a user's gesture is open, a message to the user, and
// the kernel block the page carries through its save (CONTRACT.md 5, 17.9).
const STAGE_OWN = new Set(["characters", "kernel"]);
const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

export function pageAdapter(appContext) {
	const domain = name => appContext.storeDomain(name);
	const projectName = () => String(domain("scenes")?.metadata?.().name ?? "").trim() || "Untitled";
	function read() {
		const scenes = domain("scenes"), list = scenes.snapshot(), activeId = scenes.metadata().activeSceneId;
		const scene = list.find(entry => entry.id === activeId) ?? list[0] ?? null;
		return {
			key: scene?.id ?? "none", scene, name: projectName(),
			get document() { return JSON.parse(scenes.checkpoint(projectName())); },
		};
	}
	/**
	 * The kernel's scene in the stores: records, timeline length and stage fields, as one composed store edit. Answers
	 * the page's history entry of that edit (null when nothing changed), so the bridge knows its own shows.
	 */
	function apply(scene) {
		const now = read().scene, owners = ["objects", "cast", "shot", "stage"].filter(name => domain(name));
		const objects = scene.objects ?? [], shotDocument = scene.shotDocument ?? null;
		const stage = Object.fromEntries(Object.entries(scene.stage ?? {}).filter(([key]) => !STAGE_OWN.has(key)));
		const session = appContext.beginAction(owners[0]);
		let entry = null;
		try {
			for (const name of owners.slice(1)) session.touch(name);
			session.run(() => {
				if (!same(now?.objects, objects)) domain("objects").documentStore.write("objects", objects);
				const rows = scene.stage?.characters ?? [];
				if (!same(now?.stage?.characters, rows)) {
					const cast = domain("cast"), was = new Map(cast.read().map(row => [row.id, row]));
					// placement keys are the page's own (the stage envelope leaves them out): a kept row keeps its own
					const next = rows.map(row => was.get(row.id)?.placementKeys !== undefined ? { ...row, placementKeys: was.get(row.id).placementKeys } : row);
					cast.documentStore.write("cast", before => ({ ...before, characters: next }));
					const gone = [...was.keys()].filter(id => !rows.some(row => row.id === id)), motion = domain("motion");
					if (motion && gone.length) appContext.recordAction("motion", () => { for (const id of gone) motion.removeLayer(id); }, null, true);
				}
				const shots = shotDocument?.shots ?? [], frameCount = shotDocument?.frameCount ?? 360, shot = domain("shot");
				if (!same(shot.read(), shots) || shot.state().frameCount !== frameCount) shot.writeState(state => ({ ...state, shots, frameCount }));
				const stageDomain = domain("stage");
				if (stageDomain && Object.entries(stage).some(([key, value]) => !same(now?.stage?.[key], value))) stageDomain.write(before => ({ ...before, ...stage }));
			});
			entry = session.commit()?.historyEntryId ?? null;
		} catch (error) {
			session.cancel();
			throw error;
		}
		domain("cast")?.syncTimeline?.();
		return entry;
	}
	return {
		read, apply,
		// a user's drag holds a bus transaction, which holds a composed store session: one test covers both
		composing: () => appContext.composing(),
		notify: message => appContext.notify?.(message),
		// document-mirrors.js writes it into the stage envelope every save and autosave reads
		carry: block => { appContext.kernelStage = block; },
	};
}
