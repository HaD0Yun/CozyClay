import * as THREE from "three";
import { FullScreenQuad } from "three/examples/jsm/postprocessing/Pass.js";
import { GIZMO_LAYER, POSER_LAYER } from "./dualview.jsx";
import { createFinish } from "./stage-finish.js";

// The finished picture onto the canvas with the depth of its draw, so the editor furniture drawn after it is hidden where the set is in front.
const COMPOSITE = new THREE.ShaderMaterial({
	vertexShader: "varying vec2 vUv;\nvoid main() { vUv = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }",
	fragmentShader: "uniform sampler2D tColor;\nuniform sampler2D tDepth;\nvarying vec2 vUv;\nvoid main() {\n\tgl_FragColor = texture2D( tColor, vUv );\n\tgl_FragDepth = texture2D( tDepth, vUv ).x;\n\t#include <colorspace_fragment>\n}",
	uniforms: { tColor: { value: null }, tDepth: { value: null } },
	depthFunc: THREE.AlwaysDepth, toneMapped: false,
});

/** A pane's draw with the look: the set through the finish into the current viewport of the canvas, then the UI layers as they are. */
export function createViewFinish() {
	const finish = createFinish(), quad = new FullScreenQuad(COMPOSITE);
	function draw(gl, scene, camera, look, width, height) {
		const output = finish.viewTarget(width, height, look);
		const mask = camera.layers.mask, autoClear = gl.autoClear, background = scene.background, before = scene.onBeforeRender, after = scene.onAfterRender, shadowAuto = gl.shadowMap.autoUpdate;
		try {
			camera.layers.disable(GIZMO_LAYER);
			camera.layers.disable(POSER_LAYER);
			COMPOSITE.uniforms.tDepth.value = finish.render(gl, scene, camera, output, look);
			COMPOSITE.uniforms.tColor.value = output.texture;
			gl.autoClear = false;
			quad.render(gl);
			camera.layers.mask = mask & ((1 << GIZMO_LAYER) | (1 << POSER_LAYER));
			if (!camera.layers.mask) return;
			// no backdrop over the finished picture (stage-sky.jsx's hook would put one back)
			scene.background = null;
			scene.onBeforeRender = () => {};
			scene.onAfterRender = () => {};
			gl.shadowMap.autoUpdate = false;
			gl.render(scene, camera);
		} finally {
			camera.layers.mask = mask;
			gl.autoClear = autoClear;
			scene.background = background;
			scene.onBeforeRender = before;
			scene.onAfterRender = after;
			gl.shadowMap.autoUpdate = shadowAuto;
		}
	}
	function dispose() { finish.dispose(); quad.dispose(); }
	return { draw, dispose };
}
