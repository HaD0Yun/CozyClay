// Runs in the real Studio via DevTools. Isolate the imported object from other
// props and editor handles, then sample the same kernel output as the export.
async function pixels(renderer, back) {
	const view = globalThis.__cozyclayKernelView;
	const object = view.state().doc.scene.objects.filter(o => o.renderer === renderer).at(-1);
	const { openCapture } = await import("/src/kernel/capture-kernel.js");
	const scene = {
		id: "s", stage: { characters: [], floor: false },
		objects: [{ ...object, x: 0, y: 0, z: 0, rot: 0 }],
	};
	const held = await openCapture({ scenes: { activeSceneId: "s", scenes: [scene] } });
	try {
		// Place the eye at half height and keep the projected size constant on resize.
		const distance = object.height * (renderer === "mesh" ? 2.5 : 2.55 / 1.8);
		const camera = {
			position: [0, object.height / 2, back ? -distance : distance],
			quaternion: back ? [0, 1, 0, 0] : [0, 0, 0, 1], fov: 45,
		};
		const { data } = await held.draw({ camera, width: 128, height: 128, pass: "color", toon: false });
		// Capture returns RGBA pixels, bottom row first.
		const rgb = (x, y) => [...data.slice((y * 128 + x) * 4, (y * 128 + x) * 4 + 3)];
		return { center: rgb(64, 64), top: rgb(64, 90), bottom: rgb(64, 38), border: rgb(40, 90), outside: rgb(10, 90) };
	} finally {
		held.close();
	}
}

export const assetCapture = (renderer, back = false) => `(${pixels})(${JSON.stringify(renderer)}, ${back})`;
