import { PerspectiveCamera } from "three";
import { draftTools } from "./draft.js";
import { sceneLight } from "./scene-light.js";
import { sourceResources } from "./source-resources.js";

const PAINTS = [{}, { grain: 0.1 }, { grain: 0.1, mottle: 0x808080 }, { side: 2 }, { transparent: true, opacity: 0.5 }];
// Materials hold their shaders. These stay, so that a scene that needs the same ones finds them built.
let kept = null;

/**
 * While the page waits for its first scene: build what nearly every scene written with the helpers asks for, the
 * tables of the daylight and the shaders of light() and mat(), with a clear and a hazy sky. Nothing of it is shown. `used` is aborted when somebody uses the page.
 */
export async function warmUp(rig, wait, used) {
	if (kept || used?.aborted || !rig?.createExportCapture) return;
	kept = [];
	for (const haze of [undefined, 100]) {
		if (used?.aborted) return;
		const resources = sourceResources(new Map()), { scene, box, mat } = draftTools(resources.material), lit = sceneLight(scene, resources.surround);
		lit.light({ haze });
		const boxes = PAINTS.map((paint, i) => box(scene, [1, 1, 1], mat("#888888", 0.75, 0, paint), i * 2, 0, 0));
		lit.finish();
		const camera = new PerspectiveCamera(40, 16 / 9, 0.1, 100), target = rig.createExportCapture({ width: 32, height: 18 });
		camera.position.set(4, 2, 12);
		try {
			target.build(scene, camera);
			await wait();
			if (!used?.aborted) target.build(scene, camera, true);
		} finally { target.dispose(); }
		kept.push(...boxes.map(node => node.material));
		for (const node of boxes) node.geometry.dispose();
		scene.traverse(node => { if (node.isLight) node.shadow?.dispose(); });
		scene.background.dispose();
		scene.environment.dispose();
	}
}
