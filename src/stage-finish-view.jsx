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

/** The editor's own marks over a picture that is there already. */
function drawMarks(gl, scene, camera, mask) {
	camera.layers.mask = mask & ((1 << GIZMO_LAYER) | (1 << POSER_LAYER));
	if (!camera.layers.mask) return;
	const background = scene.background, before = scene.onBeforeRender, after = scene.onAfterRender, autoClear = gl.autoClear, shadowAuto = gl.shadowMap.autoUpdate;
	try {
		// no backdrop over the finished picture (stage-sky.jsx's hook would put one back)
		scene.background = null;
		scene.onBeforeRender = () => {};
		scene.onAfterRender = () => {};
		gl.autoClear = gl.shadowMap.autoUpdate = false;
		gl.render(scene, camera);
	} finally {
		Object.assign(scene, { background, onBeforeRender: before, onAfterRender: after });
		gl.autoClear = autoClear;
		gl.shadowMap.autoUpdate = shadowAuto;
	}
}

/** A pane's draw of a scene that has passes of its own (scene-page.js). They keep no depth, so the marks lie over all of it. `x`, `y` is its corner on the canvas, from below. */
export function drawPasses(gl, scene, camera, width, height, x, y) {
	const ratio = gl.getPixelRatio(), { mask } = camera.layers, unfit = scene.userData.pixels?.(gl, height, x * ratio, y * ratio);
	try {
		camera.layers.disable(GIZMO_LAYER);
		camera.layers.disable(POSER_LAYER);
		if (!scene.userData.passes(camera, null, width, height)) return false;
		gl.clearDepth();
		drawMarks(gl, scene, camera, mask);
		return true;
	} finally {
		unfit?.();
		camera.layers.mask = mask;
	}
}

/** A pane's plain draw, with pixels counted as the scene's page counts them (page-pixels.js). `y` is from below. */
export function drawFitted(gl, scene, camera, { x, h }, y) {
	const ratio = gl.getPixelRatio(), unfit = scene.userData.pixels?.(gl, h * ratio, x * ratio, y * ratio);
	const { mask } = camera.layers;
	camera.layers.mask |= scene.userData.layers ?? 0;
	try { gl.render(scene, camera); } finally {
		camera.layers.mask = mask;
		unfit?.();
	}
}

/** A pane's draw with the look: the set through the finish into the current viewport of the canvas, then the UI layers as they are. */
export function createViewFinish() {
	const finish = createFinish(), quad = new FullScreenQuad(COMPOSITE);
	function draw(gl, scene, camera, look, width, height) {
		const output = finish.viewTarget(width, height, look);
		const mask = camera.layers.mask, autoClear = gl.autoClear;
		try {
			camera.layers.disable(GIZMO_LAYER);
			camera.layers.disable(POSER_LAYER);
			COMPOSITE.uniforms.tDepth.value = finish.render(gl, scene, camera, output, look);
			COMPOSITE.uniforms.tColor.value = output.texture;
			gl.autoClear = false;
			quad.render(gl);
			drawMarks(gl, scene, camera, mask);
		} finally {
			camera.layers.mask = mask;
			gl.autoClear = autoClear;
		}
	}
	function dispose() { finish.dispose(); quad.dispose(); }
	return { draw, dispose };
}
