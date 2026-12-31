import { Color, DataUtils } from "three";
import { builtinEnvironmentPixels } from "../stage-hdr-builtins.js";
import { textureOf } from "../stage-hdr-texture.js";
import { sceneMaterials } from "./material.js";

// Cache just the procedural pixels. Each open revision owns its texture.
let studioPixels;

// One cache per open file. Geometry explicitly shared by consecutive modules
// must survive a failed edit, a superseded import and the previous GPU frame.
export function sourceResources(pool) {
	const held = new Set();
	const makeMaterial = sceneMaterials(), materials = new Set();

	// A frame can swap a material off a mesh before a live edit replaces
	// the module. That material still owns a GPU program and texture.
	function material(color, options) {
		const surface = makeMaterial(color, options);
		materials.add(surface);
		return surface;
	}

	// A latitude gradient uses the same HDR background path as native maps.
	// It has no geometry to pick, clip, include in depth, or cast shadows.
	let skyMap, environment;
	function sky(scene, horizon, zenith, ground = horizon) {
		const width = 512, height = 256, stride = width * 4;
		const data = new Uint16Array(stride * height);
		const middle = new Color(horizon), top = new Color(zenith), bottom = new Color(ground);
		const color = new Color();
		for (let row = 0; row < height; row++) {
			const y = Math.sin(Math.PI * ((row + .5) / height - .5)), start = row * stride;
			color.copy(middle).lerp(y > 0 ? top : bottom, Math.sqrt(Math.abs(y)));
			data.set([color.r, color.g, color.b, 1].map(DataUtils.toHalfFloat), start);
			for (let n = 4; n < stride; n *= 2) data.copyWithin(start + n, start, start + n);
		}
		return hang(scene, { width, height, data });
	}
	function hang(scene, picture) {
		skyMap?.dispose();
		skyMap = scene.background = textureOf(picture);
		return skyMap;
	}
	/** The pictures of what surrounds a scene: one to see, one to be lit by. */
	function surround(scene, { backdrop, reflected }) {
		hang(scene, backdrop);
		environment?.dispose();
		scene.environment = environment = textureOf(reflected);
	}

	function studio(scene, intensity = 1.5, rotation = 0) {
		if (!Number.isFinite(intensity) || intensity < 0 || !Number.isFinite(rotation)) {
			throw new RangeError("studio needs a nonnegative intensity and a rotation in radians");
		}
		if (!environment) {
			const width = 512, height = 256;
			studioPixels ??= Uint16Array.from(builtinEnvironmentPixels("builtin:studio-softbox", width, height), DataUtils.toHalfFloat);
			environment = textureOf({ width, height, data: studioPixels.slice() });
		}
		scene.environment = environment;
		scene.environmentIntensity = intensity;
		scene.environmentRotation.set(0, rotation, 0);
		return environment;
	}

	function geometry(key, build) {
		if (typeof key !== "string" || !key || typeof build !== "function") throw new TypeError("geometry needs a name and a factory");
		// Closed-over values are the author's part of the key. A code edit to
		// the builder itself always invalidates its output.
		const id = JSON.stringify([key, build.toString()]);
		let entry = pool.get(id);
		if (!entry) {
			const shape = build();
			if (!shape?.isBufferGeometry) throw new TypeError("geometry must build a THREE.BufferGeometry");
			entry = { id, shape, refs: 0 };
			pool.set(id, entry);
		}
		if (!held.has(entry)) { held.add(entry); entry.refs++; }
		return entry.shape;
	}

	/** `beside`: the textures a scene drew into, and what it drew there that is no part of the scene (scene-page.js). */
	function dispose(scene, bindings, beside) {
		const resources = new Set();
		if (environment) resources.add(environment);
		if (skyMap) resources.add(skyMap);
		function collectMaterial(surface) {
			if (!surface || resources.has(surface)) return;
			resources.add(surface);
			for (const value of Object.values(surface)) if (value?.isTexture) resources.add(value);
			for (const uniform of Object.values(surface.uniforms ?? {})) if (uniform?.value?.isTexture) resources.add(uniform.value);
		}
		function collect(node) {
			if (node.isLight && node.shadow) resources.add(node.shadow);
			// A mirror keeps the texture it draws into to itself.
			const drawnInto = typeof node.getRenderTarget === "function" && node.getRenderTarget();
			if (drawnInto?.isRenderTarget) resources.add(drawnInto);
			if (node.isInstancedMesh) resources.add(node);
			if (node.geometry) resources.add(node.geometry);
			if (Array.isArray(node.material)) node.material.forEach(collectMaterial);
			else collectMaterial(node.material);
		}
		materials.forEach(collectMaterial);
		materials.clear();
		if (scene) {
			if (scene.background?.isTexture) resources.add(scene.background);
			if (scene.environment?.isTexture) resources.add(scene.environment);
			scene.traverse(collect);
			for (const root of bindings.values()) root.content.traverse(collect);
		}
		for (const target of beside?.targets ?? []) resources.add(target);
		for (const root of beside?.drawn ?? []) {
			if (root === scene) continue;
			if (root.background?.isTexture) resources.add(root.background);
			if (root.environment?.isTexture) resources.add(root.environment);
			root.traverse(collect);
		}
		for (const surface of beside?.surfaces ?? []) {
			if (surface?.isMaterial) collectMaterial(surface);
			else if (surface?.isBufferGeometry) resources.add(surface);
		}
		for (const set of [beside?.targets, beside?.drawn, beside?.surfaces]) set?.clear();
		for (const entry of held) {
			if (--entry.refs) resources.delete(entry.shape);
			else {
				pool.delete(entry.id);
				resources.add(entry.shape);
			}
		}
		held.clear();
		for (const resource of resources) resource.dispose?.();
	}
	return { geometry, material, studio, sky, surround, dispose };
}
