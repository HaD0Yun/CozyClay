import { MeshBasicMaterial } from "three";

const key = "cozyclay.scene-sketch.v1";

export function readSketch(storage) {
	try {
		const saved = JSON.parse(storage.getItem(key));
		if (Number.isFinite(saved?.width) && saved.width >= .5 && saved.width <= 2.5) {
			const paint = Number.isFinite(saved.paint) && saved.paint >= 0 && saved.paint <= 1 ? saved.paint : 0;
			return { enabled: saved.enabled === true, width: saved.width, paint };
		}
	} catch { /* Storage can be disabled. */ }
	return { enabled: false, width: 1, paint: 0 };
}

export function saveSketch(sketch, storage) {
	try { storage.setItem(key, JSON.stringify(sketch)); } catch { /* Session only. */ }
}

// Keep the surface paint and pattern, without lights, reflections or fog.
// Procedural art can provide a flat swatch or branch on a cozySketch uniform.
export function createSketchColors() {
	const cache = new Map(), cleanups = new Set(), colorState = new WeakMap();
	function release({ target }) {
		target.removeEventListener("dispose", release);
		cache.get(target)?.dispose();
		cache.delete(target);
	}
	function paint(source, uniforms) {
		if (!source) return source;
		const swatch = source.userData.sketchColor;
		if (swatch == null) {
			const sketch = source.uniforms?.cozySketch;
			if (sketch && !uniforms.has(sketch)) {
				uniforms.set(sketch, sketch.value);
				sketch.value = true;
			}
			if (!(source.isMeshStandardMaterial || source.isMeshBasicMaterial || source.isMeshLambertMaterial ||
				source.isMeshPhongMaterial || source.isMeshToonMaterial || source.isMeshMatcapMaterial)
				|| source.transmission > 0 || source.userData.cozyGlass) return source;
		}
		let flat = cache.get(source);
		if (!flat) {
			flat = new MeshBasicMaterial({ toneMapped: false, fog: false });
			cache.set(source, flat);
			source.addEventListener("dispose", release);
		}
		const color = swatch ?? source.color, priorColor = colorState.get(flat);
		// Sketch runs once for every visible pane and capture pass. Avoid parsing
		// the same hex/number on every pass, while still following a material's
		// in-place Color changes without keeping a stale swatch.
		if (color?.isColor) {
			if (priorColor?.object !== color || !flat.color.equals(color)) {
				flat.color.copy(color);
				colorState.set(flat, { object: color });
			}
		} else if (priorColor?.value !== color || priorColor?.object) {
			flat.color.set(color);
			colorState.set(flat, { value: color });
		}
		if (flat.opacity !== source.opacity) flat.opacity = source.opacity;
		if (flat.visible !== source.visible) flat.visible = source.visible;
		for (const prop of ["map", "alphaMap", "vertexColors", "side", "transparent", "alphaTest", "colorWrite", "depthWrite", "depthTest", "wireframe"]) {
			let next = source[prop];
			if (swatch != null && prop === "map") next = null;
			if (swatch != null && prop === "vertexColors") next = false;
			if (next === undefined || flat[prop] === next) continue;
			flat[prop] = next;
			flat.needsUpdate = true;
		}
		return flat;
	}
	return {
		draw(renderer, scene, camera) {
			const changed = [], uniforms = new Map();
			const paintOnce = material => paint(material, uniforms);
			try {
				scene.traverseVisible(node => {
					if (!node.isMesh || !node.layers.test(camera.layers)) return;
					const original = node.material;
					const material = Array.isArray(original) ? original.map(paintOnce) : paintOnce(original);
					if (material === original) return;
					changed.push([node, original]);
					node.material = material;
				});
				renderer.render(scene, camera);
			} finally {
				for (const [node, original] of changed) node.material = original;
				for (const [uniform, value] of uniforms) uniform.value = value;
			}
		},
		// The viewport and capture rig each allocate their own frame buffers.
		// Return those too when the style is disabled, even on an idle stage.
		onDispose(cleanup) {
			cleanups.add(cleanup);
			return () => cleanups.delete(cleanup);
		},
		dispose() {
			for (const cleanup of cleanups) cleanup();
			cleanups.clear();
			for (const target of cache.keys()) release({ target });
		},
	};
}
