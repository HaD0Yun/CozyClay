// A box project's start of the scene kernel (App.jsx imports this module only when the open project's form is
// "box", so a human project loads neither this code nor the kernel file). It loads the WASM kernel, opens the page's
// document in it (owner), listens for every settled store edit, puts the kernel's measurement in front of the drawn
// box person probe, joins the hub channel so a sidecar session can take ownership (kernel-link.js), and puts the QA hook
// globalThis.__cozyclayKernel on the page.
import { loadKernelWasm } from "./kernel-wasm.js";
import { createSceneKernel } from "./scene-kernel.js";
import { pageAdapter } from "./page-adapter.js";
import { installKernelProbe } from "./kernel-probe.js";
import { createHubLink, setKernelFollower } from "./kernel-link.js";
import { sceneDifferences, activeScene } from "./kernel-doc.js";

let started = 0;

export async function startBoxKernel(appContext) {
	const kernel = await loadKernelWasm();
	const page = pageAdapter(appContext);
	const link = createHubLink();
	// one session per start: a page that starts again (React's development replay, another project) never shares one
	const bridge = createSceneKernel({ page, kernel, link, session: `page-${++started}` });
	const records = () => {
		const scene = page.read().scene;
		return { objects: appContext.storeDomain("objects")?.read() ?? scene?.objects ?? [], characters: scene?.stage?.characters ?? [], frameCount: scene?.shotDocument?.frameCount ?? 360 };
	};
	// the box person probe of a box project is the kernel's, in front of the drawn-scene one App.jsx installed: that one
	// answers what the kernel leaves out (kernel-probe.js) and is put back when this project closes
	const before = globalThis.__cozyclayBoxPerson ?? null, drawn = before?.kernel ? before.drawn ?? null : before;
	const probe = installKernelProbe(kernel, records, drawn);
	await bridge.own();
	const stopSettled = appContext.onDocumentSettled(kind => bridge.settled(kind));
	setKernelFollower(bridge, { form: "box", sceneId: page.read().key });
	const hook = globalThis.__cozyclayKernel = {
		bridge,
		// the page's stores and the kernel's document, compared record by record and field by field
		equal: () => bridge.differences(),
		pageScene: () => page.read().scene,
		kernelScene: () => activeScene(bridge.document()),
		compare: (a, b) => sceneDifferences(a, b),
	};
	return () => {
		stopSettled();
		bridge.close();
		// the drawn probe answers again, also when a later start already stands in front of this one
		if (globalThis.__cozyclayBoxPerson === probe) { if (drawn) globalThis.__cozyclayBoxPerson = drawn; else delete globalThis.__cozyclayBoxPerson; }
		if (globalThis.__cozyclayKernel !== hook) return; // a later start owns the page now
		setKernelFollower(null);
		delete globalThis.__cozyclayKernel;
		appContext.kernelStage = null;
	};
}
