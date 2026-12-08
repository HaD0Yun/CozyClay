// A human project's start of the scene kernel under the page switch COZYCLAY_KERNEL_VIEW=1 (box-kernel.js starts it for
// a box project, always). The same bridge (scene-kernel.js) over the same page adapter: the WASM kernel in this page
// owns the human project's document, takes every settled store edit as a patch, follows the page's undo and redo and
// keeps its journal; a sidecar session can take ownership through the hub (kernel-link.js) as for a box project. What
// differs: no box person probe (a human project draws figures, not box persons). With the switch off, App.jsx never
// imports this module and a human project runs as before.
import { loadKernelWasm } from "./kernel-wasm.js";
import { createSceneKernel } from "./scene-kernel.js";
import { pageAdapter } from "./page-adapter.js";
import { createHubLink, setKernelFollower } from "./kernel-link.js";
import { sceneDifferences, activeScene } from "./kernel-doc.js";
import { normalizeSceneForm } from "../scene-form.js";

let started = 0;

export async function startHumanKernel(appContext) {
	// the open project's form as its store holds it now: a box project that opens into this page (the form changes in
	// the same store edit the load makes, before App's effect stops this start) is the box kernel's, never this bridge's
	const human = () => normalizeSceneForm(appContext.storeDomain("scenes")?.metadata?.().form) !== "box";
	const kernel = await loadKernelWasm();
	const page = pageAdapter(appContext);
	const link = createHubLink();
	// one session per start: a page that starts again (React's development replay, another project) never shares one
	const bridge = createSceneKernel({ page, kernel, link, session: `page-human-${++started}` });
	if (human()) await bridge.own();
	const stopSettled = appContext.onDocumentSettled(kind => { if (human()) bridge.settled(kind); });
	setKernelFollower(bridge, { form: "human", sceneId: page.read().key });
	const hook = globalThis.__cozyclayKernel = {
		bridge,
		form: "human",
		equal: () => bridge.differences(),
		pageScene: () => page.read().scene,
		kernelScene: () => activeScene(bridge.document()),
		compare: (a, b) => sceneDifferences(a, b),
	};
	return () => {
		stopSettled();
		bridge.close();
		if (globalThis.__cozyclayKernel !== hook) return; // a later start owns the page now
		setKernelFollower(null);
		delete globalThis.__cozyclayKernel;
		appContext.kernelStage = null;
	};
}

