// The motion bus's pose commands in node, as the page runs them: the page's WASM scene kernel
// (src/kernel/kernel-wasm.js) behind the page's own adapters (src/kernel/pose-kernel.js, src/kernel/pose-bus.js), on
// the document the fixture's stores hold (the project file's form: pageAdapter's checkpoint where a scenes store is
// mounted, else the active scene as document-mirrors.js saves it). Each edit opens the kernel on the stores' document
// as it stands then, so the stores stay what undo, redo and the receipts read.
import { loadKernelWasm, kernelResult } from '../../src/kernel/kernel-wasm.js';
import { installPoseKernel } from '../../src/kernel/pose-kernel.js';
import { runPoseBus } from '../../src/kernel/pose-bus.js';
import { pageAdapter } from '../../src/kernel/page-adapter.js';
import { createShotAuthoringDocument } from '../../src/shot-authoring.js';
import { savedTakeSource } from '../../src/domains/motion/take-source.js';
import { SCENES_VERSION } from '../../src/scenes.js';

const wasm = await loadKernelWasm();
const SESSION = 'node-pose';
const call = (method, params = {}) => kernelResult(wasm.call({ method, session: SESSION, params }));

/** The project document the fixture's stores hold now. */
export function storesDocument(appContext) {
	const domain = name => appContext.storeDomain(name);
	if (typeof domain('scenes')?.checkpoint === 'function') return pageAdapter(appContext).read().document;
	const layers = domain('motion')?.read() ?? [];
	const cast = domain('cast')?.projection?.() ?? appContext.live?.characters ?? [];
	const characters = cast.map(({ sessionMotion, placementKeys, ...entry }) => {
		const row = layers.find(layer => layer.id === entry.id);
		const ikEdits = !row || (!row.ikKeys?.length && !row.ikPins?.length) ? null : { keys: row.ikKeys, pins: row.ikPins ?? [], pinResiduals: row.ikPinResiduals ?? [] };
		return { ...entry, ikEdits, motionTake: savedTakeSource(row?.take) };
	});
	const shots = domain('shot');
	const shotDocument = createShotAuthoringDocument({ shots: shots?.read() ?? [], waypoints: [], frameCount: shots?.state().frameCount ?? null });
	const objects = domain('objects')?.documentStore?.read?.('objects') ?? [];
	const scene = { id: 'scene-1', name: 'Scene 1', objects, shotDocument, stage: { characters } };
	return { app: 'cozyclay', kind: 'project', version: SCENES_VERSION, name: 'Fixture', scenes: { version: SCENES_VERSION, activeSceneId: scene.id, scenes: [scene] } };
}

/**
 * Puts the page's pose adapters on `appContext` over the WASM kernel (appContext.sceneKernel, appContext.poseKernel)
 * and answers the bus port (`poseBus(id, args)`) commands/motion.js calls.
 */
export function installNodePoseBus(appContext) {
	let shown = null;
	const opened = () => call('open', { document: storesDocument(appContext) });
	appContext.sceneKernel = {
		// not a history owner here: the stores' own history answers undo and redo (domains/scene-undo.js)
		mode: 'off', leads: () => false,
		edit(method, params) { opened(); const answer = call(method, params); shown = call('doc').document; return answer; },
		call(method, params) { opened(); return call(method, params); },
		document: () => shown,
	};
	if (!appContext.poseKernel) installPoseKernel({ appContext, kernel: { view() { throw new Error('no viewport module in node'); } }, view: null });
	return (id, args) => runPoseBus(appContext, id, args);
}
