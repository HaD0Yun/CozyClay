import { FramebufferTexture, ShaderMaterial, Vector2 } from "three";
import { FullScreenQuad } from "three/examples/jsm/postprocessing/Pass.js";

/**
 * A small pane kept as a picture while the view behind it moves on a machine that falls behind: the view's own draw
 * covers the whole canvas, and drawing the set again for the pane costs as much as the view.
 */
export function createHeldPane(gl) {
	const material = new ShaderMaterial({
		vertexShader: "varying vec2 vUv;\nvoid main() { vUv = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }",
		fragmentShader: "uniform sampler2D tPane;\nvarying vec2 vUv;\nvoid main() { gl_FragColor = vec4( texture2D( tPane, vUv ).rgb, 1.0 ); }",
		uniforms: { tPane: { value: null } }, depthTest: false, depthWrite: false, toneMapped: false,
	});
	const quad = new FullScreenQuad(material), corner = new Vector2();
	let picture = null;
	const drop = () => { picture?.dispose(); picture = null; };
	return {
		drop,
		/** Keep what the canvas shows in this pane: CSS pixels, from the canvas' top left corner. */
		keep({ x, y, w, h }, canvasHeight) {
			drop();
			const ratio = gl.getPixelRatio();
			picture = new FramebufferTexture(Math.round(w * ratio), Math.round(h * ratio));
			gl.copyFramebufferToTexture(picture, corner.set(Math.round(x * ratio), Math.round((canvasHeight - y - h) * ratio)));
		},
		/** Put the kept picture back; false when there is none. */
		paint({ x, y, w, h }, canvasHeight) {
			if (!picture) return false;
			const { autoClear } = gl;
			gl.setScissor(x, canvasHeight - y - h, w, h);
			gl.setViewport(x, canvasHeight - y - h, w, h);
			gl.autoClear = false;
			material.uniforms.tPane.value = picture;
			quad.render(gl);
			gl.autoClear = autoClear;
			return true;
		},
		dispose() { drop(); material.dispose(); quad.dispose(); },
	};
}
