import { useEffect } from "react";
import { useThree } from "@react-three/fiber";
import * as THREE from "three";
import { GIZMO_LAYER } from "./dualview.jsx";
import { WORLD } from "./world-scale.js";
import { createFinish } from "./stage-finish.js";

const CAPTURE_W = 1920;
const CAPTURE_H = 1080;
// How far the deck runs in an EXPORTED frame. The viewport fades it out at
// 18..54 m to keep the working view clean; a blocking frame needs the far edge
// to survive, so the falloff starts later and ends further away, letting the
// floor resolve into a horizon instead of dissolving into the background.
//
// Both values stay inside the shot camera's far plane (WORLD.cameraFar):
// geometry past it is clipped, so a fog range that ended beyond it would cut
// the deck off mid-fade and the horizon would be lost.
const CAPTURE_FOG_NEAR = WORLD.horizon.near;
const CAPTURE_FOG_FAR = WORLD.horizon.far;

/** What a camera draws of a scene, as WebGLRenderer.compile walks it. The lights come from the scene itself. */
const inView = (scene, camera) => ({
	// A thing whose material is none, such as a bare colour, is not drawn either.
	traverse: visit => scene.traverseVisible(node => { if (node.layers.test(camera.layers) && [node.material ?? []].flat().every(surface => surface?.isMaterial)) visit(node); }),
	traverseVisible() {},
});

