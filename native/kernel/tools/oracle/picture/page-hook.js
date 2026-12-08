// Evaluated in the Studio page by run-js.mjs (never imported by the Studio). It wraps the page's own three.js
// renderer so that, while armed, every draw is recorded: the scene as three is about to draw it (objects, geometry,
// materials, textures, lights, camera, fog, background, the renderer's settings: what a port's draw list must hold),
// and, on request, each pass's target read back (the per-pass traces). Nothing is drawn differently: the wrapper calls
// the original render with the same arguments and only reads.
//   await window.__picture.install()                   once per page load
//   window.__picture.arm({ trace })                    before a capture; disarm() after it
//   await window.__picture.finish()                    -> { calls, dumps } with blob ids replaced by SHA-256 hashes
//   window.__picture.read(hash, at, n)                 -> base64 of a blob's bytes
(() => {
	const P = (window.__picture ??= {});
	let THREE = null, arm = null, nextTemp = 1;
	const pending = new Map(); // temp id -> Uint8Array (a copy)
	const blobs = new Map(); // hash -> Uint8Array
	const geometryCache = new Map(); // uuid -> { key, record }
	const textureCache = new Map(); // uuid -> { version, record }

	const bytesOf = (a) => new Uint8Array(a.buffer.slice(a.byteOffset, a.byteOffset + a.byteLength));
	const blob = (array) => { const id = `tmp:${nextTemp++}`; pending.set(id, bytesOf(array)); return { blob: id, array: array.constructor.name, length: array.length }; };
	const arr = (x) => (x && typeof x.toArray === "function" ? x.toArray() : x);
	const colorOf = (c) => [c.r, c.g, c.b];

	function value(v) {
		if (v === null || v === undefined) return v ?? null;
		const t = typeof v;
		if (t === "number") return Number.isFinite(v) ? v : String(v);
		if (t === "string" || t === "boolean") return v;
		if (t === "function") return { fn: true };
		if (v.isColor) return { color: colorOf(v) };
		if (v.isVector2 || v.isVector3 || v.isVector4 || v.isQuaternion) return { vec: v.toArray() };
		if (v.isEuler) return { euler: [v.x, v.y, v.z, v.order] };
		if (v.isMatrix3 || v.isMatrix4) return { mat: Array.from(v.elements) };
		if (v.isTexture) return { texture: texture(v) };
		if (v.isPlane) return { plane: [...v.normal.toArray(), v.constant] };
		if (ArrayBuffer.isView(v)) return v.length <= 64 ? { array: v.constructor.name, values: Array.from(v) } : blob(v);
		if (Array.isArray(v)) return v.map(value);
		if (v.isObject3D || v.isMaterial || v.isBufferGeometry) return { ref: v.type, id: v.id };
		if (t === "object") { const o = {}; for (const k of Object.keys(v)) { if (k.startsWith("_")) continue; o[k] = value(v[k]); } return o; }
		return String(v);
	}

	function imageRecord(image, tex) {
		if (!image) return null;
		if (image.data && ArrayBuffer.isView(image.data)) return { kind: "data", width: image.width, height: image.height, depth: image.depth ?? 1, data: blob(image.data) };
		const w = image.naturalWidth ?? image.videoWidth ?? image.width, h = image.naturalHeight ?? image.videoHeight ?? image.height;
		if (!w || !h) return { kind: image.constructor?.name ?? "unknown", width: w ?? 0, height: h ?? 0 };
		try {
			const c = document.createElement("canvas"); c.width = w; c.height = h;
			const g = c.getContext("2d", { willReadFrequently: true });
			g.drawImage(image, 0, 0);
			return { kind: image.constructor?.name ?? "image", width: w, height: h, rgba8: blob(g.getImageData(0, 0, w, h).data) };
		} catch (e) { return { kind: image.constructor?.name ?? "image", width: w, height: h, error: String(e?.message ?? e) }; }
	}

	// A texture three made by drawing (a render target's texture: the environment map PMREM makes, a pass target):
	// its texels read back through the GL as floats.
	function readGlTexture(tex) {
		const r = P.renderer; if (!r) return null;
		const gl = r.getContext(), props = r.properties.get(tex), handle = props?.__webglTexture;
		if (!handle || !tex.image?.width) return null;
		const w = tex.image.width, h = tex.image.height, fb = gl.createFramebuffer(), before = gl.getParameter(gl.FRAMEBUFFER_BINDING);
		try {
			gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, handle, 0);
			if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) return { error: "framebuffer incomplete", width: w, height: h };
			const floats = tex.type === THREE.UnsignedByteType ? null : new Float32Array(w * h * 4);
			const out = floats ?? new Uint8Array(w * h * 4);
			gl.readPixels(0, 0, w, h, gl.RGBA, floats ? gl.FLOAT : gl.UNSIGNED_BYTE, out);
			return { kind: "gl", width: w, height: h, rowsBottomUp: true, [floats ? "f32" : "rgba8"]: blob(out) };
		} catch (e) { return { error: String(e?.message ?? e), width: w, height: h }; } finally { gl.bindFramebuffer(gl.FRAMEBUFFER, before); gl.deleteFramebuffer(fb); }
	}

	function texture(t) {
		const hit = textureCache.get(t.uuid);
		if (hit && hit.version === t.version) return hit.record;
		const record = {
			uuid: t.uuid, id: t.id, class: t.constructor?.name, version: t.version, mapping: t.mapping, format: t.format, type: t.type, colorSpace: t.colorSpace,
			wrapS: t.wrapS, wrapT: t.wrapT, magFilter: t.magFilter, minFilter: t.minFilter, anisotropy: t.anisotropy, flipY: t.flipY, generateMipmaps: t.generateMipmaps,
			premultiplyAlpha: t.premultiplyAlpha, unpackAlignment: t.unpackAlignment, repeat: arr(t.repeat), offset: arr(t.offset), center: arr(t.center), rotation: t.rotation,
			matrix: Array.from(t.matrix.elements), isRenderTargetTexture: !!t.isRenderTargetTexture, isDepthTexture: !!t.isDepthTexture, isCubeTexture: !!t.isCubeTexture,
			userData: value(t.userData),
		};
		if (t.isRenderTargetTexture) record.image = readGlTexture(t);
		else if (Array.isArray(t.image)) record.images = t.image.map((i) => imageRecord(i, t));
		else record.image = imageRecord(t.image, t);
		textureCache.set(t.uuid, { version: t.version, record });
		return record;
	}

	function material(m) {
		const out = { id: m.id, uuid: m.uuid, type: m.type, props: {}, defines: value(m.defines ?? null), userData: value(m.userData) };
		for (const k of Object.keys(m)) {
			if (k.startsWith("_") || k === "uuid" || k === "id" || k === "type" || k === "name" || k === "userData" || k === "defines" || k === "uniforms" || k === "vertexShader" || k === "fragmentShader") continue;
			const v = m[k];
			if (typeof v === "function") continue;
			out.props[k] = value(v);
		}
		out.onBeforeCompile = m.onBeforeCompile !== THREE.Material.prototype.onBeforeCompile;
		try { out.programKey = m.customProgramCacheKey(); } catch { out.programKey = null; }
		if (m.isShaderMaterial) { out.uniforms = {}; for (const [k, u] of Object.entries(m.uniforms ?? {})) out.uniforms[k] = value(u?.value); out.vertexShader = m.vertexShader; out.fragmentShader = m.fragmentShader; }
		return out;
	}

	function geometry(g) {
		const key = [g.uuid, ...Object.values(g.attributes).map((a) => a.version ?? 0), g.index?.version ?? -1, g.drawRange.start, g.drawRange.count].join(":");
		const hit = geometryCache.get(g.uuid);
		if (hit && hit.key === key) return hit.record;
		const attributes = {};
		for (const [name, a] of Object.entries(g.attributes)) {
			let array = a.array;
			if (a.isInterleavedBufferAttribute) { array = new a.array.constructor(a.count * a.itemSize); for (let i = 0; i < a.count; i++) for (let j = 0; j < a.itemSize; j++) array[i * a.itemSize + j] = a.getComponent ? a.getComponent(i, j) : [a.getX, a.getY, a.getZ, a.getW][j].call(a, i); }
			attributes[name] = { itemSize: a.itemSize, normalized: !!a.normalized, count: a.count, instanced: !!a.isInstancedBufferAttribute, data: blob(array) };
		}
		const record = { uuid: g.uuid, id: g.id, type: g.type, attributes, index: g.index ? blob(g.index.array) : null, groups: g.groups.map((x) => [x.start, x.count, x.materialIndex ?? 0]), drawRange: [g.drawRange.start, g.drawRange.count === Infinity ? -1 : g.drawRange.count], morph: Object.keys(g.morphAttributes ?? {}) };
		geometryCache.set(g.uuid, { key, record });
		return record;
	}

	function light(l) {
		const o = { color: l.color ? colorOf(l.color) : null, intensity: l.intensity };
		if (l.isHemisphereLight) o.groundColor = colorOf(l.groundColor);
		for (const k of ["distance", "decay", "angle", "penumbra", "power"]) if (k in l) o[k] = l[k];
		if (l.target) { l.target.updateMatrixWorld(); o.target = new THREE.Vector3().setFromMatrixPosition(l.target.matrixWorld).toArray(); o.targetId = l.target.id; o.targetInScene = !!l.target.parent; }
		if (l.shadow) {
			const s = l.shadow, c = s.camera;
			o.shadow = { mapSize: arr(s.mapSize), bias: s.bias, normalBias: s.normalBias, radius: s.radius, blurSamples: s.blurSamples, intensity: s.intensity, autoUpdate: s.autoUpdate, needsUpdate: s.needsUpdate,
				camera: c ? { type: c.type, left: c.left, right: c.right, top: c.top, bottom: c.bottom, near: c.near, far: c.far, fov: c.fov, aspect: c.aspect, zoom: c.zoom } : null, focus: s.focus };
		}
		return o;
	}

	const ownerOf = (node) => { for (let n = node; n; n = n.parent) { const u = n.userData ?? {}; if (u.sceneObjectId !== undefined) return { object: u.sceneObjectId }; if (u.characterPick !== undefined) return { character: u.characterPick }; } return null; };
	const plainUserData = (u) => { const o = {}; for (const [k, v] of Object.entries(u ?? {})) { if (v === null || ["number", "string", "boolean"].includes(typeof v)) o[k] = v; else if (typeof v === "function") o[k] = { fn: true }; else if (v?.isTexture) o[k] = { texture: v.uuid }; } return o; };

	// The first scene draw of a capture is dumped whole; the later ones (the finish's prepass and mark passes) as what
	// differs: which nodes are shown, the override material, the background, the camera's layers.
	function dump(renderer, scene, camera, full) {
		const target = renderer.getRenderTarget(), nodes = [], geometries = arm.geometries, materials = arm.materials;
		if (!full) {
			const shownOf = new Map();
			scene.traverse((n) => { const s = (n.parent ? shownOf.get(n.parent) !== false : true) && n.visible; shownOf.set(n, s); if (n.isMesh || n.isLine || n.isPoints || n.isSprite) nodes.push([n.id, s ? 1 : 0, n.layers.mask]); });
			return { partial: true, cameraLayers: camera.layers.mask, override: scene.overrideMaterial ? material(scene.overrideMaterial) : null, background: scene.background?.isColor ? { color: colorOf(scene.background) } : scene.background ? { texture: scene.background.uuid } : null,
				clearColor: (() => { const c = new THREE.Color(); renderer.getClearColor(c); return [...colorOf(c), renderer.getClearAlpha()]; })(), autoClear: renderer.autoClear, toneMapping: renderer.toneMapping, toneMappingExposure: renderer.toneMappingExposure,
				target: target ? { width: target.width, height: target.height, samples: target.samples, type: target.texture.type } : null, nodes };
		}
		const visibleChain = new Map();
		scene.traverse((n) => {
			const parentVisible = n.parent ? visibleChain.get(n.parent) !== false : true;
			const shown = parentVisible && n.visible;
			visibleChain.set(n, shown);
			const rec = { id: n.id, type: n.type, parent: n.parent?.id ?? null, visible: n.visible, shown, layers: n.layers.mask, matrixWorld: Array.from(n.matrixWorld.elements), renderOrder: n.renderOrder,
				castShadow: n.castShadow, receiveShadow: n.receiveShadow, frustumCulled: n.frustumCulled, owner: ownerOf(n), userData: plainUserData(n.userData) };
			if ((n.isMesh || n.isLine || n.isPoints || n.isSprite) && shown) {
				rec.geometry = n.geometry.uuid; geometries[n.geometry.uuid] ??= geometry(n.geometry);
				rec.materials = [n.material].flat().map((m) => { materials[m.uuid] ??= material(m); return m.uuid; });
				if (n.isSprite) rec.center = arr(n.center);
				if (n.isInstancedMesh) { rec.count = n.count; rec.instanceMatrix = blob(n.instanceMatrix.array); rec.instanceColor = n.instanceColor ? blob(n.instanceColor.array) : null; }
				if (n.onBeforeRender !== THREE.Object3D.prototype.onBeforeRender) rec.onBeforeRender = true;
			}
			if (n.isSkinnedMesh) { n.skeleton.update(); rec.skin = { bindMode: n.bindMode, bindMatrix: Array.from(n.bindMatrix.elements), bindMatrixInverse: Array.from(n.bindMatrixInverse.elements), bones: n.skeleton.bones.map((b) => b.id), boneMatrices: blob(n.skeleton.boneMatrices) }; }
			if (n.isLight) rec.light = light(n);
			if (n.isCamera) rec.camera = { fov: n.fov, near: n.near, far: n.far };
			nodes.push(rec);
		});
		const background = scene.background?.isColor ? { color: colorOf(scene.background) } : scene.background?.isTexture ? { texture: texture(scene.background) } : null;
		const fog = scene.fog ? { kind: scene.fog.isFogExp2 ? "exp2" : "linear", color: colorOf(scene.fog.color), near: scene.fog.near, far: scene.fog.far, density: scene.fog.density } : null;
		const cc = new THREE.Color(); renderer.getClearColor(cc);
		return {
			camera: { type: camera.type, id: camera.id, matrixWorld: Array.from(camera.matrixWorld.elements), matrixWorldInverse: Array.from(camera.matrixWorldInverse.elements), projectionMatrix: Array.from(camera.projectionMatrix.elements),
				fov: camera.fov, aspect: camera.aspect, near: camera.near, far: camera.far, zoom: camera.zoom, focus: camera.focus, filmGauge: camera.filmGauge, filmOffset: camera.filmOffset, view: value(camera.view), layers: camera.layers.mask,
				left: camera.left, right: camera.right, top: camera.top, bottom: camera.bottom },
			scene: { id: scene.id, background, backgroundBlurriness: scene.backgroundBlurriness, backgroundIntensity: scene.backgroundIntensity, backgroundRotation: value(scene.backgroundRotation),
				environment: scene.environment ? texture(scene.environment) : null, environmentIntensity: scene.environmentIntensity, environmentRotation: value(scene.environmentRotation), fog,
				overrideMaterial: scene.overrideMaterial ? material(scene.overrideMaterial) : null, finishLook: value(scene.userData.finishLook ?? null), stageCapture: value(scene.userData.stageCapture ?? null),
				matrixWorldAutoUpdate: scene.matrixWorldAutoUpdate },
			renderer: { toneMapping: renderer.toneMapping, toneMappingExposure: renderer.toneMappingExposure, outputColorSpace: renderer.outputColorSpace, shadowMap: { enabled: renderer.shadowMap.enabled, type: renderer.shadowMap.type, autoUpdate: renderer.shadowMap.autoUpdate, needsUpdate: renderer.shadowMap.needsUpdate },
				clearColor: colorOf(cc), clearAlpha: renderer.getClearAlpha(), autoClear: renderer.autoClear, sortObjects: renderer.sortObjects, localClippingEnabled: renderer.localClippingEnabled, clippingPlanes: renderer.clippingPlanes.map(value),
				pixelRatio: renderer.getPixelRatio(), transmissionResolutionScale: renderer.transmissionResolutionScale ?? null, useLegacyLights: renderer.useLegacyLights ?? null },
			target: target ? { width: target.width, height: target.height, samples: target.samples, type: target.texture.type, format: target.texture.format, colorSpace: target.texture.colorSpace, xr: !!target.isXRRenderTarget, depthTexture: !!target.depthTexture } : null,
			nodes,
		};
	}

	function readTarget(renderer, target) {
		const w = target.width, h = target.height, type = target.texture.type;
		const buf = type === THREE.HalfFloatType ? new Uint16Array(w * h * 4) : type === THREE.FloatType ? new Float32Array(w * h * 4) : new Uint8Array(w * h * 4);
		try { renderer.readRenderTargetPixels(target, 0, 0, w, h, buf); return { width: w, height: h, rowsBottomUp: true, pixels: blob(buf) }; } catch (e) { return { error: String(e?.message ?? e) }; }
	}

	// three.js defines render() on each renderer in its constructor, so the wrapper goes on the instances: every
	// renderer of a canvas the page's react-three-fiber roots hold (patchAll runs again at each arm, for canvases made later).
	let fiber = null;
	function wrap(renderer) {
		if (renderer.__picturePatched) return false;
		renderer.__picturePatched = true;
		const original = renderer.render;
		renderer.render = function (scene, camera) {
			P.renderer = this;
			if (scene?.isScene) P.scene = scene;
			if (!arm) return original.call(this, scene, camera);
			const target = this.getRenderTarget();
			const entry = { call: arm.calls.length, isScene: !!scene?.isScene, object: scene?.type, target: target ? { width: target.width, height: target.height, samples: target.samples, type: target.texture.type, xr: !!target.isXRRenderTarget } : null,
				override: scene?.overrideMaterial ? scene.overrideMaterial.type : null, cameraLayers: camera?.layers?.mask, autoClear: this.autoClear };
			arm.calls.push(entry);
			let restore = null;
			if (scene?.isScene && target && arm.dumps.length < arm.maxDumps) {
				const before = scene.onBeforeRender, self = this;
				scene.onBeforeRender = function (...a) { before.apply(this, a); try { entry.dump = arm.dumps.length; arm.dumps.push(dump(self, scene, camera, arm.dumps.length === 0)); } catch (e) { entry.dumpError = String(e?.stack ?? e).slice(0, 400); } };
				restore = () => { scene.onBeforeRender = before; };
			} else if (!scene?.isScene && scene?.material) {
				try { entry.material = material(scene.material); } catch (e) { entry.materialError = String(e).slice(0, 200); }
			}
			try { return original.call(this, scene, camera); } finally {
				restore?.();
				if (entry.dump !== undefined) {
					const shadows = {};
					scene.traverse((n) => { if (n.isLight && n.shadow?.camera) shadows[n.id] = { matrix: Array.from(n.shadow.matrix.elements), projection: Array.from(n.shadow.camera.projectionMatrix.elements), view: Array.from(n.shadow.camera.matrixWorldInverse.elements), mapSize: arr(n.shadow.mapSize) }; });
					arm.dumps[entry.dump].after = { shadows };
				}
				if (arm.trace && target) { entry.read = readTarget(this, target); if (target.depthTexture) entry.readDepth = readDepth(this, original, target); }
			}
		};
		return true;
	}
	function patchAll() {
		let n = 0;
		for (const canvas of document.querySelectorAll("canvas")) { const gl = fiber?._roots?.get(canvas)?.store?.getState?.().gl; if (gl && wrap(gl)) n++; }
		return n;
	}
	// a depth texture is not read back by three: it is drawn into a float target (its value in red) and that is read
	function readDepth(renderer, original, target) {
		const w = target.width, h = target.height, rt = new THREE.WebGLRenderTarget(w, h, { type: THREE.FloatType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
		const mat = new THREE.ShaderMaterial({ vertexShader: "varying vec2 vUv;\nvoid main() { vUv = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }", fragmentShader: "uniform sampler2D tDepth;\nvarying vec2 vUv;\nvoid main() { gl_FragColor = vec4( texture2D( tDepth, vUv ).x, 0.0, 0.0, 1.0 ); }", uniforms: { tDepth: { value: target.depthTexture } }, depthTest: false, depthWrite: false, toneMapped: false });
		const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), mat), cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1), prev = renderer.getRenderTarget();
		try { renderer.setRenderTarget(rt); original.call(renderer, quad, cam); return readTarget(renderer, rt); } catch (e) { return { error: String(e?.message ?? e) }; }
		finally { renderer.setRenderTarget(prev); rt.dispose(); mat.dispose(); quad.geometry.dispose(); }
	}

	P.install = async () => {
		const names = performance.getEntriesByType("resource").map((e) => e.name);
		const url = names.find((n) => /\/deps\/three\.js(\?|$)/.test(n)), fiberUrl = names.find((n) => /\/deps\/@react-three_fiber\.js(\?|$)/.test(n));
		if (!url || !fiberUrl) return { ok: false, why: "no three.js or react-three-fiber module among the page's resources" };
		THREE ??= await import(url);
		fiber ??= await import(fiberUrl);
		const patched = patchAll();
		return { ok: patched > 0 || !!P.renderer, url, revision: THREE.REVISION, patched, canvases: document.querySelectorAll("canvas").length, why: patched ? undefined : "no renderer found on the page's canvases" };
	};
	P.arm = ({ trace = false, maxDumps = 8 } = {}) => { patchAll(); arm = { trace, maxDumps, calls: [], dumps: [], geometries: {}, materials: {} }; return true; };
	P.disarm = () => { const a = arm; arm = null; return a ? a.calls.length : 0; };
	P.finish = async () => {
		const a = P.last = arm ?? P.last; arm = null;
		const map = new Map();
		for (const [id, bytes] of pending) { const d = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)); const h = Array.from(d, (b) => b.toString(16).padStart(2, "0")).join(""); map.set(id, h); if (!blobs.has(h)) blobs.set(h, bytes); }
		pending.clear();
		const swap = (v) => { if (Array.isArray(v)) return v.map(swap); if (v && typeof v === "object") { const o = {}; for (const [k, x] of Object.entries(v)) o[k] = k === "blob" && map.has(x) ? map.get(x) : swap(x); return o; } return v; };
		// cached records keep their hashed ids for the next frames
		for (const c of [geometryCache, textureCache]) for (const [k, e] of c) c.set(k, { ...e, record: swap(e.record) });
		const out = swap({ calls: a?.calls ?? [], dumps: a?.dumps ?? [], geometries: a?.geometries ?? {}, materials: a?.materials ?? {} });
		return JSON.stringify({ ...out, blobs: [...new Set([...map.values()])].map((h) => [h, blobs.get(h).length]) });
	};
	P.read = (hash, at, n) => { const b = blobs.get(hash); if (!b) return null; const s = b.subarray(at, at + n); let t = ""; for (let i = 0; i < s.length; i += 32768) t += String.fromCharCode.apply(null, s.subarray(i, i + 32768)); return btoa(t); };
	P.drop = (hashes) => { for (const h of hashes) blobs.delete(h); return blobs.size; };
})();
