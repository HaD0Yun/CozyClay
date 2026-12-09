import { useEffect } from "react";
import { useThree } from "@react-three/fiber";
import * as THREE from "three";
import { GIZMO_LAYER } from "./dualview.jsx";
import { withFaded } from "./capture-fade.js";
import { WORLD } from "./world-scale.js";
import { createFinish } from "./stage-finish.js";

export const CAPTURE_W = 1920;
export const CAPTURE_H = 1080;
export const MCP_CAPTURE_W = 640;
export const MCP_CAPTURE_H = 360;
// How far the deck runs in an EXPORTED frame. The viewport fades it out at
// 18..54 m to keep the working view clean; a blocking frame needs the far edge
// to survive, so the falloff starts later and ends further away, letting the
// floor resolve into a horizon instead of dissolving into the background.
//
// Both values stay inside the shot camera's far plane (WORLD.cameraFar):
// geometry past it is clipped, so a fog range that ended beyond it would cut
// the deck off mid-fade and the horizon would be lost.
export const CAPTURE_FOG_NEAR = WORLD.horizon.near;
export const CAPTURE_FOG_FAR = WORLD.horizon.far;

/** Offscreen aspect-aware read-back, always from the shot camera. */
export function CaptureRig({ apiRef, camRef, width = CAPTURE_W, height = CAPTURE_H }) {
	// QA hook: how often a capture asked this three.js picture rig to draw, by kind (`globalThis.__cozyclayRigCalls`). The
	// page's stills and captures are the kernel's (src/kernel/capture-kernel.js); a call here is a path still on the rig.
	const rigCall = (kind) => {
		const calls = (globalThis.__cozyclayRigCalls ??= {});
		calls[kind] = (calls[kind] ?? 0) + 1;
	};
	const { gl, scene } = useThree();
	useEffect(() => {
		// The frame pass of the finish, shared by every capture of this rig; the look is the Studio's
		// view setting (stage-finish-view.jsx puts it on scene.userData.finishLook). The rig and each capture it made
		// hold it: an export still in flight when the editor resizes keeps drawing through it, and the last holder frees it.
		const finish = createFinish();
		let holders = 1;
		const release = () => { holders -= 1; if (holders === 0) finish.dispose(); };
		// Each attempt owns its target independently of the live output size.
		// Resizing the editor cannot dispose an in-flight export's resources.
		// `camera` makes the camera of each render: a clone of the shot camera unless a caller
		// (renderView) brings its own; the shot camera itself is never moved.
		function createExportCapture({ width, height }, camera = () => camRef.current?.clone()) {
			const target = new THREE.WebGLRenderTarget(width, height, {
				colorSpace: THREE.SRGBColorSpace,
				samples: 4,
			});
			// The look-off beauty draw's own target, made on first use. three tone-maps and encodes in the material
			// only on the canvas and on a target flagged isXRRenderTarget (WebGLPrograms.js; the finish uses the same
			// flag), so a draw into this one is the canvas's draw: its tone curve at the stage's exposure, with no
			// light scaled to stand in for it. RGBA8 by name: the material has encoded already, and the samples and
			// the texture they resolve into must be one format.
			let canvasTarget = null;
			const asCanvas = () => (canvasTarget ??= Object.assign(new THREE.WebGLRenderTarget(width, height, { colorSpace: THREE.SRGBColorSpace, samples: 4, internalFormat: "RGBA8" }), { isXRRenderTarget: true }));
			const buffer = new Uint8Array(width * height * 4);
			// A data pass that asks for its precision (render-passes.js, { precise: true }) is drawn into a half-float target
			// and read back as half floats: 8 bits hold 256 steps, and a depth plate is made from more (depth-plate.js).
			let preciseTarget = null, preciseBuffer = null;
			const asPrecise = () => (preciseTarget ??= new THREE.WebGLRenderTarget(width, height, { type: THREE.HalfFloatType, colorSpace: THREE.LinearSRGBColorSpace, samples: 4 }));
			let held = true;
			holders += 1;
			return {
				scene,
				// whether this renderer can draw into and read back a half-float target (render({ precise: true }))
				precise: gl.extensions.has("EXT_color_buffer_float") || gl.extensions.has("EXT_color_buffer_half_float"),
				dispose: () => { if (!held) return; held = false; target.dispose(); canvasTarget?.dispose(); preciseTarget?.dispose(); release(); },
				render({ precise = false } = {}) {
					rigCall(precise ? "render-precise" : scene.overrideMaterial ? "render-pass" : "render");
					const cam = camera();
					if (!cam) return null;
					// the transform gizmo is UI: it never reaches an exported frame
					cam.layers.disable(GIZMO_LAYER);
					// QA hook: the layer mask the export camera actually renders
					// with — the browser suite asserts GIZMO_LAYER (the gizmo AND
					// the selection cage) is never in it.
					window.__captureCameraMask = cam.layers.mask;
					// A view offset (a crop of a wider frustum) already fixes the aspect.
					if (!cam.view?.enabled) cam.aspect = width / height;
					cam.updateProjectionMatrix();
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
					const pixels = precise ? (preciseBuffer ??= new Uint16Array(width * height * 4)) : buffer;
					try {
						if (finishLook) finish.render(gl, scene, cam, target, finishLook);
						else {
							gl.setRenderTarget(drawn);
							gl.render(scene, cam);
						}
						gl.readRenderTargetPixels(drawn, 0, 0, width, height, pixels);
					} finally {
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
		// verify_result's own views (motion3/views.js): one read-back from a camera at eye, a vertical fov, fade drawn see-through.
		// view.within(scene, shoot) is a caller's own pass (studio-closeup.js): it stages the scene, then shoot(cam) reads back
		// each of its cameras { eye, quaternion, fovDeg, near, far }; it must put the scene back before it returns.
		function renderView(view) {
			rigCall(view.within ? "view-within" : "view");
			let at = view;
			const own = createExportCapture(view.output, () => {
				const source = camRef.current;
				if (!source) return null;
				const cam = source.clone();
				cam.clearViewOffset();
				cam.position.set(...at.eye);
				cam.quaternion.set(...at.quaternion);
				cam.fov = at.fovDeg;
				if (at.near) { cam.near = at.near; cam.far = at.far; }
				return cam;
			});
			try { return view.within ? view.within(scene, cam => { at = cam; return own.render(); }) : withFaded(scene, view.fade, own.render); } finally { own.dispose(); }
		}
		const api = { ...createExportCapture({ width, height }), createExportCapture, renderView };
		apiRef.current = api;
		if (width === MCP_CAPTURE_W && height === MCP_CAPTURE_H) {
			window.__cozyclayMcpCaptureReady = true;
			window.dispatchEvent(new Event("cozyclay:mcp-capture-ready"));
		}
		// QA hook: run one real export render and report what the capture
		// camera saw — the layer mask plus an amber scan of the output
		// frame (the selection cage's warm tone). Lets the suite prove the
		// deliverable frame stays free of editor furniture without driving
		// the whole generation form.
		window.__captureFrame = () => {
			const buffer = apiRef.current?.render() ?? null;
			if (!buffer) return null;
			let amber = 0;
			for (let i = 0; i < buffer.length; i += 4) {
				const r = buffer[i];
				const g = buffer[i + 1];
				const b = buffer[i + 2];
				if (r >= 180 && g >= 165 && g - b >= 35) amber++;
			}
			return { layersMask: window.__captureCameraMask ?? 0, amber, pixels: buffer.length / 4 };
		};
		return () => {
			if (apiRef.current === api) apiRef.current = null;
			if (width === MCP_CAPTURE_W && height === MCP_CAPTURE_H) window.__cozyclayMcpCaptureReady = false;
			api.dispose();
			release();
		};
	}, [gl, scene, camRef, apiRef, width, height]);
	return null;
}