/** Offscreen aspect-aware read-back, always from the shot camera. */
export function CaptureRig({ apiRef, camRef, width = CAPTURE_W, height = CAPTURE_H }) {
	const { gl, scene } = useThree();
	useEffect(() => {
		// Export attempts are sequential, so an attempt can return its GPU and CPU
		// resources to this small idle pool for the next request at the same size.
		// The pool belongs to one rig and is invalidated when that rig unmounts.
		const EXPORT_POOL_LIMIT = 4;
		// The frame pass of the finish, shared by every capture of this rig; the look is the Studio's
		// view setting (stage-finish-view.jsx puts it on scene.userData.finishLook). The rig and each capture it made
		// hold it: an export still in flight when the editor resizes keeps drawing through it, and the last holder frees it.
		const finish = createFinish();
		let holders = 1;
		let rigClosed = false;
		const exportPool = [];
		const release = () => { holders -= 1; if (holders === 0) finish.dispose(); };
		const disposeResource = (resource) => {
			resource.target.dispose();
			resource.canvasTarget?.dispose();
			resource.preciseTarget?.dispose();
			resource.canvasTarget = null;
			resource.preciseTarget = null;
		};
		const trimExportPool = () => {
			while (exportPool.length > EXPORT_POOL_LIMIT) disposeResource(exportPool.shift());
		};
		const takeResource = (width, height) => {
			const index = exportPool.findIndex(resource => resource.width === width && resource.height === height);
			if (index < 0) return null;
			return exportPool.splice(index, 1)[0];
		};
		// Each attempt owns its target independently of the live output size.
		// Resizing the editor cannot dispose an in-flight export's resources.
		function createExportCapture({ width, height }) {
			const resource = takeResource(width, height) ?? {
				width,
				height,
				target: new THREE.WebGLRenderTarget(width, height, {
					colorSpace: THREE.SRGBColorSpace,
					samples: 4,
				}),
				canvasTarget: null,
				preciseTarget: null,
				buffer: null,
				preciseBuffer: null,
			};
			const { target } = resource;
			// The look-off beauty draw's own target, made on first use. three tone-maps and encodes in the material
			// only on the canvas and on a target flagged isXRRenderTarget (WebGLPrograms.js; the finish uses the same
			// flag), so a draw into this one is the canvas's draw: its tone curve at the stage's exposure, with no
			// light scaled to stand in for it. RGBA8 by name: the material has encoded already, and the samples and
			// the texture they resolve into must be one format.
			const asCanvas = () => (resource.canvasTarget ??= Object.assign(new THREE.WebGLRenderTarget(width, height, { colorSpace: THREE.SRGBColorSpace, samples: 4, internalFormat: "RGBA8" }), { isXRRenderTarget: true }));
			// A data pass that asks for its precision (render-passes.js, { precise: true }) is drawn into a half-float target
			// and read back as half floats: 8 bits hold 256 steps, and a depth plate is made from more (depth-plate.js).
			const asPrecise = () => (resource.preciseTarget ??= new THREE.WebGLRenderTarget(width, height, { type: THREE.HalfFloatType, colorSpace: THREE.LinearSRGBColorSpace, samples: 4 }));
			// `later`: the pixels are fetched when the answer is called, so that several frames can be drawn meanwhile.
			const waiting = new Set();
			const drop = buffer => { waiting.delete(buffer); gl.getContext().deleteBuffer(buffer); };
			const readLater = (from, pixels) => {
				const context = gl.getContext(), buffer = context.createBuffer();
				waiting.add(buffer);
				context.bindBuffer(context.PIXEL_PACK_BUFFER, buffer);
				try {
					context.bufferData(context.PIXEL_PACK_BUFFER, pixels.byteLength, context.STREAM_READ);
					gl.readRenderTargetPixels(from, 0, 0, width, height, 0);
				} finally { context.bindBuffer(context.PIXEL_PACK_BUFFER, null); }
				return () => {
					context.bindBuffer(context.PIXEL_PACK_BUFFER, buffer);
					try { context.getBufferSubData(context.PIXEL_PACK_BUFFER, 0, pixels); }
					finally { context.bindBuffer(context.PIXEL_PACK_BUFFER, null); drop(buffer); }
					return pixels;
				};
			};
			let held = true;
			holders += 1;
			return {
				scene,
				// whether this renderer can draw into and read back a half-float target (render({ precise: true }))
				precise: gl.extensions.has("EXT_color_buffer_float") || gl.extensions.has("EXT_color_buffer_half_float"),
				dispose: () => {
					if (!held) return;
					held = false;
					for (const buffer of waiting) drop(buffer);
					if (rigClosed) disposeResource(resource);
					else { exportPool.push(resource); trimExportPool(); }
					release();
				},
				/** Has the shaders of another stage built, as a frame of this size needs them. `drawn`: also the ones a draw makes itself. */
				build(stage, cam, drawn = false) {
					const previous = gl.getRenderTarget();
					gl.setRenderTarget(asCanvas());
					try { if (drawn) gl.render(stage, cam); else gl.compile(stage, cam); }
					finally { gl.setRenderTarget(previous); }
				},
				render({ precise = false, inspect, measureOnly = false, first = false, later = false } = {}) {
					const cam = camRef.current?.clone();
					if (!cam) return null;
					// the transform gizmo is UI: it never reaches an exported frame
					cam.layers.disable(GIZMO_LAYER);
					cam.layers.mask |= scene.userData.layers ?? 0;
					// A view offset (a crop of a wider frustum) already fixes the aspect.
					if (!cam.view?.enabled) cam.aspect = width / height;
					cam.updateProjectionMatrix();
					// A geometry query needs the same camera and animated transforms,
					// but no GPU draw, pixel readback, canvas or image encoding.
					if (measureOnly) {
						scene.updateMatrixWorld();
						cam.updateMatrixWorld();
						return inspect(scene, cam);
					}
					const previous = gl.getRenderTarget();
					// The viewport's fog dissolves the deck into the background by ~54 m
					// so the working view has no horizon to distract from blocking. An
					// exported frame wants the opposite: the horizon IS the vanishing
					// point, and without it the floor has no far edge to read depth
					// against. Push the falloff back for this draw only, then restore
					// it so the viewport is untouched. Haze (stage.lighting.fog, set by
					// StageAtmosphere) is part of the look, so it brings its own range.
					const fog = scene.fog;
					const fogNear = fog?.near;
					const fogFar = fog?.far;
					const look = scene.userData.stageCapture;
					if (fog) {
						fog.near = look?.fog?.near ?? CAPTURE_FOG_NEAR;
						fog.far = look?.fog?.far ?? CAPTURE_FOG_FAR;
					}
					// three tone-maps only the canvas, never a plain render target. An export is the viewport's picture
					// either way: with the look on the finish (stage-finish.js) draws the frame as the canvas does, tone
					// curve and exposure included; with it off the frame is drawn into a target three treats as the
					// canvas. A pass (render-passes.js, an override material) is data, drawn as is into the plain target.
					const finishLook = scene.overrideMaterial ? null : scene.userData.finishLook ?? null;
					const drawn = precise ? asPrecise() : finishLook || scene.overrideMaterial ? target : asCanvas();
					const pixels = precise ? (resource.preciseBuffer ??= new Uint16Array(width * height * 4)) : (resource.buffer ??= new Uint8Array(width * height * 4));
					const unfit = scene.userData.pixels?.(gl, height), passes = precise || scene.overrideMaterial ? null : scene.userData.passes;
					try {
						if (finishLook) finish.render(gl, scene, cam, target, finishLook);
						else if (!passes?.(cam, drawn, width, height)) {
							gl.setRenderTarget(drawn);
							// A draw waits for each new shader in turn. Asked for all at once, the driver builds them side by side.
							if (first && !scene.overrideMaterial) gl.compile(inView(scene, cam), cam, scene);
							gl.render(scene, cam);
						}
						const read = later && readLater(drawn, pixels);
						if (!later) gl.readRenderTargetPixels(drawn, 0, 0, width, height, pixels);
						inspect?.(scene, cam);
						if (later) return read;
					} finally {
						unfit?.();
						gl.setRenderTarget(previous);
						if (fog) {
							fog.near = fogNear;
							fog.far = fogFar;
						}
					}
					return pixels;
				},
			};
		}
		const api = { ...createExportCapture({ width, height }), createExportCapture };
		apiRef.current = api;
		return () => {
			rigClosed = true;
			if (apiRef.current === api) apiRef.current = null;
			api.dispose();
			while (exportPool.length) disposeResource(exportPool.pop());
			release();
		};
	}, [gl, scene, camRef, apiRef, width, height]);
	return null;
}
